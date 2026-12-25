//! Hiding windows with their workspace, and showing them again: cloaked where Windows lets us, hidden the documented way
//! where not (docs/decisions/0004-hiding.md).

use mochi_windows::tiles;
use mochi_windows::toplevel::WindowId;
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::UI::WindowsAndMessaging::{GetPropW, IsWindowVisible};
use windows::core::w;

use crate::cloak::Cloaker;
use crate::state::{self, hwnd};

/// Hides and shows windows. Belongs to its thread, which has to be one that may wait for Explorer.
#[derive(Default)]
pub struct Hiding(Cloaker);

impl Hiding {
    pub fn new() -> Self {
        Self::default()
    }

    /// Hides the window with workspace `name`. Its dialogs go with it when it is cloaked, but not when it has to be
    /// hidden the documented way. The keyboard stays with a cloaked window: give it to another one.
    ///
    /// Fails, and leaves the window in sight, when it cannot be marked, as those of programs running as administrator:
    /// without the mark nobody could tell that it was hidden here.
    pub fn hide(&mut self, id: WindowId, name: &str) -> crate::Result<()> {
        tiles::mark(id, name)?;
        // Windows may say it is done and have done nothing, should the interface have changed its meaning.
        if self.0.set(id, true).is_err() || !is_cloaked(id) {
            state::hide(id);
        }
        Ok(())
    }

    /// Shows a window that `hide` hid, where it is and without activating it. Fails while it is not in sight yet, because
    /// its program is busy or Explorer is away: it stays marked then, so that it can be tried again a moment later.
    pub fn show(&mut self, id: WindowId) -> crate::Result<()> {
        self.uncover(id)?;
        if !is_visible(id) {
            return Err(crate::Error::new(E_FAIL, "the window's program has not shown it yet"));
        }
        tiles::unmark(id);
        Ok(())
    }

    /// Asks for a marked window to be in sight again. Leaves the mark: what a run that died asked for may still be on its
    /// way, so whether it worked is to be seen a while later (`state::is_back`), and then it is `state::unmark`ed.
    pub fn put_back(&mut self, id: WindowId) {
        if is_marked(id) {
            let _ = self.uncover(id);
        }
    }

    fn uncover(&mut self, id: WindowId) -> crate::Result<()> {
        // Also when it is visible and not cloaked: what it was asked before may still be on its way, and this comes after.
        // Showing first: Explorer does not know windows that are not visible, and cannot take a cloak off them.
        state::show(id);
        self.uncloak(id)
    }

    /// Takes the cloak off, and looks whether it is. Of a window that was hidden as well and is only just being shown
    /// Explorer says that it is done and does nothing, because it takes the window for a new one without a cloak.
    fn uncloak(&mut self, id: WindowId) -> crate::Result<()> {
        if let Err(error) = self.0.set(id, false) {
            // Windows that Explorer does not know are hidden the other way.
            return if is_cloaked(id) { Err(error) } else { Ok(()) };
        }
        if is_cloaked(id) {
            self.0.set(id, true)?;
            self.0.set(id, false)?;
        }
        if is_cloaked(id) { Err(crate::Error::new(E_FAIL, "the window is still cloaked")) } else { Ok(()) }
    }
}

/// Whether the window has the mark of `mochi_windows::tiles`, in sight or not. `tasks::workspace` tells it only of those
/// that are out of sight.
fn is_marked(id: WindowId) -> bool {
    !unsafe { GetPropW(hwnd(id), w!("MochiTiles.Workspace")) }.is_invalid()
}

/// Whether the window can be seen, as far as Windows goes. One that `Hiding` hid can be again: Windows takes the cloak off
/// when somebody activates it.
pub fn is_in_sight(id: WindowId) -> bool {
    is_visible(id) && !is_cloaked(id)
}

/// Whether the window is cloaked, by us or by Windows.
pub fn is_cloaked(id: WindowId) -> bool {
    let mut cloaked = 0u32;
    let size = size_of_val(&cloaked) as u32;
    let read = unsafe { DwmGetWindowAttribute(hwnd(id), DWMWA_CLOAKED, (&raw mut cloaked).cast(), size) };
    read.is_ok() && cloaked != 0
}

fn is_visible(id: WindowId) -> bool {
    unsafe { IsWindowVisible(hwnd(id)) }.as_bool()
}
