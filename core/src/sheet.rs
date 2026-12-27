//! The shortcuts in use, in words: which keys, what they do, and which of them belong together on one line.

use mochi_core::hotkey::Hotkey;
use mochi_core::snap::Dir;

use crate::command::Command;
use crate::config::Config;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub name: String,
    pub lines: Vec<Line>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// More than one when the same can be done with other keys too.
    pub keys: Vec<String>,
    pub does: String,
    /// Another program has them, so they do nothing here.
    pub taken: bool,
}

const PARTS: [(&str, &str); 4] =
    [("window.", "Windows"), ("workspace.", "Workspaces"), ("layout.", "Layout"), ("group.", "Groups")];

/// Every shortcut of the settings by what it is for, the keys of each mode that one starts, and what the mouse does.
pub fn sheet(config: &Config, is_taken: impl Fn(&Hotkey) -> bool) -> Vec<Section> {
    let all: Vec<(Hotkey, Command, bool)> =
        in_order(config.shortcuts()).map(|(key, command)| (key, command, is_taken(&key))).collect();
    let mut modes: Vec<(&str, Section)> = Vec::new();
    let mut rest = Vec::new();
    for (key, command, taken) in &all {
        let mode = if let Command::StartMode(mode) = command { Some(mode.as_str()) } else { None };
        let is_new = |mode: &&str| !*taken && !modes.iter().any(|(other, _)| other == mode);
        match mode.filter(is_new).and_then(|mode| Some((mode, config.mode(mode)?))) {
            Some((mode, keys)) => {
                let lines = lines(in_order(keys).map(|(key, command)| (key, command, false)));
                modes.push((mode, Section { name: format!("{}, after {key}", capital(mode)), lines }));
            }
            // The part about the program itself has what is left.
            None => rest.push((*key, command.clone(), *taken)),
        }
    }
    let mut sections = Vec::new();
    for (part, name) in PARTS {
        let of_part = rest.extract_if(.., |(_, command, _)| command.to_string().starts_with(part));
        sections.push(Section { name: name.into(), lines: lines(of_part) });
        if part == "window." && config.mouse.drag {
            let mouse = |button: &str, does: &str| Line {
                keys: vec![format!("{}{button}", held(config.modifiers()))],
                does: does.into(),
                taken: false,
            };
            let lines = vec![mouse("drag", "Move the window"), mouse("right-button drag", "Make it larger or smaller")];
            sections.push(Section { name: "Mouse".into(), lines });
        }
    }
    sections.extend(modes.into_iter().map(|(_, section)| section));
    sections.push(Section { name: "Mochi Tiles".into(), lines: lines(rest.into_iter()) });
    sections.retain(|section| !section.lines.is_empty());
    sections
}

/// As the defaults are, also those that the user changed; others after them.
fn in_order(mut all: Vec<(Hotkey, Command)>) -> impl Iterator<Item = (Hotkey, Command)> {
    all.sort_by_cached_key(|(_, command)| {
        let name = command.to_string();
        Command::DEFAULTS.iter().position(|(known, _)| *known == name).unwrap_or(usize::MAX)
    });
    all.into_iter()
}

pub fn capital(name: &str) -> String {
    let mut letters = name.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// Those that do the same but for a side or a digit are on one line.
fn lines(all: impl Iterator<Item = (Hotkey, Command, bool)>) -> Vec<Line> {
    struct Several {
        what: &'static str,
        modifiers: u32,
        taken: bool,
        /// Which of the shortcuts of its command, for one that has several.
        nth: usize,
        /// Only those of one kind go together: all sides, or all digits.
        kind: Kind,
        keys: Vec<Hotkey>,
        which: Vec<String>,
    }
    let mut seen: Vec<Command> = Vec::new();
    let mut found: Vec<Several> = Vec::new();
    for (key, command, taken) in all {
        let nth = seen.iter().filter(|other| **other == command).count();
        let (what, which, kind) = words(&command);
        let modifiers = key.modifiers;
        let same = found.iter_mut().find(|one| {
            (one.what, one.modifiers, one.taken, one.nth) == (what, modifiers, taken, nth)
                && one.kind == kind
                && kind != Kind::Alone
        });
        match same {
            Some(one) => {
                one.keys.push(key);
                one.which.push(which);
            }
            None => found.push(Several { what, modifiers, taken, nth, kind, keys: vec![key], which: vec![which] }),
        }
        seen.push(command);
    }
    let mut lines: Vec<Line> = Vec::new();
    for one in found {
        let which = match one.kind {
            Kind::Side if one.which.len() == 4 => "that way".into(),
            Kind::Size if one.which.len() == 2 => one.which.join(" or "),
            _ => run(&one.which),
        };
        let does = [one.what, &which].join(" ").trim_end().to_string();
        let names: Vec<String> = one.keys.iter().map(name).collect();
        let keys = format!("{}{}", held(one.modifiers), run(&names));
        match lines.iter_mut().find(|line| line.does == does && line.taken == one.taken) {
            Some(line) => line.keys.push(keys),
            None => lines.push(Line { keys: vec![keys], does, taken: one.taken }),
        }
    }
    lines
}

/// "1 to 9" for digits that follow each other, and commas between others.
fn run(all: &[String]) -> String {
    let digit = |text: &String| text.parse::<u8>().ok().filter(|digit| *digit < 10);
    let digits: Vec<u8> = all.iter().filter_map(digit).collect();
    if digits.len() == all.len() && digits.len() > 2 && digits.windows(2).all(|two| two[1] == two[0] + 1) {
        return format!("{} to {}", digits[0], digits[digits.len() - 1]);
    }
    all.join(", ")
}

/// The modifiers, as they stand before a key.
fn held(modifiers: u32) -> String {
    let key = Hotkey { modifiers, vk: u16::from(b'A') }.to_string();
    key[..key.len() - 1].into()
}

/// A key without its modifiers.
fn name(key: &Hotkey) -> String {
    let name = Hotkey { modifiers: 0, vk: key.vk }.to_string();
    arrow(&name).map_or(name, str::to_string)
}

pub fn arrow(key: &str) -> Option<&'static str> {
    Some(match key {
        "Left" => "\u{2190}",
        "Up" => "\u{2191}",
        "Right" => "\u{2192}",
        "Down" => "\u{2193}",
        _ => return None,
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Alone,
    Side,
    Digit,
    /// Wider or narrower.
    Size,
}

/// What a command does, which one of its kind it is, and which ones it goes together with.
fn words(command: &Command) -> (&'static str, String, Kind) {
    let at = |dir: &Dir| match dir {
        Dir::Left => "at the left",
        Dir::Right => "at the right",
        Dir::Up => "above",
        Dir::Down => "below",
    };
    let side = |what, dir| (what, at(dir).to_string(), Kind::Side);
    let to = |what, name: &String| {
        let is_digit = name.len() == 1 && name.as_bytes()[0].is_ascii_digit();
        (what, name.clone(), if is_digit { Kind::Digit } else { Kind::Alone })
    };
    let more = |more: &bool| if *more { "more" } else { "fewer" }.to_string();
    let alone = |what| (what, String::new(), Kind::Alone);
    match command {
        Command::Focus(dir) => side("Go to the window", dir),
        Command::FocusFloating => alone("Go to the floating windows, and back"),
        Command::Move(Dir::Left) => ("Move the window", "left".into(), Kind::Side),
        Command::Move(Dir::Right) => ("Move the window", "right".into(), Kind::Side),
        Command::Move(Dir::Up) => ("Move the window", "up".into(), Kind::Side),
        Command::Move(Dir::Down) => ("Move the window", "down".into(), Kind::Side),
        Command::Grow(dir) => {
            let word = match dir {
                Dir::Left => "narrower",
                Dir::Right => "wider",
                Dir::Up => "lower",
                Dir::Down => "taller",
            };
            ("Make the window", word.into(), Kind::Size)
        }
        Command::FocusUrgent => alone("Go to the window that asks for attention"),
        Command::Float => alone("Let the window float, or tile it again"),
        Command::Pin => alone("Keep the window on every workspace"),
        Command::Fullscreen => alone("Give the window the whole screen"),
        Command::Close => alone("Close the window"),
        Command::Send(name) => to("Send the window to workspace", name),
        Command::Take(name) => to("Take the window to workspace", name),
        Command::Show(name) => to("Go to workspace", name),
        Command::Toggle(name) => to("Show or hide workspace", name),
        Command::NextWorkspace => alone("Go to the next workspace"),
        Command::PreviousWorkspace => alone("Go to the previous workspace"),
        Command::LastWorkspace => alone("Go to the workspace used last"),
        Command::Overview => alone("Show a picture of every workspace"),
        Command::MoveWorkspace(dir) => side("Move the workspace to the screen", dir),
        Command::Turn => alone("Turn the split"),
        Command::NextLayout => alone("Use the next layout"),
        Command::Use(layout) => ("Use the layout", layout.name().into(), Kind::Alone),
        Command::Open(None) => alone("Choose where the next window opens"),
        Command::Open(Some(dir)) => side("Open the next window", dir),
        Command::Masters(by) => ("Large windows in master:", more(by), Kind::Size),
        Command::Side(side) => ("Large windows in master:", side.name().into(), Kind::Alone),
        Command::Columns(by) => ("Columns in scrolling:", more(by), Kind::Size),
        Command::Group => alone("Make a group with tabs, or end it"),
        Command::NextTab(true) => alone("Go to the next tab"),
        Command::NextTab(false) => alone("Go to the previous tab"),
        Command::Join(dir) => side("Share the tile", dir),
        Command::LeaveGroup => alone("Leave the group"),
        Command::StartMode(name) => ("Start the mode", name.clone(), Kind::Alone),
        Command::EndMode => alone("End the mode"),
        Command::Shortcuts => alone("Show or hide this list"),
        Command::Update => alone("Look for a new version"),
        Command::Pause => alone("Pause, or go on"),
        Command::Quit => alone("Put every window back and quit"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: &str, taken: &[&str]) -> Vec<String> {
        let taken: Vec<Hotkey> = taken.iter().map(|key| Hotkey::parse(key).unwrap()).collect();
        let sections = sheet(&Config::parse(text).unwrap(), |key| taken.contains(key));
        let line =
            |line: &Line| format!("{}: {}{}", line.keys.join(" | "), line.does, if line.taken { " !" } else { "" });
        sections
            .iter()
            .flat_map(|part| std::iter::once(format!("# {}", part.name)).chain(part.lines.iter().map(line)))
            .collect()
    }

    #[test]
    fn shortcuts_that_belong_together_share_a_line() {
        let all = said("", &[]);
        for line in [
            "Alt+H, J, K, L: Go to the window that way",
            "Alt+Plus, Minus: Make the window wider or narrower",
            "Alt+Shift+1 to 9: Take the window to workspace 1 to 9",
            "Alt+Shift+S: Send the window to workspace scratchpad",
            "Alt+drag: Move the window",
            "# Resize, after Alt+R",
            "\u{2192}, \u{2190}, \u{2193}, \u{2191} | L, H, J, K: Make the window wider, narrower, taller, lower",
            "Space: Leave the group",
            "Alt+I: Show or hide this list",
        ] {
            assert!(all.contains(&line.to_string()), "{line} is not in {all:#?}");
        }
        assert!(!all.iter().any(|line| line.contains("Start the mode")), "its keys say it");
    }

    #[test]
    fn it_says_what_the_settings_say() {
        let own = "mod = 'Win+Alt'\n[mouse]\ndrag = false\n[keys]\n'window.focus left' = 'Mod+H, Mod+Left'\n'window.focus up' = ''\n\
                   'workspace.show 5' = ''\n'workspace.show mail' = 'Mod+M'\n'mode.start resize' = ''\n'mode.end' = 'Mod+X'\n'mode.start go' = 'Mod+G'\n\
                   [mode.go]\nkeys = { 'workspace.show 1' = 'W' }";
        let all = said(own, &["Win+Alt+L", "Win+Alt+Shift+G"]);
        for line in [
            "Win+Alt+H, J: Go to the window at the left, below",
            "Win+Alt+L: Go to the window at the right !",
            "Win+Alt+\u{2190}: Go to the window at the left",
            "Win+Alt+1, 2, 3, 4, 6, 7, 8, 9: Go to workspace 1, 2, 3, 4, 6, 7, 8, 9",
            "Win+Alt+M: Go to workspace mail",
            "# Go, after Win+Alt+G",
            "Win+Alt+Shift+G: Start the mode group !",
            "Win+Alt+X: End the mode",
            "W: Go to workspace 1",
        ] {
            assert!(all.contains(&line.to_string()), "{line} is not in {all:#?}");
        }
        assert!(
            !all.iter().any(|line| line.contains("Mouse") || line.contains("Resize, ") || line.contains("Group, "))
        );
    }

    #[test]
    fn no_shortcut_is_left_out() {
        // Each command with a key of its own, but for those of a mode.
        let keys: Vec<String> =
            (1..=24).flat_map(|f| ["", "Shift+", "Ctrl+", "Win+"].map(|with| format!("{with}F{f}"))).collect();
        let own: String =
            Command::DEFAULTS.iter().zip(&keys).map(|((name, _), key)| format!("'{name}' = '{key}'\n")).collect();
        let all = said(&format!("[keys]\n{own}"), &[]).join("\n");
        assert_eq!(all.matches('F').count(), Command::DEFAULTS.len(), "{all}");
        assert!(all.lines().all(|line| !line.ends_with(": ") && !line.ends_with(" !")));
    }
}
