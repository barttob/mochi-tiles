//! The command line.

use std::path::PathBuf;

use tiles_core::layout::Layout;

use crate::release::Task;
use crate::update::Way;

pub const USAGE: &str = "\
Usage:
  mochi-tiles start                        tile the open windows, and those that open, until quit
      --only <program>                     leave the windows of all other programs alone
      --config <file>                      settings other than %APPDATA%\\MochiTiles\\tiles.toml
  mochi-tiles quit                         put every window back and end
  mochi-tiles plan                         say where the open windows would go; moves nothing
      --layout <name>                      dwindle, master, monocle or scrolling, not the settings'
      --picture <file.png>                 draw the main screen's plan too
      --config <file>                      settings other than %APPDATA%\\MochiTiles\\tiles.toml
  mochi-tiles why [program]                say what decided about each open window, the one in front first
      --config <file>                      settings to go by when Mochi Tiles does not run
  mochi-tiles run <command>                have the Mochi Tiles that runs do something, as a shortcut does
      --json                               answer in JSON, also when it failed
  mochi-tiles commands                     list every command
      --json
  mochi-tiles state                        say what is on each workspace
      --json
  mochi-tiles watch                        the same as a line of JSON, now and after each change
  mochi-tiles check [file]                 say what is wrong with the settings
  mochi-tiles restore                      put every window back, also when Mochi Tiles crashed or hangs
  mochi-tiles crashes                      list the reports of crashes; they stay on this PC
  mochi-tiles render                       draw every layout as PNG files, with sample windows
      --light  --scale <percent>  --out <folder>
  mochi-tiles install                      install for this user, or update, and go on if it ran
      --sign-in <on|off>                   whether it starts when you sign in; without it as before
  mochi-tiles update                       look for a new version at github.com
      --install                            and install it, if there is one
  mochi-tiles uninstall                    put every window back and remove it, but keep the settings
      --everything                         the settings and what it remembers too
  mochi-tiles crash-test                   prove that windows come back, on windows it opens itself
      --runs <number>                      100 unless given
  mochi-tiles help";

#[derive(Debug, PartialEq)]
pub enum Role {
    Start {
        config: Option<PathBuf>,
        only: Option<String>,
    },
    Quit,
    Plan(Plan),
    Why {
        program: Option<String>,
        config: Option<PathBuf>,
    },
    Run {
        command: String,
        json: bool,
    },
    Commands {
        json: bool,
    },
    State {
        json: bool,
    },
    Watch,
    Crashes,
    Render(Render),
    Check {
        config: Option<PathBuf>,
    },
    /// `state` is for the crash test, whose windows are written down in a file of its own.
    Restore {
        state: Option<PathBuf>,
    },
    /// `place` is for trying it out, with a folder for everything.
    Install {
        sign_in: Option<bool>,
        /// Says in a box, or by the shell, what came of it: an update has no terminal.
        tell: bool,
        place: Option<PathBuf>,
    },
    Uninstall {
        everything: bool,
        /// In a box, as from Windows' list of apps.
        ask: bool,
        place: Option<PathBuf>,
    },
    Update {
        way: Way,
        place: Option<PathBuf>,
    },
    /// For whoever publishes Mochi Tiles.
    Release(Task),
    CrashTest {
        runs: u32,
    },
    /// Started by this program itself, as are the two after it: watches a process and puts its windows back.
    Keeper {
        watch: u32,
        state: PathBuf,
    },
    Dummies,
    /// Shows that a mode is on, until its input is closed.
    Overlay,
    Shuffle {
        state: PathBuf,
        windows: Vec<isize>,
    },
    Help,
}

#[derive(Debug, Default, PartialEq)]
pub struct Plan {
    pub layout: Option<Layout>,
    pub picture: Option<PathBuf>,
    pub config: Option<PathBuf>,
}

#[derive(Debug, PartialEq)]
pub struct Render {
    pub light: bool,
    pub scale: f32,
    pub out: PathBuf,
}

pub fn parse(arguments: impl IntoIterator<Item = String>) -> Result<Role, String> {
    let mut arguments = arguments.into_iter();
    let role = arguments.next().unwrap_or_else(|| "help".into());
    let mut out = match role.as_str() {
        "start" => Role::Start { config: None, only: None },
        "quit" => Role::Quit,
        "plan" => Role::Plan(Plan::default()),
        "why" => Role::Why { program: None, config: None },
        "run" => Role::Run { command: String::new(), json: false },
        "commands" => Role::Commands { json: false },
        "state" => Role::State { json: false },
        "watch" => Role::Watch,
        "crashes" => Role::Crashes,
        "render" => Role::Render(Render { light: false, scale: 1.0, out: r"target\render".into() }),
        "check" => Role::Check { config: None },
        "restore" => Role::Restore { state: None },
        "install" => Role::Install { sign_in: None, tell: false, place: None },
        "update" => Role::Update { way: Way::Look, place: None },
        "release" => {
            let task = match (arguments.next().as_deref(), arguments.next()) {
                (Some("keygen"), None) => Task::KeyGen,
                (Some("copy-key"), None) => Task::CopyKey,
                (Some("sign"), Some(file)) => Task::Sign(file.into()),
                _ => return Err("release needs keygen, copy-key or sign <file>".into()),
            };
            Role::Release(task)
        }
        "uninstall" => Role::Uninstall { everything: false, ask: false, place: None },
        "crash-test" => Role::CrashTest { runs: 100 },
        "keeper" => Role::Keeper { watch: 0, state: PathBuf::new() },
        "dummies" => Role::Dummies,
        "overlay" => Role::Overlay,
        "shuffle" => Role::Shuffle { state: PathBuf::new(), windows: Vec::new() },
        "help" | "--help" | "-h" => return Ok(Role::Help),
        other => return Err(format!("there is no role {other}")),
    };
    while let Some(argument) = arguments.next() {
        let mut value = || arguments.next().ok_or(format!("{argument} needs a value"));
        match (&mut out, argument.as_str()) {
            (Role::Plan(plan), "--layout") => {
                let name = value()?;
                plan.layout = Some(Layout::parse(&name).ok_or(format!("there is no layout {name}"))?);
            }
            (Role::Plan(plan), "--picture") => plan.picture = Some(value()?.into()),
            (Role::Start { config, .. }, "--config") => *config = Some(value()?.into()),
            (Role::Start { only, .. }, "--only") => *only = Some(value()?),
            (Role::Why { config, .. }, "--config") => *config = Some(value()?.into()),
            (Role::Why { program: program @ None, .. }, name) if !name.starts_with("--") => {
                *program = Some(name.into())
            }
            (Role::Run { json, .. } | Role::Commands { json } | Role::State { json }, "--json") => *json = true,
            (Role::Run { command, .. }, word) if !word.starts_with("--") => {
                *command = format!("{command} {word}").trim_start().into();
            }
            (Role::Plan(plan), "--config") => plan.config = Some(value()?.into()),
            (Role::Render(render), "--light") => render.light = true,
            (Role::Render(render), "--out") => render.out = value()?.into(),
            (Role::Render(render), "--scale") => {
                let percent = value()?.parse::<u16>().ok().filter(|percent| (50..=400).contains(percent));
                render.scale = f32::from(percent.ok_or("--scale must be from 50 to 400")?) / 100.0;
            }
            (Role::Check { config: config @ None }, path) if !path.starts_with("--") => *config = Some(path.into()),
            (Role::Install { sign_in, .. }, "--sign-in") => {
                *sign_in = Some(match value()?.as_str() {
                    "on" => true,
                    "off" => false,
                    _ => return Err("--sign-in is on or off".into()),
                });
            }
            (Role::Install { tell, .. }, "--tell") => *tell = true,
            (Role::Update { way: way @ Way::Look, .. }, "--install") => *way = Way::Install,
            (Role::Update { way: way @ Way::Look, .. }, "--ask") => *way = Way::Ask,
            (Role::Update { way: way @ Way::Look, .. }, "--daily") => *way = Way::Daily,
            (Role::Install { place, .. } | Role::Uninstall { place, .. } | Role::Update { place, .. }, "--in") => {
                *place = Some(value()?.into());
            }
            (Role::Uninstall { everything, .. }, "--everything") => *everything = true,
            (Role::Uninstall { ask, .. }, "--ask") => *ask = true,
            (Role::Restore { state }, "--state") => *state = Some(value()?.into()),
            (Role::CrashTest { runs }, "--runs") => {
                *runs = value()?.parse().ok().filter(|runs| *runs > 0).ok_or("--runs must be a number from 1")?;
            }
            (Role::Keeper { watch, .. }, "--watch") => {
                *watch = value()?.parse().map_err(|_| "--watch must be a process id")?;
            }
            (Role::Keeper { state, .. } | Role::Shuffle { state, .. }, "--state") => *state = value()?.into(),
            (Role::Shuffle { windows, .. }, id) if !id.starts_with("--") => {
                windows.push(id.parse().map_err(|_| "a window is a number")?);
            }
            (_, other) => return Err(format!("{role} does not know {other}")),
        }
    }
    if matches!(&out, Role::Run { command, .. } if command.is_empty()) {
        return Err("run needs a command; `mochi-tiles commands` lists them".into());
    }
    let whole = match &out {
        Role::Keeper { watch, state } => *watch != 0 && !state.as_os_str().is_empty(),
        Role::Shuffle { state, windows } => !windows.is_empty() && !state.as_os_str().is_empty(),
        _ => true,
    };
    if whole { Ok(out) } else { Err(format!("{role} is for Mochi Tiles itself to start")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(line: &str) -> Result<Role, String> {
        parse(line.split_whitespace().map(str::to_string))
    }

    #[test]
    fn reads_roles_and_their_own_options() {
        let plan = Plan { layout: Some(Layout::Master), picture: Some("a.png".into()), config: None };
        assert_eq!(read("plan --layout master --picture a.png"), Ok(Role::Plan(plan)));
        assert_eq!(read("check x.toml"), Ok(Role::Check { config: Some("x.toml".into()) }));
        assert_eq!(read(""), Ok(Role::Help));
        let start = Role::Start { config: None, only: Some("notepad".into()) };
        assert_eq!((read("start --only notepad"), read("quit")), (Ok(start), Ok(Role::Quit)));
        let why = Role::Why { program: Some("notepad".into()), config: None };
        assert_eq!((read("why notepad"), read("why a b").is_err()), (Ok(why), true));
        let run = Role::Run { command: "window.focus left".into(), json: true };
        assert_eq!((read("run window.focus left --json"), read("run --json").is_err()), (Ok(run), true));
        assert_eq!((read("state --json"), read("watch --json").is_err()), (Ok(Role::State { json: true }), true));
        let install = Role::Install { sign_in: Some(false), tell: false, place: None };
        assert_eq!((read("install --sign-in off"), read("install --sign-in").is_err()), (Ok(install), true));
        let update = Role::Update { way: Way::Install, place: None };
        assert_eq!((read("update --install"), read("update --install --ask").is_err()), (Ok(update), true));
        assert_eq!(read("release sign a.txt"), Ok(Role::Release(Task::Sign("a.txt".into()))));
        assert!(read("release").is_err() && read("release sign").is_err());
        assert_eq!(read("restore"), Ok(Role::Restore { state: None }));
        assert_eq!(read("crash-test --runs 8"), Ok(Role::CrashTest { runs: 8 }));
        let keeper = Role::Keeper { watch: 42, state: "a.state".into() };
        assert_eq!(read("keeper --watch 42 --state a.state"), Ok(keeper));
        for wrong in ["tile", "plan --light", "plan --layout spiral", "check a b", "render --scale 5", "plan --config"]
        {
            assert!(read(wrong).is_err(), "{wrong}");
        }
        for wrong in [
            "start notepad",
            "start --only",
            "restore --watch 4",
            "crash-test --runs 0",
            "keeper",
            "keeper --watch 42",
            "shuffle --state a",
        ] {
            assert!(read(wrong).is_err(), "{wrong}");
        }
    }
}
