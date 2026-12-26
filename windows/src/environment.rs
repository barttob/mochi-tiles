//! The user's PATH as it is kept in the registry, with what it refers to left as it is, such as `%USERPROFILE%`.

use mochi_windows::toplevel::WindowId;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_SUCCESS, LPARAM, WPARAM};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_EXPAND_SZ, REG_SZ, REG_VALUE_TYPE, RRF_NOEXPAND, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ,
    RegGetValueW, RegSetKeyValueW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE,
};
use windows::core::{HSTRING, w};

use crate::state::hwnd;

/// The key of the user's variables.
pub const KEY: &str = "Environment";
const NAME: &str = "Path";

/// PATH and what kind of value it is, which has to stay.
#[derive(Clone, Debug, PartialEq)]
pub struct UserPath {
    pub text: String,
    kind: u32,
}

/// What is under `key`; empty when there is none. Fails when it cannot be read, or is no text: then it is not to be written either.
pub fn read(key: &str) -> crate::Result<UserPath> {
    let (key, name) = (HSTRING::from(key), HSTRING::from(NAME));
    let flags = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND;
    let mut buffer = vec![0u16; 1024];
    loop {
        let (mut size, mut kind) = (size_of_val(buffer.as_slice()) as u32, REG_VALUE_TYPE::default());
        let data = buffer.as_mut_ptr().cast();
        let read = unsafe {
            RegGetValueW(HKEY_CURRENT_USER, &key, &name, flags, Some(&mut kind), Some(data), Some(&mut size))
        };
        match read {
            ERROR_SUCCESS => {
                let units = &buffer[..(size as usize / 2).min(buffer.len())];
                let end = units.iter().position(|unit| *unit == 0).unwrap_or(units.len());
                let text = String::from_utf16(&units[..end]).map_err(|_| crate::Error::from(ERROR_FILE_NOT_FOUND))?;
                return Ok(UserPath { text, kind: kind.0 });
            }
            ERROR_MORE_DATA => buffer.resize((size as usize).div_ceil(2) + 1, 0),
            ERROR_FILE_NOT_FOUND => return Ok(UserPath { text: String::new(), kind: REG_EXPAND_SZ.0 }),
            error => return Err(error.into()),
        }
    }
}

/// Writes it, as the kind of value it was.
pub fn write(key: &str, path: &UserPath) -> crate::Result<()> {
    debug_assert!([REG_SZ.0, REG_EXPAND_SZ.0].contains(&path.kind));
    let data: Vec<u16> = path.text.encode_utf16().chain([0]).collect();
    let (key, name) = (HSTRING::from(key), HSTRING::from(NAME));
    let size = size_of_val(data.as_slice()) as u32;
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &key, &name, path.kind, Some(data.as_ptr().cast()), size) }.ok()
}

/// Tells programs that variables changed, so that terminals opened from now on know it.
pub fn tell() {
    let everyone = hwnd(WindowId::from_raw(HWND_BROADCAST.0 as isize));
    let what = w!("Environment");
    // Windows copies the text to each program before this returns.
    let _ = unsafe {
        SendMessageTimeoutW(
            everyone,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(what.as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            200,
            None,
        )
    };
}

#[cfg(test)]
mod tests {
    use mochi_windows::registry;

    use super::*;

    #[test]
    fn what_the_path_refers_to_stays() {
        let key = format!(r"Software\MochiTilesTest\path-{}", std::process::id());
        let none = read(&key).unwrap();
        assert_eq!(none.text, "");
        let long = format!(r"%USERPROFILE%\bin;{}", r"C:\some\folder;".repeat(200));
        write(&key, &UserPath { text: long.clone(), ..none }).unwrap();
        let read_again = read(&key).unwrap();
        assert_eq!(read_again, UserPath { text: long, kind: REG_EXPAND_SZ.0 });
        registry::set_string(&key, "Path", r"C:\plain").unwrap();
        assert_eq!(read(&key).unwrap(), UserPath { text: r"C:\plain".into(), kind: REG_SZ.0 });
        registry::set_dword(&key, "Path", 7).unwrap();
        assert!(read(&key).is_err(), "nobody knows what that is");
        registry::delete_tree(&key).unwrap();
    }
}
