//! Reading tiles.toml, writing its template on the first start, and following it while the program runs.

use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use mochi_windows::filewatch::FileWatch;
use tiles_core::config::{Config, TEMPLATE};

/// How often a file that its editor still holds is tried again, and how long after.
const TRIES: u8 = 5;
const AGAIN: Duration = Duration::from_millis(100);

/// %APPDATA%\MochiTiles\tiles.toml.
fn own() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("MochiTiles").join("tiles.toml"))
}

/// The settings in `path`, or in the user's own file, which need not exist.
pub fn read(path: Option<PathBuf>) -> Result<Config, String> {
    let needed = path.is_some();
    path.or_else(own).map_or_else(|| Ok(Config::default()), |path| load(&path, needed))
}

/// `needed` is whether it is a mistake when there is no such file.
fn load(path: &Path, needed: bool) -> Result<Config, String> {
    match fs::read_to_string(path) {
        Ok(text) => Config::parse(text.trim_start_matches('\u{feff}'))
            .map_err(|error| format!("{} line {}: {}", path.display(), error.line, error.message)),
        Err(error) if error.kind() == ErrorKind::NotFound && !needed => Ok(Config::default()),
        Err(error) => Err(format!("cannot read {}: {error}", path.display())),
    }
}

/// Reads the settings, and again on a thread of its own each time the file changes. Without `path` they are the user's
/// own, and a first start gives them a file with every option in it. None when there is nothing to follow.
pub fn follow(
    path: Option<PathBuf>,
    on_change: impl Fn(Result<Config, String>) + Send + 'static,
) -> Result<(Config, Option<FileWatch>), String> {
    let needed = path.is_some();
    let Some(path) = path.or_else(own) else { return Ok((Config::default(), None)) };
    if !needed && let Err(error) = write_template(&path) {
        eprintln!("mochi-tiles: cannot write {}: {error}", path.display());
    }
    let file = path.clone();
    let changed = move || {
        let mut read = load(&file, needed);
        for _ in 1..TRIES {
            if !read.as_ref().is_err_and(|error| error.starts_with("cannot read")) {
                break;
            }
            thread::sleep(AGAIN);
            read = load(&file, needed);
        }
        on_change(read);
    };
    // Before it is read for the first time, so that no change is missed.
    let watch = FileWatch::start(&path, changed);
    let config = load(&path, needed)?;
    let watch = watch.map_err(|error| eprintln!("mochi-tiles: changes of {} are not seen: {error}", path.display()));
    Ok((config, watch.ok()))
}

/// Only where there is no file.
fn write_template(path: &Path) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    match File::create_new(path) {
        Ok(mut file) => file.write_all(TEMPLATE.as_bytes()),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(error),
    }
}
