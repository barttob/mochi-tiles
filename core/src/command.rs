//! What can be asked of Mochi Tiles by name, in `[keys]` and later from scripts.

use std::fmt;

use mochi_core::snap::Dir;

use crate::layout::Layout;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// Goes to the window that way, or on to the next screen.
    Focus(Dir),
    /// Has the window in use change places with the one that way, or go to the next screen.
    Move(Dir),
    /// Makes the window in use wider (right), narrower (left), taller (down) or lower (up).
    Grow(Dir),
    Float,
    Fullscreen,
    Close,
    /// Turns the split the window in use is in.
    Turn,
    Use(Layout),
    NextLayout,
    /// Moves nothing and lets go of the other shortcuts, until it is asked for again.
    Pause,
    /// Puts every window back and ends.
    Quit,
}

const DIRS: [(Dir, &str); 4] = [(Dir::Left, "left"), (Dir::Right, "right"), (Dir::Up, "up"), (Dir::Down, "down")];

impl Command {
    /// Every command with its default shortcut; an empty one has none.
    pub const DEFAULTS: [(&str, &str); 22] = [
        ("window.focus left", "Mod+H"),
        ("window.focus down", "Mod+J"),
        ("window.focus up", "Mod+K"),
        ("window.focus right", "Mod+L"),
        ("window.move left", "Mod+Shift+H"),
        ("window.move down", "Mod+Shift+J"),
        ("window.move up", "Mod+Shift+K"),
        ("window.move right", "Mod+Shift+L"),
        ("window.grow right", "Mod+Plus"),
        ("window.grow left", "Mod+Minus"),
        ("window.grow down", "Mod+Shift+Plus"),
        ("window.grow up", "Mod+Shift+Minus"),
        ("window.float", "Mod+V"),
        ("window.fullscreen", "Mod+F"),
        ("window.close", "Mod+Q"),
        ("layout.turn", "Mod+T"),
        ("layout.next", "Mod+M"),
        ("layout.use dwindle", ""),
        ("layout.use master", ""),
        ("layout.use monocle", ""),
        ("tiles.pause", "Mod+Shift+P"),
        ("tiles.quit", "Mod+Shift+E"),
    ];

    pub fn parse(text: &str) -> Result<Self, String> {
        let mut words = text.split_whitespace();
        let (name, argument) = (words.next().unwrap_or_default(), words.next());
        let dir = || {
            let found = DIRS.iter().find(|(_, word)| Some(*word) == argument).map(|(dir, _)| *dir);
            found.ok_or(format!("{name} needs left, right, up or down"))
        };
        let (command, takes_one) = match name {
            "window.focus" => (Self::Focus(dir()?), true),
            "window.move" => (Self::Move(dir()?), true),
            "window.grow" => (Self::Grow(dir()?), true),
            "layout.use" => {
                let layout = argument.and_then(Layout::parse);
                (Self::Use(layout.ok_or("layout.use needs dwindle, master or monocle")?), true)
            }
            "window.float" => (Self::Float, false),
            "window.fullscreen" => (Self::Fullscreen, false),
            "window.close" => (Self::Close, false),
            "layout.turn" => (Self::Turn, false),
            "layout.next" => (Self::NextLayout, false),
            "tiles.pause" => (Self::Pause, false),
            "tiles.quit" => (Self::Quit, false),
            _ => return Err(format!("'{name}' is not a command")),
        };
        if words.next().is_some() || argument.is_some() != takes_one {
            return Err(format!("'{text}' says more than {name} takes"));
        }
        Ok(command)
    }

    /// Whether its shortcut stays while everything else is paused.
    pub fn works_paused(self) -> bool {
        matches!(self, Self::Pause | Self::Quit)
    }

    /// Whether holding its shortcut does it again and again.
    pub fn repeats(self) -> bool {
        matches!(self, Self::Grow(_))
    }
}

/// As it is written in the settings.
impl fmt::Display for Command {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let word = |dir: &Dir| DIRS.iter().find(|(other, _)| other == dir).map_or("", |(_, word)| word);
        match self {
            Self::Focus(dir) => write!(f, "window.focus {}", word(dir)),
            Self::Move(dir) => write!(f, "window.move {}", word(dir)),
            Self::Grow(dir) => write!(f, "window.grow {}", word(dir)),
            Self::Float => f.write_str("window.float"),
            Self::Fullscreen => f.write_str("window.fullscreen"),
            Self::Close => f.write_str("window.close"),
            Self::Turn => f.write_str("layout.turn"),
            Self::Use(layout) => write!(f, "layout.use {}", layout.name()),
            Self::NextLayout => f.write_str("layout.next"),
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
    fn mistakes_say_what_is_missing() {
        for (text, says) in [
            ("window.focus", "needs left"),
            ("window.move sideways", "needs left"),
            ("layout.use spiral", "needs dwindle"),
            ("window.float left", "more than"),
            ("window.focus left right", "more than"),
            ("window.dance", "not a command"),
            ("", "not a command"),
        ] {
            let error = Command::parse(text).unwrap_err();
            assert!(error.contains(says), "{text}: {error}");
        }
    }
}
