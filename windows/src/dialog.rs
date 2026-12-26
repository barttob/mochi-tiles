//! Asking and telling in a box of Windows' own, for when there is no terminal to do it in.

use windows::Win32::Storage::FileSystem::{FILE_TYPE_CHAR, FILE_TYPE_DISK, FILE_TYPE_PIPE, GetFileType};
use windows::Win32::System::Console::{CONSOLE_MODE, GetConsoleMode, GetStdHandle, STD_ERROR_HANDLE};
use windows::Win32::UI::WindowsAndMessaging::{
    IDNO, IDYES, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONQUESTION, MB_SETFOREGROUND, MB_YESNO, MB_YESNOCANCEL,
    MESSAGEBOX_STYLE, MessageBoxW,
};
use windows::core::HSTRING;

const TITLE: &str = "Mochi Tiles";

/// Whether what this program writes can be seen or read by anybody.
pub fn has_output() -> bool {
    let Ok(handle) = (unsafe { GetStdHandle(STD_ERROR_HANDLE) }) else { return false };
    match unsafe { GetFileType(handle) } {
        FILE_TYPE_DISK | FILE_TYPE_PIPE => true,
        // A terminal, or the file that forgets everything.
        FILE_TYPE_CHAR => unsafe { GetConsoleMode(handle, &mut CONSOLE_MODE::default()) }.is_ok(),
        _ => false,
    }
}

pub fn tell(text: &str) {
    show(text, MB_ICONINFORMATION);
}

pub fn complain(text: &str) {
    show(text, MB_ICONERROR);
}

/// Yes or no.
pub fn ask(text: &str) -> bool {
    show(text, MB_YESNO | MB_ICONQUESTION) == IDYES.0
}

/// Yes or no; None for neither.
pub fn ask_or_cancel(text: &str) -> Option<bool> {
    let answer = show(text, MB_YESNOCANCEL | MB_ICONQUESTION);
    [(IDYES, true), (IDNO, false)].into_iter().find(|(id, _)| id.0 == answer).map(|(_, yes)| yes)
}

fn show(text: &str, style: MESSAGEBOX_STYLE) -> i32 {
    unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(TITLE), style | MB_SETFOREGROUND) }.0
}
