//! Which sizes a window takes, asked of its program (docs/decisions/0005-refusals.md).

use mochi_windows::placement;
use mochi_windows::toplevel::WindowId;
use windows::Win32::Foundation::{LPARAM, RECT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_STYLE, GetWindowLongW, GetWindowRect, MINMAXINFO, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_GETMINMAXINFO,
    WS_THICKFRAME,
};

use crate::state::{ANSWER_MS, hwnd};

/// Whether the user could change the window's size. Reads only, and asks its program nothing.
pub fn is_resizable(id: WindowId) -> bool {
    let style = unsafe { GetWindowLongW(hwnd(id), GWL_STYLE) } as u32;
    style & WS_THICKFRAME.0 != 0
}

/// The smallest width and height the window takes, as seen, pixels; zeros when it takes any. None when it is gone or its
/// program does not answer, for which this waits 50 ms at most. Programs change it as they start and as their content
/// does, so ask when it is needed and do not keep the answer.
pub fn smallest(id: WindowId) -> Option<(i32, i32)> {
    let hwnd = hwnd(id);
    let mut whole = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut whole) }.ok()?;
    let seen = placement::frame(id)?;
    let mut info = MINMAXINFO::default();
    let to = LPARAM(&raw mut info as isize);
    // Windows copies what the message points at from one process to the other and back, before this returns.
    let answered =
        unsafe { SendMessageTimeoutW(hwnd, WM_GETMINMAXINFO, WPARAM(0), to, SMTO_ABORTIFHUNG, ANSWER_MS, None) };
    if answered.0 == 0 {
        return None;
    }
    let borders = (whole.right - whole.left - seen.width, whole.bottom - whole.top - seen.height);
    Some(((info.ptMinTrackSize.x - borders.0).max(0), (info.ptMinTrackSize.y - borders.1).max(0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mochi_core::geometry::Rect;
    use mochi_windows::window::{Window, WindowKind, WindowSpec};

    fn open(kind: WindowKind) -> Window {
        let spec = WindowSpec { title: "Mochi Tiles: limits", kind, rect: Rect::new(60, 70, 640, 480) };
        let window = Window::create(&spec, |_, _| {}).unwrap();
        window.show();
        window
    }

    #[test]
    fn the_smallest_size_is_the_one_windows_keeps_to() {
        let window = open(WindowKind::App);
        let id = window.id();
        window.set_min_size(500.0, 400.0);
        let smallest = smallest(id).unwrap();
        placement::place(id, Rect::new(60, 70, 100, 100)).unwrap();
        let now = placement::frame(id).unwrap();
        assert_eq!((now.width, now.height), smallest);
        assert!(is_resizable(id) && smallest.0 > 100);
        window.destroy();
        assert_eq!(super::smallest(id), None);
    }

    #[test]
    fn a_window_without_a_frame_for_it_cannot_be_resized() {
        let window = open(WindowKind::Popup);
        assert!(!is_resizable(window.id()));
        window.destroy();
    }
}
