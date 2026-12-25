//! Mochi Shell's look for a program of its own: reads the same `[glaze]`, flavour and profiles the shell reads and
//! gives the same `Theme`, now and whenever they change, so that everything of Mochi's changes together.
//!
//! This crate is the same in Mochi Files and Mochi Tiles; change it in both. `theme.rs` is the shell's own file,
//! copied by scripts/sync-mochi.ps1.

pub mod theme;

use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::time::Duration;

use mochi_core::config::{Config, ConfigError, GlazeConfig};
use mochi_core::json::Json;
use mochi_core::poke::{self, Request};
use mochi_glaze::{Palette, Rgba, Scheme, Theme, dominants};
use mochi_windows::filewatch::FileWatch;
use mochi_windows::{colours, pipe, system};

use crate::theme::SystemColours;

/// The shell answers in a few milliseconds; one that does not is treated as not running.
const SHELL_PATIENCE: Duration = Duration::from_millis(300);

/// The shell's settings file, whether or not Mochi Shell is installed. Only ever read from here.
pub fn mochi_toml() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("MochiShell").join("mochi.toml"))
}

/// The theme for a first frame: right except for the wallpaper's colours, which take a while to read and stand as
/// the Windows accent until `LookWatch` brings them.
pub fn quick() -> Theme {
    read(None, &[]).unwrap_or_else(|_| from_glaze(&GlazeConfig::default(), None))
}

/// A theme that needs neither settings nor Windows, for pictures and tests.
pub fn sample(scheme: Scheme) -> Theme {
    let wallpaper = [Rgba::rgb(62, 92, 168), Rgba::rgb(214, 122, 74)];
    Theme { palette: Palette::toned(scheme, wallpaper[0]), wash: Some(wallpaper), ..Theme::default() }
}

/// Follows the shell's look on a thread of its own, which also reads the wallpaper. Dropping it ends the thread
/// once it has finished what it is reading.
pub struct LookWatch {
    ask: Sender<()>,
    /// None when Mochi Shell has never run here: there is no folder to watch.
    _file: Option<FileWatch>,
}

impl LookWatch {
    /// Calls `on_change` on the watch's thread with the theme now and whenever it becomes another.
    pub fn start(on_change: impl Fn(Theme) + Send + 'static) -> Self {
        let (ask, asked) = mpsc::channel();
        let _ = ask.send(());
        let on_file = ask.clone();
        let file = mochi_toml().filter(|path| path.parent().is_some_and(|folder| folder.is_dir()));
        let changed = move || {
            let _ = on_file.send(());
        };
        let file = file.and_then(|path| FileWatch::start(&path, changed).ok());
        let run = move || {
            let mut last = None;
            while asked.recv().is_ok() {
                // Several changes at once are one.
                while asked.try_recv().is_ok() {}
                let wallpaper = colours::wallpaper_pixels().and_then(|pixels| dominants(&pixels));
                let names = active_profiles();
                match read(wallpaper, &names.iter().map(String::as_str).collect::<Vec<_>>()) {
                    Ok(theme) if last.as_ref() != Some(&theme) => {
                        last = Some(theme.clone());
                        on_change(theme);
                    }
                    Ok(_) => {}
                    // As in the shell, the last look that worked stays.
                    Err(error) => eprintln!("mochi look: {error}"),
                }
            }
        };
        let _ = std::thread::Builder::new().name("mochi-look".into()).spawn(run);
        Self { ask, _file: file }
    }

    /// Reads everything again: call it on `WindowEvent::SettingChanged` (dark mode, accent, wallpaper) and when a
    /// window of yours comes to the front, since the shell does not say when it changes profiles.
    pub fn refresh(&self) {
        let _ = self.ask.send(());
    }
}

fn read(wallpaper: Option<[Rgba; 2]>, profiles: &[&str]) -> Result<Theme, String> {
    let text = match mochi_toml().map(std::fs::read_to_string) {
        Some(Ok(text)) => text,
        Some(Err(error)) if error.kind() != std::io::ErrorKind::NotFound => {
            return Err(format!("cannot read mochi.toml: {error}"));
        }
        _ => String::new(),
    };
    let glaze = glaze(text.trim_start_matches('\u{feff}'), profiles).map_err(|error| error.to_string())?;
    Ok(from_glaze(&glaze, wallpaper))
}

fn from_glaze(glaze: &GlazeConfig, wallpaper: Option<[Rgba; 2]>) -> Theme {
    let system = SystemColours { dark: colours::dark_mode(), accent: colours::accent(), wallpaper };
    theme::theme(glaze, &system, system::animations_enabled())
}

/// `[glaze]` as the shell applies it: over the flavour and under the profiles. A shell newer than this program may
/// have options elsewhere that this one does not know; then only the parts about looks are read.
pub fn glaze(text: &str, profiles: &[&str]) -> Result<GlazeConfig, ConfigError> {
    let whole = Config::with_profiles(text, profiles);
    let read = whole.or_else(|error| Config::with_profiles(&looks_only(text), &[]).map_err(|_| error));
    read.map(|(config, _)| config.glaze)
}

/// The lines of mochi.toml about looks: `flavour`, `[flavours.…]` and `[glaze…]`.
fn looks_only(text: &str) -> String {
    let (mut top, mut keep) = (true, false);
    let mut out = String::new();
    for line in text.lines() {
        if let Some(table) = line.trim_start().strip_prefix('[') {
            top = false;
            keep = matches!(table.split(['.', ']']).next().map(str::trim), Some("glaze" | "flavours"));
        }
        if keep || (top && line.split('=').next().map(str::trim) == Some("flavour")) {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// The profiles that apply in the running shell; none when it does not run.
fn active_profiles() -> Vec<String> {
    pipe::send(&Request::Profiles.to_string(), SHELL_PATIENCE).map(|line| active(&line)).unwrap_or_default()
}

fn active(reply: &str) -> Vec<String> {
    let fields = poke::read_reply(reply).unwrap_or_default();
    let profiles = fields.iter().find(|(name, _)| name == "profiles").map(|(_, value)| value.items());
    let name = |profile: &Json| {
        let applies = profile.get("active") == Some(&Json::Bool(true));
        applies.then(|| profile.get("name")?.as_str().map(str::to_string)).flatten()
    };
    profiles.unwrap_or_default().iter().filter_map(name).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flavours_and_profiles_count_as_in_the_shell() {
        let text = "flavour = 'kuro'\n[profile.docked]\nscreens = 2\n[profile.docked.glaze]\nradius = 3\n";
        let kuro = glaze("flavour = 'kuro'", &[]).unwrap();
        assert_ne!(kuro, GlazeConfig::default());
        assert_eq!(glaze(text, &[]).unwrap().colour.get_ref(), kuro.colour.get_ref());
        assert_eq!(*glaze(text, &["docked"]).unwrap().radius.get_ref(), 3.0);
    }

    #[test]
    fn options_of_a_newer_shell_do_not_cost_the_look() {
        let text = "flavour = 'kuro'\nfuture = 1\n[bar.main]\nsparkles = true\n[glaze]\nradius = 5\n[unknown]\na = [\n['b'],\n]\n";
        assert!(Config::parse(text).is_err());
        let glaze = glaze(text, &[]).unwrap();
        assert_eq!(*glaze.radius.get_ref(), 5.0);
        assert_eq!(glaze.colour.get_ref(), super::glaze("flavour = 'kuro'", &[]).unwrap().colour.get_ref());
        assert!(super::glaze("[glaze]\nradius = 500", &[]).is_err(), "a wrong look is still an error");
    }

    #[test]
    fn reads_which_profiles_apply() {
        let reply = r#"ok {"held":null,"profiles":[{"name":"day","active":false},{"name":"desk","active":true}]}"#;
        assert_eq!(active(reply), ["desk"]);
        assert!(active("error: no").is_empty() && active("ok").is_empty());
    }
}
