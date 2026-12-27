//! New versions: what the latest release offers, whether it is signed with the key this program trusts, and handing over to its setup
//! program. Runs in a process of its own, so that the one that tiles never goes online. Modelled on Mochi Shell's
//! (reference/tools/fresh/update.rs).

use std::fs;
use std::io;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use mochi_core::poke;
use mochi_windows::{crypto, http, pipe};
use tiles_windows::dialog;

use crate::install::Places;
use crate::{hex, way_back};

const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Where everything comes from: what there is, its signature, and the only setup programs that are ever started.
const RELEASES: &str = "https://github.com/barttob/mochi-tiles/releases/";
/// The latest release's; its signature has `.sig` after it.
const MANIFEST: &str = "latest/download/mochi-tiles-update.txt";

/// The public half of the key that releases are signed with (X, then Y), from `mochi-tiles release keygen`. Another one here, and
/// installed copies accept no update any more (docs/decisions/0042-updates.md).
pub const PUBLIC_KEY: [u8; 64] = [
    0x11, 0xdf, 0x4f, 0xbb, 0x88, 0x73, 0x0f, 0x01, 0x08, 0xbb, 0x3a, 0xdb, 0x75, 0x08, 0x48, 0x75, 0x98, 0x50, 0x1c,
    0x70, 0xd6, 0x66, 0x99, 0x9d, 0x80, 0x3b, 0xe9, 0x4d, 0xbf, 0x32, 0x6e, 0x63, 0xa4, 0x0d, 0x2a, 0x1e, 0x65, 0x33,
    0x1f, 0x73, 0xb2, 0x1b, 0x2f, 0xf3, 0x14, 0xda, 0xff, 0xcc, 0x59, 0x75, 0x47, 0x16, 0x8e, 0xab, 0x7c, 0x19, 0xce,
    0x3c, 0x6c, 0x1f, 0x5c, 0xb4, 0x31, 0x7f,
];

const CHECK: Duration = Duration::from_secs(20);
const DOWNLOAD: Duration = Duration::from_secs(5 * 60);
/// How long Mochi Shell has to show a few words.
const SHOWN: Duration = Duration::from_millis(500);
const DAY: u64 = 24 * 60 * 60;
const DETACHED_PROCESS: u32 = 0x0000_0008;

/// Who asks, and so how they are answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// In a terminal; only says what there is.
    Look,
    /// In a terminal, and installs it.
    Install,
    /// In boxes: `tiles.update`.
    Ask,
    /// Nobody: `daily` of the settings. Says something only when there is a new version.
    Daily,
}

/// What the latest release offers.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Manifest {
    version: String,
    url: String,
    size: usize,
    sha256: [u8; 32],
    /// What is new, in one line.
    notes: String,
}

/// The update role. `place` is where it is installed, when that is for trying it out.
pub fn run(way: Way, place: Option<PathBuf>) -> Result<(), String> {
    if way == Way::Daily && !is_due(last_look(), now()) {
        return Ok(());
    }
    let found = look();
    if way == Way::Daily {
        // Without a network at sign-in it is tried again later the same day, and nobody hears of it.
        if let Ok(found) = found {
            note_look();
            if let Some(new) = found {
                show(&format!("Mochi Tiles {} is out: `mochi-tiles update --install`", new.version));
            }
        }
        return Ok(());
    }
    let say = if way == Way::Ask { dialog::tell } else { |text: &str| println!("{text}") };
    let Some(new) = found? else {
        say(&format!("Mochi Tiles {VERSION} is the newest version."));
        return Ok(());
    };
    note_look();
    let news = format!("Mochi Tiles {} is out; this is {VERSION}.\n\n{}", new.version, new.notes);
    if !Places::new(place.clone())?.is_this_program() {
        say(&format!("{news}\n\nThis copy is not the installed one, so it does not replace itself: {RELEASES}latest"));
        return Ok(());
    }
    let wanted = match way {
        Way::Ask => dialog::ask(&format!(
            "{news}\n\nInstall it now? Every window goes back to where it was, and is tiled again a moment later."
        )),
        _ => way == Way::Install,
    };
    if way != Way::Ask {
        println!("{news}\n");
    }
    if wanted {
        launch(&download(&new)?, place.as_deref())?;
        if way == Way::Install {
            println!("Installing it. If Mochi Tiles runs, it goes on in a moment.");
        }
    } else if way == Way::Look {
        println!("`mochi-tiles update --install` installs it.");
    }
    Ok(())
}

/// Has Mochi Shell show a few words, or says them in a box when it does not run.
pub fn tell(text: &str) {
    if !show(text) {
        dialog::tell(text);
    }
}

fn show(text: &str) -> bool {
    pipe::send(&format!("run blob.peek {text}"), SHOWN).is_ok_and(|reply| poke::read_reply(&reply).is_ok())
}

/// Removes a setup program that has done its work. One that still runs goes at the next start.
pub fn tidy() {
    if let Ok(folder) = folder() {
        let _ = fs::remove_dir_all(folder);
    }
}

/// What there is, when it is newer than this program and signed.
fn look() -> Result<Option<Manifest>, String> {
    let get = |end: &str| {
        http::get(&format!("{RELEASES}{MANIFEST}{end}"), CHECK)
            .map_err(|error| format!("cannot look for a new version at github.com: {}", error.trim_end_matches('.')))
    };
    let new = verified(&PUBLIC_KEY, &get("")?, &get(".sig")?)?;
    Ok(is_newer(&new.version, VERSION).then_some(new))
}

/// What a text says that `key` signed. Nothing in it is looked at before that.
fn verified(key: &[u8; 64], text: &str, signature: &str) -> Result<Manifest, String> {
    let signature = hex::decode(signature.trim()).ok_or("the signature of the update is not one")?;
    if !crypto::verify(key, text.as_bytes(), &signature) {
        return Err("the update is not signed with the key of Mochi Tiles, so it is not used".into());
    }
    read(text)
}

/// Reads its lines, `name=value`. Names it does not know are for later versions.
fn read(text: &str) -> Result<Manifest, String> {
    let value = |name: &str| {
        let mut lines = text.lines().filter_map(|line| line.split_once('='));
        let found = lines.find(|(other, _)| *other == name).map(|(_, value)| value.trim());
        found.filter(|value| !value.is_empty()).ok_or(format!("the update does not say its {name}"))
    };
    let (version, url) = (value("version")?, value("url")?);
    numbers(version).ok_or(format!("{version} is not a version"))?;
    // Also what is signed can be wrong: nothing from anywhere else is ever started.
    if !url.strip_prefix(RELEASES).is_some_and(|rest| rest.starts_with("download/") && !rest.contains("..")) {
        return Err(format!("the update is at an unexpected address: {url}"));
    }
    Ok(Manifest {
        version: version.into(),
        url: url.into(),
        size: value("size")?.parse().map_err(|_| "the size of the update is not a number")?,
        sha256: hex::decode(value("sha256")?).ok_or("the checksum of the update is not one")?,
        notes: value("notes")?.into(),
    })
}

/// Whether what `release sign` is to sign would be understood.
pub fn check(text: &str) -> Result<(), String> {
    read(text).map(drop)
}

fn download(new: &Manifest) -> Result<PathBuf, String> {
    let bytes = http::get_bytes(&new.url, DOWNLOAD)
        .map_err(|error| format!("cannot download Mochi Tiles {}: {}", new.version, error.trim_end_matches('.')))?;
    check_download(new, &bytes)?;
    let folder = folder()?;
    let setup = folder.join("MochiTilesSetup.exe");
    fs::create_dir_all(&folder)
        .and_then(|()| fs::write(&setup, &bytes))
        .map_err(|error| format!("cannot save {}: {error}", setup.display()))?;
    Ok(setup)
}

fn check_download(new: &Manifest, bytes: &[u8]) -> Result<(), String> {
    if bytes.len() == new.size && crypto::sha256(bytes) == new.sha256 {
        return Ok(());
    }
    Err("what was downloaded is not what was signed, so it is not used; try again".into())
}

/// Hands over to the new version's own installer, which waits for this process to end.
fn launch(setup: &Path, place: Option<&Path>) -> Result<(), String> {
    let mut install = Command::new(setup);
    install.args(["install", "--tell"]).creation_flags(DETACHED_PROCESS);
    if let Some(place) = place {
        install.arg("--in").arg(place);
    }
    install.spawn().map(drop).map_err(|error: io::Error| format!("cannot start {}: {error}", setup.display()))
}

fn folder() -> Result<PathBuf, String> {
    Ok(way_back::default_state()?.with_file_name("update"))
}

/// Has the time of the last look, seconds since 1970.
fn looked() -> Result<PathBuf, String> {
    Ok(way_back::default_state()?.with_file_name("update-looked.txt"))
}

fn last_look() -> Option<u64> {
    fs::read_to_string(looked().ok()?).ok()?.trim().parse().ok()
}

/// Should it fail, it is only looked for again sooner.
fn note_look() {
    if let Ok(path) = looked() {
        let _ = fs::write(path, now().to_string());
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

/// Also when the clock went back to before the last look.
fn is_due(last: Option<u64>, now: u64) -> bool {
    last.is_none_or(|last| now < last || now - last >= DAY)
}

/// The three numbers of a version.
fn numbers(version: &str) -> Option<[u32; 3]> {
    let number = |part: &str| part.bytes().all(|b| b.is_ascii_digit()).then(|| part.parse().ok())?;
    let all = version.split('.').map(number).collect::<Option<Vec<u32>>>()?;
    all.try_into().ok()
}

/// Only a full release is ever offered. A preview, such as 0.1.4-preview.12, comes before the release of its numbers.
fn is_newer(version: &str, than: &str) -> bool {
    let (old, is_preview) = than.split_once('-').map_or((than, false), |(numbers, _)| (numbers, true));
    matches!((numbers(version), numbers(old)), (Some(new), Some(old)) if new > old || is_preview && new == old)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text() -> String {
        format!(
            "version=0.2.0\nurl={RELEASES}download/v0.2.0/MochiTilesSetup.exe\nsize=3\nsha256={}\nchannel=x\nnotes=a = b\n",
            hex::encode(&crypto::sha256(b"new"))
        )
    }

    #[test]
    fn only_what_the_own_key_signed_is_read() {
        let (private, public) = crypto::generate_key().unwrap();
        let sign = |text: &str| hex::encode(&crypto::sign(&private, text.as_bytes()).unwrap());
        let text = text();
        let new = verified(&public, &text, &format!("{}\r\n", sign(&text))).unwrap();
        assert_eq!((new.version.as_str(), new.notes.as_str()), ("0.2.0", "a = b"));
        assert!(verified(&public, &text.replace("0.2.0", "0.3.0"), &sign(&text)).is_err(), "changed later");
        assert!(verified(&crypto::generate_key().unwrap().1, &text, &sign(&text)).is_err(), "another key");
        assert!(verified(&public, &text, "").is_err() && verified(&public, &text, &"0".repeat(128)).is_err());
    }

    #[test]
    fn a_wrong_manifest_or_download_is_refused() {
        let text = text();
        let new = read(&text).unwrap();
        assert!(check_download(&new, b"new").is_ok());
        assert!(check_download(&new, b"odd").is_err() && check_download(&new, b"newer").is_err());
        for name in ["version", "url", "size", "sha256", "notes"] {
            let without: String =
                text.lines().filter(|line| !line.starts_with(name)).map(|l| format!("{l}\n")).collect();
            assert!(read(&without).unwrap_err().ends_with(name), "{name}");
        }
        for (from, to) in [
            ("size=3", "size=-3"),
            ("version=0.2.0", "version=0.2"),
            (RELEASES, "https://github.com/barttob/mochi-tiles-too/releases/"),
            (RELEASES, "http://github.com/barttob/mochi-tiles/releases/"),
            ("download/", "download/../../../../other/"),
            ("sha256=", "sha256=0"),
        ] {
            assert!(read(&text.replace(from, to)).is_err(), "{to}");
        }
    }

    #[test]
    fn a_version_is_newer_by_its_numbers() {
        for (new, old) in [("0.1.10", "0.1.9"), ("0.2.0", "0.1.99"), ("1.0.0", "0.9.9")] {
            assert!(is_newer(new, old) && !is_newer(old, new), "{new}");
        }
        for wrong in ["0.1.2", "0.1.1", "v9.0.0", "9.0", "9.0.0-beta", "9..0", "+9.0.0", ""] {
            assert!(!is_newer(wrong, "0.1.2"), "{wrong}");
        }
        assert!(is_newer("0.1.4", "0.1.4-preview.12") && is_newer("0.1.5", "0.1.4-preview.12"));
        assert!(!is_newer("0.1.3", "0.1.4-preview.12") && !is_newer("0.1.4-preview.13", "0.1.4-preview.12"));
    }

    #[test]
    fn it_looks_once_a_day() {
        assert!(is_due(None, 5) && is_due(Some(0), DAY) && is_due(Some(9), 5));
        assert!(!is_due(Some(0), DAY - 1));
    }
}
