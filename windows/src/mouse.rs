//! Dragging windows by any part of them, with a modifier held. It takes a hook, since the press must not reach the program under
//! the pointer. The hook hears the mouse only, never the keyboard, and lives on a thread that never waits: every movement of the
//! pointer waits for it.

use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use mochi_core::hotkey::{ALT, CTRL, SHIFT, WIN};
use mochi_core::keys::vk;
use mochi_windows::toplevel::WindowId;
use mochi_windows::{keyboard, window};
use windows::Win32::Foundation::{LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_MOUSE, MOUSE_EVENT_FLAGS, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_RIGHTDOWN,
    MOUSEEVENTF_RIGHTUP, MOUSEINPUT, SendInput,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GA_ROOT, GetAncestor, GetMessageW, GetSystemMetrics, HC_ACTION, MSG, MSLLHOOKSTRUCT,
    PostThreadMessageW, SM_CXDRAG, SM_SWAPBUTTON, SetWindowsHookExW, UnhookWindowsHookEx, WH_MOUSE_LL, WM_APP,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONDOWN, WM_RBUTTONUP, WindowFromPoint,
};

/// Marks the clicks sent on from here.
const MARK: usize = 0x4D54_494C;
/// Movements in between are left out: a screen shows no more, and mice tell of a thousand a second.
const STEP: Duration = Duration::from_millis(7);

const CLICK: u32 = WM_APP;
const MASK: u32 = WM_APP + 1;

pub type At = (i32, i32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragNews {
    /// The user took hold of a window at that point, with the left button to move it, with the right one to resize it.
    Start {
        id: WindowId,
        resizes: bool,
        at: At,
    },
    Move(At),
    End(At),
}

/// The windows that can be dragged so. Clicks on others are left alone.
pub type Draggable = Arc<Mutex<HashSet<isize>>>;

/// Hears drags while it lives. Without it there is no hook.
pub struct DragWatch {
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
}

impl DragWatch {
    /// Tells `on_news`, on the hook's thread, which therefore must not wait. `modifiers` are those of a `Hotkey`; only when
    /// exactly these are held is a press taken from the program. A click without a movement is sent on to it.
    pub fn start(
        modifiers: u32,
        windows: Draggable,
        on_news: impl Fn(DragNews) + Send + 'static,
    ) -> Result<Self, String> {
        let (ready, started) = mpsc::channel();
        let run = move || {
            // Not of this process's work, but of every program's mouse.
            let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
            HOOK.set(Some(Hook { modifiers, windows, on_news: Box::new(on_news), held: None }));
            let hook = unsafe { GetModuleHandleW(None) }
                .and_then(|module| unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(on_mouse), Some(module.into()), 0) });
            let hook = match hook {
                Ok(hook) => hook,
                Err(error) => return drop(ready.send(Err(error.message()))),
            };
            let _ = ready.send(Ok(window::current_thread_id()));
            run_loop();
            let _ = unsafe { UnhookWindowsHookEx(hook) };
        };
        let thread = thread::Builder::new().name("tiles-mouse".into()).spawn(run).map_err(|error| error.to_string())?;
        let thread_id = started.recv().map_err(|_| "the thread for the mouse did not start")??;
        Ok(Self { thread_id, thread: Some(thread) })
    }
}

impl Drop for DragWatch {
    fn drop(&mut self) {
        window::quit_thread(self.thread_id);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// A button that is down and was taken from the program under it.
#[derive(Clone, Copy)]
struct Held {
    id: WindowId,
    right: bool,
    at: At,
    /// When the last movement was told; None until it is a drag and not a click.
    told: Option<Instant>,
}

struct Hook {
    modifiers: u32,
    windows: Draggable,
    on_news: Box<dyn Fn(DragNews)>,
    held: Option<Held>,
}

thread_local! {
    static HOOK: RefCell<Option<Hook>> = const { RefCell::new(None) };
}

unsafe extern "system" fn on_mouse(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: for HC_ACTION Windows passes a MSLLHOOKSTRUCT that is valid during this call.
        let event = unsafe { &*(data.0 as *const MSLLHOOKSTRUCT) };
        let taken = event.dwExtraInfo != MARK
            && HOOK.with(|hook| {
                // Busy only if Windows called in while it is at work, which is then passed on.
                let mut hook = hook.try_borrow_mut().ok()?;
                Some(hook.as_mut()?.hear(message.0 as u32, event.pt))
            }) == Some(true);
        if taken {
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, message, data) }
}

impl Hook {
    /// True when no program is to hear of it.
    fn hear(&mut self, message: u32, point: POINT) -> bool {
        let at = (point.x, point.y);
        match message {
            WM_LBUTTONDOWN | WM_RBUTTONDOWN => self.press(message == WM_RBUTTONDOWN, point),
            WM_LBUTTONUP | WM_RBUTTONUP => {
                let right = message == WM_RBUTTONUP;
                let Some(held) = self.held.take_if(|held| held.right == right) else { return false };
                match held.told {
                    Some(_) => (self.on_news)(DragNews::End(at)),
                    // Not from in here: Windows would have the hook hear it, and wait for this call to end first.
                    None => later(CLICK, right),
                }
                true
            }
            WM_MOUSEMOVE => {
                self.step(at);
                false
            }
            _ => false,
        }
    }

    fn press(&mut self, right: bool, point: POINT) -> bool {
        let at = (point.x, point.y);
        if let Some(held) = self.held.take_if(|held| held.right == right) {
            // It was let go where nobody heard it, as on the screen that asks for a password.
            if held.told.is_some() {
                (self.on_news)(DragNews::End(at));
            }
        }
        if self.held.is_some() || held_modifiers() != self.modifiers {
            return false;
        }
        let under = unsafe { GetAncestor(WindowFromPoint(point), GA_ROOT) };
        let id = under.0 as isize;
        if !self.windows.lock().unwrap_or_else(PoisonError::into_inner).contains(&id) {
            return false;
        }
        self.held = Some(Held { id: WindowId::from_raw(id), right, at, told: None });
        true
    }

    fn step(&mut self, at: At) {
        let Some(held) = &mut self.held else { return };
        match held.told {
            Some(last) if last.elapsed() < STEP => return,
            Some(_) => {}
            None => {
                let far = unsafe { GetSystemMetrics(SM_CXDRAG) }.max(1);
                if (at.0 - held.at.0).abs() < far && (at.1 - held.at.1).abs() < far {
                    return;
                }
                // With only Alt seen, the program would open its menu when it is let go.
                later(MASK, false);
                (self.on_news)(DragNews::Start { id: held.id, resizes: held.right, at: held.at });
            }
        }
        held.told = Some(Instant::now());
        (self.on_news)(DragNews::Move(at));
    }
}

/// Has this thread do it as soon as the hook has answered.
fn later(what: u32, right: bool) {
    let _ = unsafe { PostThreadMessageW(window::current_thread_id(), what, WPARAM(right.into()), LPARAM(0)) };
}

/// Until the thread is asked to quit.
fn run_loop() {
    let mut message = MSG::default();
    while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
        match message.message {
            CLICK => click(message.wParam.0 != 0),
            MASK => keyboard::tap(vk::MASK),
            _ => {}
        }
    }
}

fn held_modifiers() -> u32 {
    let keys = [(vk::MENU, ALT), (vk::CONTROL, CTRL), (vk::SHIFT, SHIFT), (vk::LWIN, WIN), (vk::RWIN, WIN)];
    keys.into_iter().filter(|(key, _)| window::key_down(*key)).fold(0, |all, (_, bit)| all | bit)
}

/// Sends the program the click that it did not get.
fn click(right: bool) {
    // Windows swaps what is sent, but not what a hook hears.
    let right = right != (unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0);
    let button = |flags: MOUSE_EVENT_FLAGS| INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: flags, dwExtraInfo: MARK, ..Default::default() } },
    };
    let both = if right {
        [button(MOUSEEVENTF_RIGHTDOWN), button(MOUSEEVENTF_RIGHTUP)]
    } else {
        [button(MOUSEEVENTF_LEFTDOWN), button(MOUSEEVENTF_LEFTUP)]
    };
    unsafe { SendInput(&both, size_of::<INPUT>() as i32) };
}
