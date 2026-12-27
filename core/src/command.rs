//! What can be asked of Mochi Tiles by name, in `[keys]` and from other programs.

use std::fmt;

use mochi_core::snap::Dir;

use crate::Id;
use crate::layout::{Layout, Side};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Goes to the window that way, or on to the next screen.
    Focus(Dir),
    /// Goes to the next floating window, and after the last one back to the tiles.
    FocusFloating,
    /// Has the window in use change places with the one that way, or go to the next screen.
    Move(Dir),
    /// Makes the window in use wider (right), narrower (left), taller (down) or lower (up).
    Grow(Dir),
    /// Goes to the window that asked for attention last.
    FocusUrgent,
    Float,
    /// Has the window in use be on every workspace, above others, or on one again.
    Pin,
    Fullscreen,
    Close,
    /// Turns the split the window in use is in.
    Turn,
    Use(Layout),
    /// Shows the workspace of that name, which is made when there is none.
    Show(String),
    NextWorkspace,
    PreviousWorkspace,
    /// The one in use before.
    LastWorkspace,
    /// Has a workspace drop in over the one in use, or go again.
    Toggle(String),
    /// Has the workspace in use go to the next screen that way.
    MoveWorkspace(Dir),
    /// Sends the window in use to a workspace, and stays.
    Send(String),
    /// Takes the window in use along to a workspace.
    Take(String),
    NextLayout,
    /// Has one more window be a large one in the master layout, or one less.
    Masters(bool),
    /// Where those are.
    Side(Side),
    /// Shows one more column of the scrolling layout, or one less.
    Columns(bool),
    /// Chooses the side of the tile in use where the next window opens; None is the next side.
    Open(Option<Dir>),
    /// Makes the window in use a group, which others join, or gives those of its group tiles of their own.
    Group,
    /// Has the window in use share the tile that way.
    Join(Dir),
    /// Has it leave its group.
    LeaveGroup,
    /// Goes to the next tab of its group, or the one before.
    NextTab(bool),
    /// Shows a picture of every workspace to choose from, or takes it away.
    Overview,
    /// Has the keys of a mode of the settings count until it ends.
    StartMode(String),
    EndMode,
    /// Shows the shortcuts in use, or takes them away.
    Shortcuts,
    /// Looks for a new version, and asks whether to install it.
    Update,
    /// Moves nothing and lets go of the other shortcuts, until it is asked for again.
    Pause,
    /// Puts every window back and ends.
    Quit,
}

const DIR: &str = "left|right|up|down";
const WORKSPACE: &str = "workspace";

/// What another program asks for, a line on the pipe. A shell that is older or newer than this program asks too, so the
/// lines have to stay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    /// What decided about each window.
    Why,
    /// What is on each workspace.
    State,
    /// The same each time it changes, told to the process with this id.
    Watch(u32),
    Run(Command),
    /// Goes to a window, wherever it is. The shell asks for it when somebody picks one that is hidden.
    Bring(Id),
}

impl Request {
    pub fn parse(line: &str) -> Result<Self, String> {
        match line.trim() {
            "why" => return Ok(Self::Why),
            "state" => return Ok(Self::State),
            "quit" => return Ok(Self::Run(Command::Quit)),
            _ => {}
        }
        if let Some(pid) = line.trim().strip_prefix("watch ").and_then(|pid| pid.parse().ok()) {
            return Ok(Self::Watch(pid));
        }
        let command = line.trim().strip_prefix("run ").ok_or("expected `run <command>`, `state`, `why` or `quit`")?;
        Self::run(command)
    }

    /// Its line on the pipe, good until this time, milliseconds since 1970: whoever asked is told that nothing came of it when there is
    /// no answer, and that has to be true. Only what changes something needs it, and `quit` has to be understood by older versions.
    pub fn line(&self, until: u64) -> String {
        match self {
            Self::Bring(_) | Self::Run(_) if *self != Self::Run(Command::Quit) => format!("until {until} {self}"),
            _ => self.to_string(),
        }
    }

    /// Reads a line that came at `now`. The shell's do not say how long they are good for.
    pub fn read(line: &str, now: u64) -> Result<Self, String> {
        let timed = line.trim().strip_prefix("until ").and_then(|rest| rest.split_once(' '));
        match timed {
            Some((until, rest)) if until.parse::<u64>().is_ok_and(|until| now <= until) => Self::parse(rest),
            Some(_) => Err("that was asked too long ago".into()),
            None => Self::parse(line),
        }
    }

    /// The one that has a command done.
    pub fn run(command: &str) -> Result<Self, String> {
        let words: Vec<&str> = command.split_whitespace().collect();
        if let ["window.focus", id] = words[..]
            && let Ok(id) = id.parse()
        {
            return Ok(Self::Bring(id));
        }
        Command::parse(command).map(Self::Run)
    }
}

/// Its line on the pipe.
impl fmt::Display for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Why => f.write_str("why"),
            Self::State => f.write_str("state"),
            Self::Watch(pid) => write!(f, "watch {pid}"),
            Self::Run(command) => write!(f, "run {command}"),
            Self::Bring(id) => write!(f, "run window.focus {id}"),
        }
    }
}

/// Of a workspace's name.
pub const LONGEST: usize = 32;

/// Whether a workspace can have this name: one word, since it stands in commands.
pub fn is_workspace(name: &str) -> bool {
    !name.is_empty() && !name.contains(char::is_whitespace) && name.chars().count() <= LONGEST
}

const DIRS: [(Dir, &str); 4] = [(Dir::Left, "left"), (Dir::Right, "right"), (Dir::Up, "up"), (Dir::Down, "down")];

impl Command {
    /// Every command with its default shortcut; an empty one has none.
    pub const DEFAULTS: [(&str, &str); 78] = [
        ("window.focus left", "Mod+H"),
        ("window.focus down", "Mod+J"),
        ("window.focus up", "Mod+K"),
        ("window.focus right", "Mod+L"),
        ("window.focus floating", "Mod+Shift+V"),
        ("window.urgent", "Mod+U"),
        ("window.move left", "Mod+Shift+H"),
        ("window.move down", "Mod+Shift+J"),
        ("window.move up", "Mod+Shift+K"),
        ("window.move right", "Mod+Shift+L"),
        ("window.grow right", "Mod+Plus"),
        ("window.grow left", "Mod+Minus"),
        ("window.grow down", "Mod+Shift+Plus"),
        ("window.grow up", "Mod+Shift+Minus"),
        ("window.float", "Mod+V"),
        ("window.pin", ""),
        ("window.fullscreen", "Mod+F"),
        ("window.close", "Mod+Q"),
        ("layout.turn", "Mod+T"),
        ("layout.next", "Mod+M"),
        ("layout.open next", "Mod+O"),
        ("layout.open left", ""),
        ("layout.open down", ""),
        ("layout.open up", ""),
        ("layout.open right", ""),
        ("layout.use dwindle", ""),
        ("layout.use master", ""),
        ("layout.use monocle", ""),
        ("layout.use scrolling", ""),
        ("layout.columns more", ""),
        ("layout.columns fewer", ""),
        ("layout.masters more", ""),
        ("layout.masters fewer", ""),
        ("layout.side centre", ""),
        ("workspace.show 1", "Mod+1"),
        ("workspace.show 2", "Mod+2"),
        ("workspace.show 3", "Mod+3"),
        ("workspace.show 4", "Mod+4"),
        ("workspace.show 5", "Mod+5"),
        ("workspace.show 6", "Mod+6"),
        ("workspace.show 7", "Mod+7"),
        ("workspace.show 8", "Mod+8"),
        ("workspace.show 9", "Mod+9"),
        ("window.take 1", "Mod+Shift+1"),
        ("window.take 2", "Mod+Shift+2"),
        ("window.take 3", "Mod+Shift+3"),
        ("window.take 4", "Mod+Shift+4"),
        ("window.take 5", "Mod+Shift+5"),
        ("window.take 6", "Mod+Shift+6"),
        ("window.take 7", "Mod+Shift+7"),
        ("window.take 8", "Mod+Shift+8"),
        ("window.take 9", "Mod+Shift+9"),
        ("window.send 1", ""),
        ("workspace.toggle scratchpad", "Mod+S"),
        ("window.send scratchpad", "Mod+Shift+S"),
        ("workspace.next", "Mod+Period"),
        ("workspace.previous", "Mod+Comma"),
        ("workspace.last", "Mod+Backtick"),
        ("workspace.overview", "Mod+W"),
        ("workspace.move left", ""),
        ("workspace.move down", ""),
        ("workspace.move up", ""),
        ("workspace.move right", ""),
        ("group.toggle", "Mod+G"),
        ("group.next", "Mod+N"),
        ("group.previous", "Mod+Shift+N"),
        ("group.join left", ""),
        ("group.join down", ""),
        ("group.join up", ""),
        ("group.join right", ""),
        ("group.leave", ""),
        ("mode.start resize", "Mod+R"),
        ("mode.start group", "Mod+Shift+G"),
        ("mode.end", ""),
        ("tiles.shortcuts", "Mod+I"),
        ("tiles.update", ""),
        ("tiles.pause", "Mod+Shift+P"),
        ("tiles.quit", "Mod+Shift+E"),
    ];

    /// What each command does, for people and scripts: its name, what it takes, and the words.
    pub const ABOUT: [(&str, &str, &str); 35] = [
        (
            "window.focus",
            "left|right|up|down|floating",
            "Go to the window that way, or on to the next screen; to the next floating one; or to the one with that id",
        ),
        ("window.urgent", "", "Go to the window whose program asked for attention last"),
        ("window.move", DIR, "Change places with the window that way, or go to the next screen"),
        ("window.grow", DIR, "Make the window wider (right), narrower (left), taller (down) or lower (up)"),
        ("window.float", "", "Take the window out of its tile, or put it back into one"),
        ("window.pin", "", "Have the window float on every workspace, above others, or on one again"),
        ("window.fullscreen", "", "Give the window the whole screen, or take it back"),
        ("window.close", "", "Close the window, as its own button does"),
        ("window.send", WORKSPACE, "Send the window to a workspace, and stay"),
        ("window.take", WORKSPACE, "Go to a workspace with the window"),
        ("workspace.show", WORKSPACE, "Go to a workspace"),
        ("workspace.toggle", WORKSPACE, "Have a workspace drop in over the one in use, or go again"),
        ("workspace.next", "", "Go to the next workspace of the screen in use"),
        ("workspace.previous", "", "Go to the workspace before it"),
        ("workspace.last", "", "Go to the workspace that was in use before"),
        ("workspace.overview", "", "Show a picture of every workspace to choose from"),
        ("workspace.move", DIR, "Move the workspace to the screen that way"),
        ("layout.turn", "", "Put the window and the one beside it above each other, or back"),
        ("layout.next", "", "Use the next layout"),
        ("layout.open", "next|left|right|up|down", "Choose the side of the tile where the next window opens"),
        ("layout.use", "dwindle|master|monocle|scrolling", "Use that layout"),
        ("layout.columns", "more|fewer", "Show one more column of the scrolling layout, or one less"),
        ("layout.masters", "more|fewer", "Have one more large window in the master layout, or one less"),
        ("layout.side", "left|right|top|bottom|centre", "Have the large windows of the master layout there"),
        ("group.toggle", "", "Make the window a group, whose tile others share, or give those of its group their own"),
        ("group.next", "", "Go to the next tab of the group"),
        ("group.previous", "", "Go to the tab before it"),
        ("group.join", DIR, "Have the window share the tile that way, as a tab"),
        ("group.leave", "", "Have the window leave its group for a tile of its own"),
        ("mode.start", "mode", "Have more keys count, as resize does, until Escape"),
        ("mode.end", "", "End the mode, as Escape does"),
        ("tiles.shortcuts", "", "Show every shortcut in use, or take the list away"),
        ("tiles.update", "", "Look for a new version, and ask whether to install it"),
        ("tiles.pause", "", "Move nothing and let go of the shortcuts, or go on"),
        ("tiles.quit", "", "Put every window back and end"),
    ];

    pub fn parse(text: &str) -> Result<Self, String> {
        let mut words = text.split_whitespace();
        let (name, argument) = (words.next().unwrap_or_default(), words.next());
        let dir = || {
            let found = DIRS.iter().find(|(_, word)| Some(*word) == argument).map(|(dir, _)| *dir);
            found.ok_or(format!("{name} needs left, right, up or down"))
        };
        let workspace = || {
            argument
                .filter(|name| is_workspace(name))
                .map(str::to_string)
                .ok_or(format!("{name} needs a workspace, such as 1 or mail"))
        };
        let (command, takes_one) = match name {
            "window.focus" if argument == Some("floating") => (Self::FocusFloating, true),
            "window.focus" => {
                (Self::Focus(dir().map_err(|_| "window.focus needs left, right, up, down or floating")?), true)
            }
            "window.move" => (Self::Move(dir()?), true),
            "window.grow" => (Self::Grow(dir()?), true),
            "layout.use" => {
                let layout = argument.and_then(Layout::parse);
                (Self::Use(layout.ok_or("layout.use needs dwindle, master, monocle or scrolling")?), true)
            }
            "layout.open" => {
                let side = if argument == Some("next") { None } else { Some(dir()) };
                let side = side.transpose().map_err(|_| "layout.open needs next, left, right, up or down")?;
                (Self::Open(side), true)
            }
            "layout.columns" => match argument {
                Some("more") => (Self::Columns(true), true),
                Some("fewer") => (Self::Columns(false), true),
                _ => return Err("layout.columns needs more or fewer".into()),
            },
            "layout.masters" => match argument {
                Some("more") => (Self::Masters(true), true),
                Some("fewer") => (Self::Masters(false), true),
                _ => return Err("layout.masters needs more or fewer".into()),
            },
            "layout.side" => {
                let side = argument.and_then(Side::parse);
                (Self::Side(side.ok_or("layout.side needs left, right, top, bottom or centre")?), true)
            }
            "workspace.show" => (Self::Show(workspace()?), true),
            "workspace.toggle" => (Self::Toggle(workspace()?), true),
            "workspace.move" => (Self::MoveWorkspace(dir()?), true),
            "window.send" => (Self::Send(workspace()?), true),
            "window.take" => (Self::Take(workspace()?), true),
            "mode.start" => {
                let mode = argument.filter(|name| is_workspace(name));
                (Self::StartMode(mode.ok_or("mode.start needs a mode, such as resize")?.into()), true)
            }
            "group.toggle" => (Self::Group, false),
            "group.next" => (Self::NextTab(true), false),
            "group.previous" => (Self::NextTab(false), false),
            "group.join" => (Self::Join(dir()?), true),
            "group.leave" => (Self::LeaveGroup, false),
            "mode.end" => (Self::EndMode, false),
            "workspace.next" => (Self::NextWorkspace, false),
            "workspace.previous" => (Self::PreviousWorkspace, false),
            "workspace.overview" => (Self::Overview, false),
            "workspace.last" => (Self::LastWorkspace, false),
            "window.urgent" => (Self::FocusUrgent, false),
            "window.float" => (Self::Float, false),
            "window.pin" => (Self::Pin, false),
            "window.fullscreen" => (Self::Fullscreen, false),
            "window.close" => (Self::Close, false),
            "layout.turn" => (Self::Turn, false),
            "layout.next" => (Self::NextLayout, false),
            "tiles.shortcuts" => (Self::Shortcuts, false),
            "tiles.update" => (Self::Update, false),
            "tiles.pause" => (Self::Pause, false),
            "tiles.quit" => (Self::Quit, false),
            _ => return Err(format!("'{name}' is not a command; `mochi-tiles commands` lists them")),
        };
        if words.next().is_some() || argument.is_some() != takes_one {
            return Err(format!("'{text}' says more than {name} takes"));
        }
        Ok(command)
    }

    /// Whether its shortcut stays while everything else is paused.
    pub fn works_paused(&self) -> bool {
        matches!(self, Self::Pause | Self::Quit)
    }

    /// Whether holding its shortcut does it again and again.
    pub fn repeats(&self) -> bool {
        matches!(self, Self::Grow(_))
    }
}

/// As it is written in the settings.
impl fmt::Display for Command {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let word = |dir: &Dir| DIRS.iter().find(|(other, _)| other == dir).map_or("", |(_, word)| word);
        match self {
            Self::Focus(dir) => write!(f, "window.focus {}", word(dir)),
            Self::FocusFloating => f.write_str("window.focus floating"),
            Self::Move(dir) => write!(f, "window.move {}", word(dir)),
            Self::Grow(dir) => write!(f, "window.grow {}", word(dir)),
            Self::Show(name) => write!(f, "workspace.show {name}"),
            Self::Toggle(name) => write!(f, "workspace.toggle {name}"),
            Self::MoveWorkspace(dir) => write!(f, "workspace.move {}", word(dir)),
            Self::Send(name) => write!(f, "window.send {name}"),
            Self::Take(name) => write!(f, "window.take {name}"),
            Self::NextWorkspace => f.write_str("workspace.next"),
            Self::PreviousWorkspace => f.write_str("workspace.previous"),
            Self::Overview => f.write_str("workspace.overview"),
            Self::LastWorkspace => f.write_str("workspace.last"),
            Self::FocusUrgent => f.write_str("window.urgent"),
            Self::Float => f.write_str("window.float"),
            Self::Pin => f.write_str("window.pin"),
            Self::Fullscreen => f.write_str("window.fullscreen"),
            Self::Close => f.write_str("window.close"),
            Self::Turn => f.write_str("layout.turn"),
            Self::Use(layout) => write!(f, "layout.use {}", layout.name()),
            Self::Masters(more) => write!(f, "layout.masters {}", if *more { "more" } else { "fewer" }),
            Self::Open(side) => write!(f, "layout.open {}", side.as_ref().map_or("next", word)),
            Self::Columns(more) => write!(f, "layout.columns {}", if *more { "more" } else { "fewer" }),
            Self::Group => f.write_str("group.toggle"),
            Self::NextTab(forward) => f.write_str(if *forward { "group.next" } else { "group.previous" }),
            Self::Join(dir) => write!(f, "group.join {}", word(dir)),
            Self::LeaveGroup => f.write_str("group.leave"),
            Self::Side(side) => write!(f, "layout.side {}", side.name()),
            Self::StartMode(name) => write!(f, "mode.start {name}"),
            Self::EndMode => f.write_str("mode.end"),
            Self::NextLayout => f.write_str("layout.next"),
            Self::Shortcuts => f.write_str("tiles.shortcuts"),
            Self::Update => f.write_str("tiles.update"),
            Self::Pause => f.write_str("tiles.pause"),
            Self::Quit => f.write_str("tiles.quit"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_is_read_as_it_is_written() {
        for (name, _) in Command::DEFAULTS {
            assert_eq!(Command::parse(name).unwrap().to_string(), name);
        }
        assert_eq!(Command::parse("  window.focus   left "), Ok(Command::Focus(Dir::Left)));
    }

    #[test]
    fn every_command_is_explained_once() {
        let name = |text: &'static str| text.split(' ').next().unwrap();
        for (known, _) in Command::DEFAULTS {
            let of = Command::ABOUT.iter().filter(|(about, ..)| *about == name(known));
            let takes: Vec<bool> = of.map(|(_, takes, _)| !takes.is_empty()).collect();
            assert_eq!(takes, [known.contains(' ')], "{known}");
        }
        assert!(
            Command::ABOUT.iter().all(|(about, ..)| Command::DEFAULTS.iter().any(|(known, _)| name(known) == *about))
        );
    }

    #[test]
    fn requests_are_read_as_they_are_written() {
        for (line, wanted) in [
            ("why", Request::Why),
            ("state", Request::State),
            ("watch 42", Request::Watch(42)),
            ("run window.focus left", Request::Run(Command::Focus(Dir::Left))),
            ("run window.focus 66190", Request::Bring(66190)),
            ("run workspace.show 3", Request::Run(Command::Show("3".into()))),
        ] {
            assert_eq!((Request::parse(line), wanted.to_string().as_str()), (Ok(wanted.clone()), line));
        }
        assert_eq!(Request::parse("quit"), Ok(Request::Run(Command::Quit)));
        let close = Request::Run(Command::Close);
        assert_eq!(
            (Request::read(&close.line(900), 900), Request::read(&close.line(900), 901).is_err()),
            (Ok(close), true)
        );
        assert_eq!(Request::Run(Command::Quit).line(5), "run tiles.quit", "an older version has to end too");
        assert_eq!(Request::read("run window.focus 7", 900), Ok(Request::Bring(7)), "from the shell");
        assert!(Request::read("until", 0).is_err() && Request::read("until x run window.close", 0).is_err());
        for wrong in [
            "",
            "run",
            "run ",
            "window.close",
            "run window.focus 1 2",
            "watch",
            "watch me",
            "run window.focus 99999999999999999999",
        ] {
            assert!(Request::parse(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn mistakes_say_what_is_missing() {
        for (text, says) in [
            ("window.focus", "needs left"),
            ("window.move sideways", "needs left"),
            ("layout.use spiral", "needs dwindle"),
            ("layout.masters", "needs more"),
            ("layout.open", "needs next"),
            ("layout.columns 3", "needs more"),
            ("layout.side middle", "needs left"),
            ("window.float left", "more than"),
            ("window.focus left right", "more than"),
            ("workspace.show", "needs a workspace"),
            ("workspace.show my mail", "more than"),
            ("window.dance", "not a command"),
            ("", "not a command"),
        ] {
            let error = Command::parse(text).unwrap_err();
            assert!(error.contains(says), "{text}: {error}");
        }
    }
}
