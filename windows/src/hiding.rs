//! Hiding windows with their workspace, and showing them again: cloaked where Windows lets us, hidden the documented way
//! where not (docs/decisions/0004-hiding.md).

use std::collections::HashSet;

use mochi_windows::tiles;
use mochi_windows::toplevel::WindowId;
use windows::Win32::Foundation::{E_FAIL, HANDLE};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::UI::WindowsAndMessaging::{GetPropW, IsWindowVisible, RemovePropW, SetPropW};
use windows::core::{PCWSTR, w};

use crate::cloak::Cloaker;
use crate::desktops::{Desktops, On};
use crate::state::{self, hwnd};

/// The mark that the shell knows (`mochi_windows::tiles`), and our own for a window whose virtual desktop is not shown. The
/// shell would list that one with the windows of the desktop shown, and without any mark nobody could tell after a crash
/// that it was hidden here.
const MARK: PCWSTR = w!("MochiTiles.Workspace");
const AWAY: PCWSTR = w!("MochiTiles.Away");

/// Hides and shows windows. Belongs to its thread, which has to be one that may wait for Explorer.
pub struct Hiding {
    /// Declared before the cloaker, whose COM both need: dropped after it, letting go of Explorer would crash.
    desktops: Desktops,
    cloaker: Cloaker,
    /// Windows of other desktops that `put_back` could not take the cloak off.
    stuck: HashSet<WindowId>,
}

impl Default for Hiding {
    fn default() -> Self {
        Self::new()
    }
}

impl Hiding {
    pub fn new() -> Self {
        // First, for it brings COM to a thread that has no message loop.
        let cloaker = Cloaker::new();
        Self { desktops: Desktops::new(), cloaker, stuck: HashSet::new() }
    }

    /// Hides the window with workspace `name`, `away` when that is of a virtual desktop that is not shown. Its dialogs go with it when it is cloaked, but not when it has to be
    /// hidden the documented way. The keyboard stays with a cloaked window: give it to another one.
    ///
    /// Fails, and leaves the window in sight, when it cannot be marked, as those of programs running as administrator:
    /// without the mark nobody could tell that it was hidden here.
    pub fn hide(&mut self, id: WindowId, name: &str, away: bool) -> crate::Result<()> {
        self.mark(id, name, away)?;
        // Windows may say it is done and have done nothing, should the interface have changed its meaning.
        if self.cloaker.set(id, true).is_err() || !is_cloaked(id) {
            state::hide(id);
        }
        Ok(())
    }

    /// Marks a window that is hidden or about to be. It always has one of the marks while it is hidden.
    pub fn mark(&self, id: WindowId, name: &str, away: bool) -> crate::Result<()> {
        if away {
            unsafe { SetPropW(hwnd(id), AWAY, Some(HANDLE(1 as _))) }?;
            tiles::unmark(id);
        } else {
            tiles::mark(id, name)?;
            unmark_away(id);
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
        unmark(id);
        Ok(())
    }

    /// Asks for a marked window to be in sight again. Leaves the mark: what a run that died asked for may still be on its
    /// way, so whether it worked is to be seen a while later (`state::is_back`), and then it is `state::unmark`ed.
    pub fn put_back(&mut self, id: WindowId) {
        if !is_marked(id) {
            return;
        }
        let done = self.uncover(id).is_ok();
        self.stuck.remove(&id);
        if self.is_elsewhere(id) {
            // It stays covered with its desktop, so there is nothing to be seen later.
            let _ = self.mark(id, "", true);
            if !done {
                self.stuck.insert(id);
            }
        }
    }

    /// Whether `put_back` has worked for a window with our own mark; `state::is_back` tells it of the others.
    pub fn is_back(&mut self, id: WindowId) -> bool {
        !has(id, AWAY) || if self.is_elsewhere(id) { !self.stuck.contains(&id) } else { is_in_sight(id) }
    }

    fn is_elsewhere(&mut self, id: WindowId) -> bool {
        self.desktops.refresh();
        matches!(self.desktops.of(id), On::Other(_))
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
        if let Err(error) = self.cloaker.set(id, false) {
            // Windows that Explorer does not know are hidden the other way.
            return if is_cloaked(id) { Err(error) } else { Ok(()) };
        }
        if is_cloaked(id) {
            self.cloaker.set(id, true)?;
            self.cloaker.set(id, false)?;
        }
        // One of another virtual desktop stays covered with that, and nobody tells whether by us too.
        if is_cloaked(id) && !self.is_elsewhere(id) {
            return Err(crate::Error::new(E_FAIL, "the window is still cloaked"));
        }
        Ok(())
    }
}

/// Takes both marks off, once the window is in sight again or gets so with its desktop.
pub fn unmark(id: WindowId) {
    tiles::unmark(id);
    unmark_away(id);
}

fn unmark_away(id: WindowId) {
    let _ = unsafe { RemovePropW(hwnd(id), AWAY) };
}

/// Whether the window has a mark: it is hidden here, or about to be, or was a moment ago.
pub fn is_marked(id: WindowId) -> bool {
    has(id, MARK) || has(id, AWAY)
}

/// Whether the window has that mark, in sight or not. `tasks::workspace` tells it only of those that are out of sight.
fn has(id: WindowId, mark: PCWSTR) -> bool {
    !unsafe { GetPropW(hwnd(id), mark) }.is_invalid()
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
