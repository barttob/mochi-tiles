//! Installing for one user and removing again: without administrator rights, and with every window back in its place first. Modelled
//! on Mochi Shell's own (reference/tools/fresh/install.rs).

use std::fs;
use std::io;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::Duration;

use mochi_windows::{process, registry, shell, shortcut};
use tiles_windows::{dialog, environment};

use crate::{resident, way_back};

const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\MochiTiles";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "MochiTiles";
/// Where `--in` keeps what would be in the registry otherwise.
const TEST_KEY: &str = r"Software\MochiTilesTest";
const EXE: &str = "mochi-tiles.exe";
/// A program that runs cannot be replaced, but moved aside.
const OLD_EXE: &str = "mochi-tiles.exe.old";
const LINK: &str = "Mochi Tiles.lnk";
/// The only folder that is removed as a whole ends like this.
const FOLDER: &str = r"\Programs\MochiTiles";
/// How long whoever still runs the installed program has to end.
const ENDS: Duration = Duration::from_secs(10);

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Where everything goes.
pub struct Places {
    /// Has the program in it.
    folder: PathBuf,
    /// The Start menu's folder.
    links: PathBuf,
    uninstall_key: String,
    run_key: String,
    /// Has the user's PATH.
    environment_key: String,
}

impl Places {
    /// The user's own, or for trying it out all in `test` and in a key of its own.
    pub fn new(test: Option<PathBuf>) -> Result<Self, String> {
        if let Some(test) = test {
            let test = std::path::absolute(&test).map_err(|error| error.to_string())?;
            return Ok(Self {
                folder: test.join("Programs").join("MochiTiles"),
                links: test.join("Start"),
                uninstall_key: format!(r"{TEST_KEY}\Uninstall\MochiTiles"),
                run_key: format!(r"{TEST_KEY}\Run"),
                environment_key: format!(r"{TEST_KEY}\Environment"),
            });
        }
        let local = std::env::var_os("LOCALAPPDATA").ok_or("Windows does not say where %LOCALAPPDATA% is")?;
        Ok(Self {
            folder: PathBuf::from(local).join("Programs").join("MochiTiles"),
            links: shortcut::programs_folder().map_err(|error| format!("cannot find the Start menu: {error}"))?,
            uninstall_key: UNINSTALL_KEY.into(),
            run_key: RUN_KEY.into(),
            environment_key: environment::KEY.into(),
        })
    }

    fn exe(&self) -> PathBuf {
        self.folder.join(EXE)
    }

    fn link(&self) -> PathBuf {
        self.links.join(LINK)
    }

    fn is_installed(&self) -> bool {
        self.exe().is_file()
    }

    /// Whether this process is the installed program, and not a copy from somewhere else.
    pub fn is_this_program(&self) -> bool {
        self.is_installed() && std::env::current_exe().is_ok_and(|own| is_same(&own, &self.exe()))
    }

    fn starts_at_sign_in(&self) -> bool {
        registry::get_string(&self.run_key, NAME).is_some()
    }
}

/// Installs this program, or another version over the one there is. Without `sign_in` it goes on starting at sign-in or not.
/// Returns whether one ran, which the new one has taken over from.
pub fn install(places: &Places, sign_in: Option<bool>) -> Result<bool, String> {
    let own = std::env::current_exe().map_err(|error| format!("cannot find this program: {error}"))?;
    let ran = put_windows_back()?;
    let put = || {
        if !is_same(&own, &places.exe()) {
            // The watching process ends a moment after the one it watched. Should it not, it is moved aside.
            process::wait_for_exit_of(&places.exe(), ENDS);
            copy(&own, &places.folder)?;
        }
        register(places, sign_in.unwrap_or_else(|| places.starts_at_sign_in()))
    };
    let done = put();
    // Also when that failed: the old one is whole then, and nobody asked for it to end.
    let goes_on = if ran { launch(places) } else { Ok(()) };
    done.and(goes_on).map(|()| ran)
}

/// Removes what `install` added, and with `everything` also the settings and what is remembered. The program's folder goes once this
/// process has ended.
pub fn uninstall(places: &Places, everything: bool) -> Result<(), String> {
    put_windows_back()?;
    // Before anything is removed, so that Windows' list of apps can try again.
    if !process::wait_for_exit_of(&places.exe(), ENDS) {
        return Err("Mochi Tiles is still running; end it, then try again".into());
    }
    if everything {
        for variable in ["APPDATA", "LOCALAPPDATA"] {
            let folder = std::env::var_os(variable).ok_or(format!("Windows does not say where %{variable}% is"))?;
            let folder = PathBuf::from(folder).join("MochiTiles");
            match fs::remove_dir_all(&folder) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => {
                    return Err(format!("cannot remove {}: {error}", folder.display()));
                }
                _ => {}
            }
        }
    }
    unregister(places)?;
    if places.folder.exists() {
        remove_later(&places.folder)?;
    }
    Ok(())
}

/// Ends the one that runs, and sees that no window is left as it or a crash made it. Without that nothing is installed or removed.
fn put_windows_back() -> Result<bool, String> {
    let ran = resident::quit()?;
    let left = way_back::restore(&way_back::default_state()?)?.left;
    if left > 0 {
        return Err(format!(
            "{left} windows did not come back, because their program hangs or runs as administrator; end it, then try again"
        ));
    }
    Ok(ran)
}

/// Starts the installed program, by its shortcut: Windows starts it then, and not this process, whose output it would hold open
/// for as long as it runs. Whoever reads that would wait for it.
pub fn launch(places: &Places) -> Result<(), String> {
    let link = places.link();
    let start = shell::open(&link.display().to_string());
    start.map_err(|error| format!("cannot start {}: {error}", link.display()))
}

/// The setup program, started with a double click: asks first, and tells what came of it.
pub fn set_up() -> Result<(), String> {
    let places = Places::new(None)?;
    let question = if places.is_installed() {
        "Mochi Tiles is installed already. This puts this version in its place and keeps your settings."
    } else {
        "This installs Mochi Tiles for you alone, without administrator rights."
    };
    let answer = dialog::ask_or_cancel(&format!(
        "{question}\n\nShall it start when you sign in to Windows?\n\nYes: install, and start it from then on.\nNo: install only.\nCancel: change nothing."
    ));
    let Some(sign_in) = answer else { return Ok(()) };
    if install(&places, Some(sign_in))? {
        dialog::tell("Mochi Tiles is installed, and tiles your windows again.");
    } else if dialog::ask(
        "Mochi Tiles is installed. Start it now?\n\nIt tiles the windows that are open. Alt+Shift+E puts every one back where it was and ends it.",
    ) {
        launch(&places)?;
    }
    Ok(())
}

/// What Windows' list of apps starts.
pub fn uninstall_asking(places: &Places) -> Result<(), String> {
    let answer = dialog::ask_or_cancel(
        "Mochi Tiles puts every window back where it was, and is removed then.\n\nKeep your settings, for when you install it again?",
    );
    let Some(keep) = answer else { return Ok(()) };
    uninstall(places, !keep)?;
    dialog::tell("Mochi Tiles is removed.");
    Ok(())
}

/// Copies through another file, so that one that fails leaves the old program whole.
fn copy(from: &Path, folder: &Path) -> Result<(), String> {
    tidy(folder);
    let (to, old, new) = (folder.join(EXE), folder.join(OLD_EXE), folder.join("mochi-tiles.exe.new"));
    let copy = || -> io::Result<()> {
        fs::create_dir_all(folder)?;
        fs::copy(from, &new)?;
        if fs::rename(&new, &to).is_ok() {
            return Ok(());
        }
        fs::rename(&to, &old)?;
        fs::rename(&new, &to).inspect_err(|_| drop(fs::rename(&old, &to)))
    };
    copy().map_err(|error| {
        let _ = fs::remove_file(&new);
        format!("cannot copy Mochi Tiles to {}: {error}", to.display())
    })
}

/// Removes a program that was moved aside, once it has ended.
fn tidy(folder: &Path) {
    let _ = fs::remove_file(folder.join(OLD_EXE));
}

fn register(places: &Places, sign_in: bool) -> Result<(), String> {
    let exe = places.exe();
    let size = fs::metadata(&exe).map_or(0, |file| file.len().div_ceil(1024));
    let failed = |error: mochi_windows::Error| format!("cannot tell Windows about Mochi Tiles: {error}");
    let strings = [
        ("DisplayName", "Mochi Tiles".to_string()),
        ("DisplayVersion", env!("CARGO_PKG_VERSION").to_string()),
        ("Publisher", "Mochi".to_string()),
        ("InstallLocation", places.folder.display().to_string()),
        ("DisplayIcon", exe.display().to_string()),
        ("UninstallString", format!("{} uninstall --ask", quoted(&exe))),
        ("QuietUninstallString", format!("{} uninstall", quoted(&exe))),
    ];
    for (name, value) in &strings {
        registry::set_string(&places.uninstall_key, name, value).map_err(failed)?;
    }
    for (name, value) in [("NoModify", 1), ("NoRepair", 1), ("EstimatedSize", u32::try_from(size).unwrap_or(u32::MAX))]
    {
        registry::set_dword(&places.uninstall_key, name, value).map_err(failed)?;
    }
    let link = places.link();
    fs::create_dir_all(&places.links)
        .map_err(|error| error.to_string())
        .and_then(|()| shortcut::create(&link, &exe, "start", "Tiles your windows").map_err(|error| error.to_string()))
        .map_err(|error| format!("cannot make the shortcut {}: {error}", link.display()))?;
    let run = if sign_in {
        registry::set_string(&places.run_key, NAME, &format!("{} start", quoted(&exe)))
    } else {
        registry::delete_value(&places.run_key, NAME)
    };
    run.map_err(|error| format!("cannot change what starts at sign-in: {error}"))?;
    change_path(places, with_folder)
}

/// Removes exactly what `register` added.
fn unregister(places: &Places) -> Result<(), String> {
    change_path(places, without_folder)?;
    registry::delete_value(&places.run_key, NAME)
        .map_err(|error| format!("cannot change what starts at sign-in: {error}"))?;
    match fs::remove_file(places.link()) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            return Err(format!("cannot remove {}: {error}", places.link().display()));
        }
        _ => {}
    }
    // Last: as long as it is in Windows' list, it can be removed again.
    registry::delete_tree(&places.uninstall_key)
        .map_err(|error| format!("cannot take Mochi Tiles off Windows' list of apps: {error}"))
}

/// Has terminals and Mochi's Pop find `mochi-tiles`, or not any more.
fn change_path(places: &Places, change: fn(&str, &str) -> Option<String>) -> Result<(), String> {
    let failed = |error: tiles_windows::Error| format!("cannot change the PATH of your account: {error}");
    let mut path = environment::read(&places.environment_key).map_err(failed)?;
    if let Some(text) = change(&path.text, &places.folder.display().to_string()) {
        path.text = text;
        environment::write(&places.environment_key, &path).map_err(failed)?;
        environment::tell();
    }
    Ok(())
}

fn is_folder(entry: &str, folder: &str) -> bool {
    entry.trim().trim_end_matches('\\').eq_ignore_ascii_case(folder)
}

/// PATH with a folder at its end; None when it is there. A `;` at the end, as Windows' own first PATH has, stays at the end, so that
/// removing the folder gives back what there was.
fn with_folder(path: &str, folder: &str) -> Option<String> {
    if path.split(';').any(|entry| is_folder(entry, folder)) {
        return None;
    }
    Some(match path {
        "" => folder.into(),
        _ if path.ends_with(';') => format!("{path}{folder};"),
        _ => format!("{path};{folder}"),
    })
}

/// PATH without that folder, and all else as it was; None when it is not there.
fn without_folder(path: &str, folder: &str) -> Option<String> {
    let all: Vec<&str> = path.split(';').collect();
    let left: Vec<&str> = all.iter().copied().filter(|entry| !is_folder(entry, folder)).collect();
    (left.len() < all.len()).then(|| left.join(";"))
}

fn quoted(exe: &Path) -> String {
    format!("\"{}\"", exe.display())
}

fn is_same(a: &Path, b: &Path) -> bool {
    let full =
        |path: &Path| fs::canonicalize(path).unwrap_or_else(|_| path.into()).display().to_string().to_lowercase();
    full(a) == full(b)
}

/// The line that removes the program's folder after about 2 seconds, and tries once more. Fails for any other folder.
fn removal(folder: &Path) -> Result<String, String> {
    let text = folder.to_str().ok_or("the program's folder has a name that is no text")?;
    let ends_right = text.to_lowercase().ends_with(&FOLDER.to_lowercase()) && text.len() > FOLDER.len();
    if !folder.is_absolute() || !ends_right || text.contains(['"', '%', '\r', '\n']) {
        return Err(format!("will not remove {text}: it is not the folder of Mochi Tiles"));
    }
    let wait = |seconds| format!("ping -n {} 127.0.0.1 >nul", seconds + 1);
    Ok(format!("{} & rd /s /q \"{text}\" & if exist \"{text}\" ({} & rd /s /q \"{text}\")", wait(2), wait(5)))
}

/// Has it removed when this process, which may be in it, has ended.
fn remove_later(folder: &Path) -> Result<Child, String> {
    let line = removal(folder)?;
    let system = std::env::var_os("SystemRoot").ok_or("Windows does not say where %SystemRoot% is")?;
    Command::new(Path::new(&system).join("System32").join("cmd.exe"))
        .args(["/d", "/s", "/c"])
        .raw_arg(format!("\"{line}\""))
        .current_dir(std::env::temp_dir())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|error| format!("cannot remove {}: {error}", folder.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_path_changes_by_that_one_folder_only() {
        const OWN: &str = r"C:\Users\a\AppData\Local\Programs\MochiTiles";
        for path in ["", r"%USERPROFILE%\bin", r"C:\a;C:\b", r"C:\a;;C:\b", r"C:\a;"] {
            let with = with_folder(path, OWN).unwrap();
            assert!(with.starts_with(path) && with.trim_end_matches(';').ends_with(OWN), "{with}");
            assert_eq!(with_folder(&with, &OWN.to_uppercase()), None);
            assert_eq!(without_folder(&with, OWN).unwrap(), path);
        }
        assert_eq!(with_folder(r"C:\a;", OWN).unwrap(), format!(r"C:\a;{OWN};"));
        assert_eq!(without_folder(&format!(r"C:\a;{OWN}\;C:\b"), OWN).as_deref(), Some(r"C:\a;C:\b"));
        assert_eq!(without_folder(&format!(r"C:\a;{OWN}2"), OWN), None);
    }

    #[test]
    fn only_the_programs_own_folder_is_ever_removed() {
        for wrong in [
            r"C:\Users\a\MochiTiles",
            r"C:\Users\a",
            r"Programs\MochiTiles",
            r"\Programs\MochiTiles",
            r"C:\",
            r"C:\%A%\Programs\MochiTiles",
        ] {
            assert!(removal(Path::new(wrong)).is_err(), "{wrong}");
        }
        assert!(removal(Path::new(r"C:\Users\a\AppData\Local\Programs\MochiTiles")).is_ok());
    }

    #[test]
    fn a_program_that_runs_is_replaced_all_the_same() {
        let folder = std::env::temp_dir().join(format!("mochi-tiles-copy-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32");
        fs::copy(system.join("cmd.exe"), folder.join(EXE)).unwrap();
        let mut running = Command::new(folder.join(EXE));
        running.args(["/d", "/c", "ping -n 2 127.0.0.1 >nul"]).creation_flags(CREATE_NO_WINDOW);
        let mut running = running.spawn().unwrap();
        fs::write(folder.join("new"), "new").unwrap();
        copy(&folder.join("new"), &folder).unwrap();
        assert_eq!(fs::read_to_string(folder.join(EXE)).unwrap(), "new");
        assert!(folder.join(OLD_EXE).exists());
        running.wait().unwrap();
        copy(&folder.join("new"), &folder).unwrap();
        assert!(!folder.join(OLD_EXE).exists());
        assert!(copy(&folder.join("gone"), &folder).is_err());
        assert_eq!(fs::read_to_string(folder.join(EXE)).unwrap(), "new", "the old one stays whole");
        fs::remove_dir_all(&folder).unwrap();
    }
}
