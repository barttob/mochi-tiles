//! What another program's window is like, and making it like that again without waiting for its program.

use mochi_core::geometry::Rect;
use mochi_windows::monitors::{self, Monitor};
use mochi_windows::toplevel::{self, AppWindow, WindowId};
use mochi_windows::{process, tasks};
use tiles_core::way_back::Was;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_BORDER_COLOR, DWMWA_COLOR_DEFAULT, DWMWA_COLOR_NONE, DwmSetWindowAttribute};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetShellWindow, GetWindowLongW, GetWindowPlacement, GetWindowRect, HWND_NOTOPMOST, HWND_TOPMOST,
    IsWindowArranged, IsWindowVisible, SHOW_WINDOW_CMD, SMTO_ABORTIFHUNG, SW_HIDE, SW_SHOWMAXIMIZED, SW_SHOWMINIMIZED,
    SW_SHOWMINNOACTIVE, SW_SHOWNA, SW_SHOWNOACTIVATE, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_NOZORDER, SendMessageTimeoutW, SetWindowPlacement, SetWindowPos, ShowWindowAsync, WINDOWPLACEMENT,
    WINDOWPLACEMENT_FLAGS, WM_NULL, WPF_ASYNCWINDOWPLACEMENT, WPF_RESTORETOMAXIMIZED, WS_EX_TOPMOST,
};

/// How long a window may take to answer before it counts as hung, milliseconds.
pub(crate) const ANSWER_MS: u32 = 50;
/// Windows converts places for programs that do not know their screen's scale, and rounds.
const ROUNDING: i32 = 2;

pub(crate) fn hwnd(id: WindowId) -> HWND {
    HWND(id.raw() as _)
}

fn window(was: &Was) -> WindowId {
    WindowId::from_raw(was.id)
}

/// A window as it is now.
pub struct Now {
    pub visible: bool,
    pub minimised: bool,
    /// Also of a minimised window that comes back maximised.
    pub maximised: bool,
    pub topmost: bool,
    /// Snapped by Windows to a part of the screen.
    pub snapped: bool,
    /// With its invisible borders; as seen it is `mochi_windows::placement::frame`.
    rect: Rect,
    normal: Rect,
}

/// Puts a window right behind another one, without activating it or waiting for its program.
pub fn put_behind(id: WindowId, other: WindowId) {
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
    let _ = unsafe { SetWindowPos(hwnd(id), Some(hwnd(other)), 0, 0, 0, 0, flags) };
}

/// Fails when the window is gone. Asks its program nothing.
pub fn look(id: WindowId) -> crate::Result<Now> {
    let hwnd = hwnd(id);
    let mut place = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    let mut rect = RECT::default();
    unsafe {
        GetWindowPlacement(hwnd, &mut place)?;
        GetWindowRect(hwnd, &mut rect)?;
    }
    let is = |command: SHOW_WINDOW_CMD| place.showCmd == command.0 as u32;
    let minimised = is(SW_SHOWMINIMIZED);
    Ok(Now {
        visible: unsafe { IsWindowVisible(hwnd) }.as_bool(),
        minimised,
        maximised: is(SW_SHOWMAXIMIZED) || minimised && place.flags.contains(WPF_RESTORETOMAXIMIZED),
        topmost: unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32 & WS_EX_TOPMOST.0 != 0,
        snapped: unsafe { IsWindowArranged(hwnd) }.as_bool(),
        rect: from_rect(rect),
        normal: from_rect(place.rcNormalPosition),
    })
}

/// What a window is like now. Fails when it is gone, or when Windows does not say whose it is.
pub fn read(id: WindowId) -> crate::Result<Was> {
    let Now { visible, maximised, topmost, rect, normal, .. } = look(id)?;
    let pid = AppWindow::of(id).pid;
    let started = process::start_time(pid)?;
    Ok(Was { id: id.raw(), pid, started, rect, normal, visible, maximised, topmost, border_only: false })
}

/// The desktop, which has the keyboard when no window should.
pub fn desktop() -> Option<WindowId> {
    let desktop = unsafe { GetShellWindow() };
    (!desktop.is_invalid()).then(|| WindowId::from_raw(desktop.0 as isize))
}

/// Whether the window is still there. Another one may have its handle by now.
pub fn is_there(was: &Was) -> bool {
    let pid = AppWindow::of(window(was)).pid;
    pid == was.pid && process::start_time(pid).is_ok_and(|started| started == was.started)
}

/// Asks for the window to be as it was, without waiting for its program and without activating it. Undoes what Mochi
/// Tiles does, not what others do: a window minimised or hidden meanwhile stays so, and only its place is put right.
/// One that Mochi Tiles hides is made ready first, and `Hiding::put_back` shows it then.
pub fn put_back(was: &Was, screens: &[Monitor]) {
    let id = window(was);
    let Ok(now) = look(id) else { return };
    let hwnd = hwnd(id);
    let ours = hidden_by_tiles(id, was);
    set_border(id, Border::Windows);
    if was.border_only {
        return;
    }
    if now.topmost != was.topmost {
        set_topmost(id, was.topmost);
    }
    if now.minimised {
        // Already right, it may be on its way through `maximise`, and must not be minimised after that.
        if now.maximised != was.maximised || !near(&now.normal, &was.normal) {
            place(hwnd, was.normal, was.maximised, SW_SHOWMINNOACTIVE);
        }
    } else if !now.visible && !ours {
        if now.maximised || was.maximised {
            place(hwnd, was.normal, was.maximised, SW_HIDE);
        } else {
            // Without hiding it again: it may be about to be shown.
            move_to(hwnd, &was.rect);
        }
    } else if was.maximised {
        // Asked of a window that is maximised already, it would only bring it forward.
        if !now.maximised || is_on(&was.normal, screens) && !near(&now.normal, &was.normal) {
            maximise(id, was);
        } else if !fills(&now, was, screens) {
            move_to(hwnd, &was.rect);
        }
    } else {
        let reachable = is_on(&was.rect, screens);
        if now.maximised || !reachable {
            // Moves a window whose screen is gone onto one that is there.
            place(hwnd, was.normal, was.maximised, SW_SHOWNOACTIVATE);
        }
        if reachable {
            move_to(hwnd, &was.rect);
        }
    }
}

/// Whether the window is as `put_back` leaves it. One whose program does not answer is not: what it was asked for
/// before may still be to come.
pub fn is_back(was: &Was, screens: &[Monitor]) -> bool {
    if was.border_only {
        // Windows does not say which colour a border has, nor wait for the window's program to give it one.
        return true;
    }
    let id = window(was);
    let Ok(now) = look(id) else { return false };
    if now.topmost != was.topmost || hidden_by_tiles(id, was) || !answers(id) {
        return false;
    }
    let reachable = is_on(&was.rect, screens);
    let normal = !reachable || near(&now.normal, &was.normal);
    if !now.visible {
        normal
    } else if now.minimised {
        normal && now.maximised == was.maximised
    } else if was.maximised {
        normal && now.maximised && fills(&now, was, screens)
    } else {
        !now.maximised && if reachable { near(&now.rect, &was.rect) } else { is_on(&now.rect, screens) }
    }
}

/// Hides the window without waiting for its program, which notices. For a workspace's windows use `Hiding::hide`. Mark it
/// first (`mochi_windows::tiles::mark`): the mark is how `put_back` tells it from one that hid itself.
pub fn hide(id: WindowId) {
    let _ = unsafe { ShowWindowAsync(hwnd(id), SW_HIDE) };
}

/// Shows a hidden window where it is, without activating it or waiting for its program.
pub fn show(id: WindowId) {
    let _ = unsafe { ShowWindowAsync(hwnd(id), SW_SHOWNA) };
}

/// Keeps the window above others, or stops doing so, without waiting for its program. Windows ignores the first request
/// for some windows of programs in the background and says it was done; taken back and asked again, it holds.
pub fn set_topmost(id: WindowId, topmost: bool) {
    let steps: &[HWND] = if topmost { &[HWND_TOPMOST, HWND_NOTOPMOST, HWND_TOPMOST] } else { &[HWND_NOTOPMOST] };
    let flags = SWP_ASYNCWINDOWPOS | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE;
    for &after in steps {
        let _ = unsafe { SetWindowPos(hwnd(id), Some(after), 0, 0, 0, 0, flags) };
    }
}

/// What a window's border looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Border {
    /// As Windows draws it.
    Windows,
    /// None at all.
    Gone,
    /// Red, green, blue.
    Colour([u8; 3]),
}

/// Changes the window's border. Windows does not say which colour one has, so one its program chose is lost.
pub fn set_border(id: WindowId, border: Border) {
    let value = match border {
        Border::Windows => COLORREF(DWMWA_COLOR_DEFAULT),
        Border::Gone => COLORREF(DWMWA_COLOR_NONE),
        Border::Colour([r, g, b]) => COLORREF(u32::from_le_bytes([r, g, b, 0])),
    };
    let size = size_of_val(&value) as u32;
    // Some windows have no border to colour, which is no loss.
    let _ = unsafe { DwmSetWindowAttribute(hwnd(id), DWMWA_BORDER_COLOR, (&raw const value).cast(), size) };
}

fn hidden_by_tiles(id: WindowId, was: &Was) -> bool {
    was.visible && tasks::workspace(id).is_some()
}

/// Whether a maximised window is as large as it was, or as its screen allows now. One that was moved while maximised
/// stays maximised for Windows, but has the size of a tile.
fn fills(now: &Now, was: &Was, screens: &[Monitor]) -> bool {
    let covers = |work: &Rect| {
        now.rect.x <= work.x
            && now.rect.y <= work.y
            && now.rect.right() >= work.right()
            && now.rect.bottom() >= work.bottom()
    };
    let screen = screens.iter().find(|screen| is_on(&was.rect, std::slice::from_ref(screen)));
    near(&now.rect, &was.rect) || screen.is_none_or(|screen| covers(&screen.work))
}

/// Maximises the window without activating it. `SW_SHOWMAXIMIZED` would take the keyboard from another window of the
/// same program; one that is minimised and comes back maximised does not.
fn maximise(id: WindowId, was: &Was) {
    if toplevel::foreground() == Some(id) {
        return place(hwnd(id), was.normal, was.maximised, SW_SHOWMAXIMIZED);
    }
    place(hwnd(id), was.normal, was.maximised, SW_SHOWMINNOACTIVE);
    let _ = unsafe { ShowWindowAsync(hwnd(id), SW_SHOWNOACTIVATE) };
}

/// Takes a maximised or snapped window back to about `frame` in one step, without the animation and the second move of restoring it
/// first. A few pixels are missing, since its borders differ while it is maximised: `placement::place` it afterwards.
pub fn unmaximise(id: WindowId, frame: Rect) {
    // Windows counts from the main screen's work area here.
    let (dx, dy) =
        monitors::all().first().map_or((0, 0), |main| (main.work.x - main.rect.x, main.work.y - main.rect.y));
    place(hwnd(id), Rect::new(frame.x - dx, frame.y - dy, frame.width, frame.height), false, SW_SHOWNOACTIVATE);
}

fn move_to(hwnd: HWND, rect: &Rect) {
    let flags = SWP_ASYNCWINDOWPOS | SWP_NOACTIVATE | SWP_NOZORDER;
    let _ = unsafe { SetWindowPos(hwnd, None, rect.x, rect.y, rect.width, rect.height, flags) };
}

fn place(hwnd: HWND, normal: Rect, maximised: bool, command: SHOW_WINDOW_CMD) {
    let restore = if maximised { WPF_RESTORETOMAXIMIZED } else { WINDOWPLACEMENT_FLAGS(0) };
    let mut place = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    // The corners a program chose for its minimised and maximised window stay as they are.
    if unsafe { GetWindowPlacement(hwnd, &mut place) }.is_err() {
        return;
    }
    place.flags = WPF_ASYNCWINDOWPLACEMENT | restore;
    place.showCmd = command.0 as u32;
    let r = normal;
    place.rcNormalPosition = RECT { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() };
    let _ = unsafe { SetWindowPlacement(hwnd, &place) };
}

fn answers(id: WindowId) -> bool {
    let sent =
        unsafe { SendMessageTimeoutW(hwnd(id), WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, ANSWER_MS, None) };
    sent.0 != 0
}

/// Whether the middle of `rect` is on a screen. Its edges say little: a maximised window's reach over to the next one.
fn is_on(rect: &Rect, screens: &[Monitor]) -> bool {
    let middle = Rect::new(rect.x + rect.width / 2, rect.y + rect.height / 2, 1, 1);
    screens.iter().any(|screen| screen.rect.overlaps(&middle))
}

/// Whether two places are the same but for rounding.
pub fn near(a: &Rect, b: &Rect) -> bool {
    let close = |a: i32, b: i32| (a - b).abs() <= ROUNDING;
    close(a.x, b.x) && close(a.y, b.y) && close(a.width, b.width) && close(a.height, b.height)
}

fn from_rect(r: RECT) -> Rect {
    Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::thread::{self, JoinHandle};
    use std::time::{Duration, Instant};

    use mochi_core::snap::Shown;
    use mochi_windows::placement;
    use mochi_windows::window::{self, Window, WindowEvent, WindowKind, WindowSpec};

    use super::*;
    use crate::hiding::{Hiding, is_cloaked, unmark};
    use mochi_windows::tiles;

    const RECT: Rect = Rect::new(60, 70, 520, 360);
    const ELSEWHERE: Rect = Rect::new(200, 180, 700, 300);

    /// A window on a thread of its own, which answers as another program does.
    struct Other(WindowId, Option<JoinHandle<()>>);

    impl Other {
        fn open(title: &'static str) -> Self {
            let (tx, rx) = mpsc::channel();
            let thread = thread::spawn(move || {
                let spec = WindowSpec { title, kind: WindowKind::Normal, rect: RECT };
                let window = Window::create(&spec, |window, event| {
                    if event == WindowEvent::CloseRequested {
                        window.destroy();
                        window::quit();
                    }
                });
                tx.send(window.unwrap().id()).unwrap();
                window::run_message_loop();
            });
            let id = rx.recv().unwrap();
            show(id);
            until(|| look(id).unwrap().visible);
            Self(id, Some(thread))
        }
    }

    impl Drop for Other {
        fn drop(&mut self) {
            toplevel::close(self.0);
            if let Some(thread) = self.1.take() {
                let _ = thread.join();
            }
        }
    }

    #[track_caller]
    fn until(done: impl Fn() -> bool) {
        let start = Instant::now();
        while !done() {
            assert!(start.elapsed() < Duration::from_secs(3), "it does not come to that");
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// Asks again as the way back does: what was asked for before may land after the first time.
    #[track_caller]
    fn bring_back(was: &Was, screens: &[Monitor]) {
        until(|| {
            put_back(was, screens);
            thread::sleep(Duration::from_millis(30));
            is_back(was, screens)
        });
    }

    #[test]
    fn a_border_is_undone_without_touching_the_rest() {
        let window = Other::open("Mochi Tiles: border");
        let id = window.0;
        let was = Was { border_only: true, ..read(id).unwrap() };
        set_border(id, Border::Colour([200, 160, 240]));
        placement::place(id, ELSEWHERE).unwrap();
        until(|| placement::frame(id) == Some(ELSEWHERE));
        put_back(&was, &monitors::all());
        thread::sleep(Duration::from_millis(50));
        assert!(is_back(&was, &monitors::all()) && placement::frame(id) == Some(ELSEWHERE), "its user moved it");
    }

    #[test]
    fn undoes_what_tiles_did() {
        let screens = monitors::all();
        if screens.is_empty() {
            return;
        }
        for maximised in [false, true] {
            let window = Other::open("Mochi Tiles: put back");
            let id = window.0;
            if maximised {
                placement::show(id, Shown::Maximised);
                until(|| look(id).unwrap().maximised);
            }
            let was = read(id).unwrap();
            assert!(was.visible && was.maximised == maximised && is_there(&was) && is_back(&was, &screens));

            placement::show(id, if maximised { Shown::Normal } else { Shown::Maximised });
            set_topmost(id, true);
            until(|| look(id).is_ok_and(|now| now.topmost && now.maximised != maximised));
            assert!(!is_back(&was, &screens));
            bring_back(&was, &screens);
            assert_eq!(read(id).unwrap(), was);

            // A maximised one stays maximised for Windows, at this size.
            placement::place(id, ELSEWHERE).unwrap();
            until(|| look(id).unwrap().rect != was.rect);
            bring_back(&was, &screens);
            assert_eq!(read(id).unwrap(), was);

            let mut hiding = Hiding::new();
            for documented in [false, true] {
                placement::show(id, Shown::Normal);
                placement::place(id, ELSEWHERE).unwrap();
                if documented {
                    tiles::mark(id, "2").unwrap();
                    hide(id);
                } else {
                    hiding.hide(id, "2", false).unwrap();
                }
                until(|| tasks::workspace(id).is_some_and(|name| name == "2"));
                until(|| look(id).unwrap().rect != was.rect);
                assert!(!is_back(&was, &screens));
                put_back(&was, &screens);
                hiding.put_back(id);
                until(|| is_back(&was, &screens));
                unmark(WindowId::from_raw(was.id));
                assert!(read(id).unwrap() == was && !is_cloaked(id));
            }
            drop(window);
            assert!(!is_there(&was) && read(id).is_err());
        }
    }

    #[test]
    fn leaves_hidden_and_minimised_what_others_hid() {
        let screens = monitors::all();
        if screens.is_empty() {
            return;
        }
        let window = Other::open("Mochi Tiles: hid itself");
        let id = window.0;
        let was = read(id).unwrap();
        placement::place(id, ELSEWHERE).unwrap();
        hide(id);
        until(|| !look(id).unwrap().visible);
        bring_back(&was, &screens);
        assert!(!look(id).unwrap().visible);
        show(id);
        until(|| look(id).unwrap().visible);
        assert_eq!(read(id).unwrap(), was, "it comes back in its old place");

        placement::place(id, ELSEWHERE).unwrap();
        placement::show(id, Shown::Minimised);
        until(|| look(id).unwrap().minimised);
        bring_back(&was, &screens);
        assert!(look(id).unwrap().minimised);
        placement::show(id, Shown::Normal);
        until(|| !look(id).unwrap().minimised);
        assert_eq!(read(id).unwrap(), was);
    }

    #[test]
    fn a_window_whose_screen_is_gone_comes_to_one_that_is_there() {
        let screens = monitors::all();
        if screens.is_empty() {
            return;
        }
        let window = Other::open("Mochi Tiles: screen gone");
        let mut was = read(window.0).unwrap();
        (was.rect.x, was.normal.x) = (was.rect.x - 50_000, was.normal.x - 50_000);
        placement::place(window.0, ELSEWHERE).unwrap();
        bring_back(&was, &screens);
        assert!(is_on(&look(window.0).unwrap().rect, &screens));
    }
}
