//! Hearing that windows of other programs moved or changed their size, whoever did it.

use std::cell::RefCell;

use mochi_windows::toplevel::WindowId;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, EVENT_OBJECT_LOCATIONCHANGE, OBJID_WINDOW, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS,
};

type Callback = Box<dyn FnMut(WindowId)>;

thread_local! {
    static ON_MOVED: RefCell<Option<Callback>> = const { RefCell::new(None) };
}

/// Calls back on this thread for every step a window of another program moves, parts of windows included: look up at
/// once whether it matters, and do nothing else there. Needs this thread's message loop; one per thread.
pub struct LocationWatch(HWINEVENTHOOK);

impl LocationWatch {
    pub fn start(callback: impl FnMut(WindowId) + 'static) -> Self {
        ON_MOVED.set(Some(Box::new(callback)));
        let (event, flags) = (EVENT_OBJECT_LOCATIONCHANGE, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        Self(unsafe { SetWinEventHook(event, event, None, Some(on_event), 0, 0, flags) })
    }
}

impl Drop for LocationWatch {
    fn drop(&mut self) {
        let _ = unsafe { UnhookWinEvent(self.0) };
        ON_MOVED.set(None);
    }
}

unsafe extern "system" fn on_event(_: HWINEVENTHOOK, _: u32, hwnd: HWND, object: i32, child: i32, _: u32, _: u32) {
    // The pointer and the caret move too, and are most of the events.
    if object != OBJID_WINDOW.0 || child != CHILDID_SELF as i32 {
        return;
    }
    let Some(mut callback) = ON_MOVED.take() else { return };
    callback(WindowId::from_raw(hwnd.0 as isize));
    ON_MOVED.with_borrow_mut(|slot| {
        slot.get_or_insert(callback);
    });
}
