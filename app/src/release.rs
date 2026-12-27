//! For whoever publishes Mochi Tiles: the key that updates are signed with, and signing one (docs/decisions/0042-updates.md).

use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};

use mochi_windows::clipboard::{self, ClipboardWatcher};
use mochi_windows::crypto;

use crate::{hex, update};

/// Has the key where its file is not, which is on GitHub.
const VARIABLE: &str = "MOCHI_TILES_UPDATE_KEY";
/// Windows' own form of a P-256 key: what it is and the length of a number, then X, Y and the secret one.
const KEY: usize = 8 + 3 * 32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Task {
    /// Makes the key, once, and says its public half.
    KeyGen,
    /// Puts the key on the clipboard, for GitHub.
    CopyKey,
    Sign(PathBuf),
}

pub fn run(task: &Task) -> Result<(), String> {
    match task {
        Task::KeyGen => {
            println!("{}", hex::encode(&key_gen(&file()?)?));
        }
        Task::CopyKey => {
            let key = load(&file()?)?;
            trusted(&key, &update::PUBLIC_KEY)?;
            // Kept out of the clipboard's history.
            ClipboardWatcher::start(|_| {})
                .and_then(|clipboard| clipboard.set_text(&hex::encode(&key), true))
                .map_err(|error| format!("cannot copy the key: {error}"))?;
            println!(
                "The key is on the clipboard. It is a secret: put it into GitHub only, and copy something else after that."
            );
        }
        Task::Sign(path) => {
            let key = match std::env::var(VARIABLE) {
                Ok(text) => hex::decode::<KEY>(text.trim()).ok_or(format!("{VARIABLE} is not the key"))?.into(),
                Err(_) => load(&file()?)?,
            };
            trusted(&key, &update::PUBLIC_KEY)?;
            println!("{}", sign(path, &key)?.display());
        }
    }
    Ok(())
}

/// Makes a key, encrypted for this Windows user, unless there is one; says the public half.
fn key_gen(path: &Path) -> Result<[u8; 64], String> {
    if path.exists() {
        return public_of(&load(path)?);
    }
    let failed = |error: mochi_windows::Error| format!("cannot make a key: {error}");
    let (key, public) = crypto::generate_key().map_err(failed)?;
    let hidden = clipboard::protect(&key).map_err(failed)?;
    let write = || {
        path.parent().map_or(Ok(()), fs::create_dir_all)?;
        OpenOptions::new().write(true).create_new(true).open(path)?.write_all(&hidden)
    };
    write().map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    Ok(public)
}

fn sign(path: &Path, key: &[u8]) -> Result<PathBuf, String> {
    let text = fs::read_to_string(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    update::check(&text)?;
    let signature = crypto::sign(key, text.as_bytes()).map_err(|error| format!("cannot sign: {error}"))?;
    let mut to = path.as_os_str().to_owned();
    to.push(".sig");
    fs::write(&to, hex::encode(&signature)).map_err(|error| format!("cannot write the signature: {error}"))?;
    Ok(to.into())
}

fn file() -> Result<PathBuf, String> {
    let home = std::env::var_os("USERPROFILE").ok_or("Windows does not say where %USERPROFILE% is")?;
    Ok(PathBuf::from(home).join(".mochi-tiles-release").join("update-key.bin"))
}

fn load(path: &Path) -> Result<Vec<u8>, String> {
    let hidden = fs::read(path)
        .map_err(|error| format!("cannot read {}: {error}; `mochi-tiles release keygen` makes it", path.display()))?;
    clipboard::unprotect(&hidden).map_err(|error| format!("cannot decrypt {}: {error}", path.display()))
}

/// Installed programs would refuse what another key signed.
fn trusted(key: &[u8], public: &[u8; 64]) -> Result<(), String> {
    if public_of(key)? == *public {
        return Ok(());
    }
    Err("this is not the key that Mochi Tiles trusts (PUBLIC_KEY in app/src/update.rs)".into())
}

fn public_of(key: &[u8]) -> Result<[u8; 64], String> {
    let public = if key.len() == KEY { key[8..72].try_into().ok() } else { None };
    public.ok_or("the file does not have a key in it".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_made_once_and_only_the_trusted_one_signs() {
        let folder = std::env::temp_dir().join(format!("mochi-tiles-key-{}", std::process::id()));
        let path = folder.join("deep").join("key.bin");
        let public = key_gen(&path).unwrap();
        assert_eq!(key_gen(&path), Ok(public), "a second time it stays");
        let key = load(&path).unwrap();
        assert!(!fs::read(&path).unwrap().windows(32).any(|part| part == &key[72..]), "it is encrypted");
        assert!(trusted(&key, &public).is_ok() && trusted(&key, &[0; 64]).is_err());
        assert!(public_of(&key[1..]).is_err());
        let text = folder.join("a.txt");
        fs::write(&text, "version=1.0.0\n").unwrap();
        assert!(sign(&text, &key).is_err(), "it would not be understood");
        fs::remove_dir_all(&folder).unwrap();
    }
}
