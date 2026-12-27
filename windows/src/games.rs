//! Which programs Windows takes for games: it keeps a list of those it has seen, for its Game Bar and Game Mode. The list is not documented,
//! so a program that is not on it may still be a game.

use mochi_windows::registry;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, KEY_READ, RegCloseKey, RegEnumKeyExW, RegOpenKeyExW};
use windows::core::{HSTRING, PWSTR};

const LIST: &str = r"System\GameConfigStore\Children";

/// Whether the program with this full path is on the list. Reads the registry: not for a thread that must not wait.
pub fn is_known(exe: &str) -> bool {
    is_in(LIST, exe)
}

fn is_in(list: &str, exe: &str) -> bool {
    let path = |child: &String| registry::get_string(&format!(r"{list}\{child}"), "MatchedExeFullPath");
    !exe.is_empty() && children(list).iter().filter_map(path).any(|known| known.to_lowercase() == exe.to_lowercase())
}

/// The names of the keys under one of the user's; none when there is no such key.
fn children(key: &str) -> Vec<String> {
    let mut open = HKEY::default();
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(key), None, KEY_READ, &mut open) } != ERROR_SUCCESS {
        return Vec::new();
    }
    let mut names = Vec::new();
    // The longest name a key can have, and its end.
    let mut name = [0u16; 256];
    loop {
        let mut len = name.len() as u32;
        let into = Some(PWSTR(name.as_mut_ptr()));
        let read = unsafe { RegEnumKeyExW(open, names.len() as u32, into, &mut len, None, None, None, None) };
        if read != ERROR_SUCCESS {
            break;
        }
        names.push(String::from_utf16_lossy(&name[..len as usize]));
    }
    let _ = unsafe { RegCloseKey(open) };
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_is_known_by_its_whole_path() {
        let list = format!(r"Software\MochiTilesTest\games-{}", std::process::id());
        assert!(!is_in(&list, r"C:\Games\one.exe"), "there may be no list");
        registry::set_string(&format!(r"{list}\a"), "Title", "no path").unwrap();
        registry::set_string(&format!(r"{list}\b"), "MatchedExeFullPath", r"C:\Games\One.exe").unwrap();
        assert!(is_in(&list, r"c:\games\one.EXE"));
        assert!(!is_in(&list, r"D:\Games\one.exe") && !is_in(&list, "one.exe") && !is_in(&list, ""));
        registry::delete_tree(&list).unwrap();
    }
}
