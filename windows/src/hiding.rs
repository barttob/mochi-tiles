//! Hiding windows with their workspace, and showing them again: cloaked where Windows lets us, hidden the documented way
//! where not (docs/decisions/0004-hiding.md).

use mochi_windows::toplevel::WindowId;
use mochi_windows::{tasks, tiles};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::UI::WindowsAndMessaging::IsWindowVisible;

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

    /// Shows a window that `hide` hid, where it is and without activating it. Fails while Explorer is away, and for a
    /// cloaked window whose program hid it too and has not shown it yet: it stays marked, so that it can be tried again.
    pub fn show(&mut self, id: WindowId) -> crate::Result<()> {
        self.uncover(id)?;
        tiles::unmark(id);
        Ok(())
    }

    /// Like `show`, but keeps the mark until the window is in sight, which a busy program can put off.
    pub fn put_back(&mut self, id: WindowId) {
        // A window of another virtual desktop stays cloaked by Windows, which says nothing about ours.
        if tasks::workspace(id).is_some() && self.uncover(id).is_ok() && is_visible(id) {
            tiles::unmark(id);
        }
    }

    fn uncover(&mut self, id: WindowId) -> crate::Result<()> {
        // First: Explorer does not know windows that are not visible, and cannot take a cloak off them.
        if !is_visible(id) {
            state::show(id);
        }
        if is_cloaked(id) { self.0.set(id, false) } else { Ok(()) }
    }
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
