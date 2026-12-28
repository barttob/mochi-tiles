//! tiles.toml: Mochi Tiles' settings. Colours, corners and motion are not among them: those are Mochi Shell's
//! `[glaze]`.
//!
//! Every table refuses names it does not know and checks its values, so a mistake is shown with its line and the last
//! settings that worked stay.

use std::collections::BTreeMap;

use mochi_core::config::{ConfigError, line_of};
use mochi_core::hotkey::Hotkey;
use mochi_core::keys::vk;
use serde::Deserialize;
use toml::Spanned;

use crate::command::{Command, LONGEST, is_workspace};
use crate::layout::{Layout, MASTERS, Side};
use crate::why::Reason;
use crate::world::{numbered, plain};

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Config {
    /// What `Mod` stands for in `keys`.
    #[serde(rename = "mod")]
    modifier: Spanned<String>,
    /// The shortcuts that differ from `Command::DEFAULTS`, by command.
    keys: Keys,
    /// More shortcuts that apply only while their mode lasts, by its name.
    #[serde(rename = "mode")]
    modes: BTreeMap<Spanned<String>, ModeConfig>,
    pub layout: LayoutConfig,
    pub gaps: Gaps,
    pub mouse: Mouse,
    pub motion: Motion,
    pub games: Games,
    pub updates: Updates,
    #[serde(rename = "workspaces")]
    pub numbers: Numbers,
    /// What is different about some workspaces, by name.
    #[serde(rename = "workspace")]
    pub workspaces: Workspaces,
    /// The first that fits a window decides.
    #[serde(rename = "rule")]
    pub rules: Vec<Spanned<Rule>>,
    /// The line each of them begins in.
    #[serde(skip)]
    rule_lines: Vec<usize>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            modifier: spanned("Alt".into()),
            keys: Keys::new(),
            modes: BTreeMap::new(),
            layout: LayoutConfig::default(),
            gaps: Gaps::default(),
            mouse: Mouse::default(),
            motion: Motion::default(),
            games: Games::default(),
            updates: Updates::default(),
            numbers: Numbers::default(),
            workspaces: Workspaces::new(),
            rules: Vec::new(),
            rule_lines: Vec::new(),
        }
    }
}

/// Ends every mode.
pub const ESCAPE: Hotkey = Hotkey { modifiers: 0, vk: vk::ESCAPE };

/// Shortcuts by command, several of them with commas between.
type Keys = BTreeMap<Spanned<String>, Spanned<String>>;

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct ModeConfig {
    keys: Keys,
}

/// The modes that are there without settings, and their keys.
const MODES: [(&str, &[(&str, &str)]); 2] = [("resize", &RESIZE_KEYS), ("group", &GROUP_KEYS)];
const RESIZE_KEYS: [(&str, &str); 4] = [
    ("window.grow left", "Left, H"),
    ("window.grow down", "Down, J"),
    ("window.grow up", "Up, K"),
    ("window.grow right", "Right, L"),
];
const GROUP_KEYS: [(&str, &str); 5] = [
    ("group.join left", "Left, H"),
    ("group.join down", "Down, J"),
    ("group.join up", "Up, K"),
    ("group.join right", "Right, L"),
    ("group.leave", "Space"),
];

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct LayoutConfig {
    pub default: Layout,
    /// The large windows' share in the master layout, percent.
    pub master: Spanned<f32>,
    /// How many of the first windows are large there.
    pub masters: Spanned<usize>,
    /// Where they are.
    pub side: Side,
    /// How many columns of the scrolling layout are in view.
    pub columns: Spanned<usize>,
}

impl Default for LayoutConfig {
    fn default() -> Self {
        Self {
            default: Layout::default(),
            master: spanned(55.0),
            masters: spanned(1),
            side: Side::default(),
            columns: spanned(2),
        }
    }
}

/// DIPs.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Gaps {
    /// Between windows.
    pub inner: Spanned<f32>,
    /// Between windows and the edges of the screen, or Mochi's Bar.
    pub outer: Spanned<f32>,
    /// Whether a window that is the only one to be seen has them too, and a border.
    pub alone: bool,
}

impl Default for Gaps {
    fn default() -> Self {
        Self { inner: spanned(8.0), outer: spanned(8.0), alone: true }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Mouse {
    /// With `Mod` held, the left button moves the window under the pointer and the right one resizes it.
    pub drag: bool,
    /// The window that the pointer comes to gets the keyboard.
    pub focus: bool,
    /// The pointer goes to the window that a command gives the keyboard to.
    pub follow: bool,
}

impl Default for Mouse {
    fn default() -> Self {
        Self { drag: true, focus: false, follow: false }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Motion {
    /// Windows glide to another place, if Mochi's own things move too.
    pub windows: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Games {
    /// Whether the shortcuts stay ours while a game has a whole screen. Pausing and quitting always do.
    pub shortcuts: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Updates {
    /// Looks once a day whether there is a new version, and says so. Without it only when asked.
    pub daily: bool,
}

/// What the numbers of workspaces are.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Numbers {
    /// Whether each screen has its own, instead of one row for all.
    pub separate: bool,
}

pub type Workspaces = BTreeMap<Spanned<String>, WorkspaceConfig>;

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct WorkspaceConfig {
    /// The number of the screen it belongs to, from 1, which is the main one.
    pub screen: Option<Spanned<usize>>,
    /// The layout it begins with.
    pub layout: Option<Layout>,
    /// The large windows of its master layout.
    pub masters: Option<Spanned<usize>>,
    pub side: Option<Side>,
    /// The columns in view of its scrolling layout.
    pub columns: Option<Spanned<usize>>,
    pub gaps: OwnGaps,
    /// Whether it is there also without a window.
    pub keep: bool,
}

/// Those that are not given are as everywhere.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct OwnGaps {
    pub inner: Option<Spanned<f32>>,
    pub outer: Option<Spanned<f32>>,
    pub alone: Option<bool>,
}

fn spanned<T>(value: T) -> Spanned<T> {
    Spanned::new(0..0, value)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Treat {
    Tile,
    /// Managed, but it keeps its own place.
    Float,
    /// Left alone altogether.
    Ignore,
}

/// What to do with the windows that fit all of what is given. `*` stands for any text; case does not matter.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    /// The program's file name without `.exe`.
    pub exe: Option<String>,
    pub title: Option<String>,
    pub class: Option<String>,
    /// Without it, as if there were no rule.
    #[serde(rename = "do")]
    pub treat: Option<Treat>,
    /// The workspace it opens on.
    pub workspace: Option<String>,
    /// How large it is when it opens, DIPs. It floats then, as with the next.
    pub size: Option<(f32, f32)>,
    pub place: Option<Anchor>,
    /// Whether it has the keyboard when it opens.
    pub focus: Option<bool>,
    /// Shown on every workspace and above other windows.
    #[serde(default)]
    pub pinned: bool,
}

/// Where on its screen a window opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Anchor {
    Centre,
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Anchor {
    /// Which side it is at, across and down: -1 is the left or upper one, 0 the middle.
    pub(crate) fn sides(self) -> (i32, i32) {
        match self {
            Self::Centre => (0, 0),
            Self::Left => (-1, 0),
            Self::Right => (1, 0),
            Self::Top => (0, -1),
            Self::Bottom => (0, 1),
            Self::TopLeft => (-1, -1),
            Self::TopRight => (1, -1),
            Self::BottomLeft => (-1, 1),
            Self::BottomRight => (1, 1),
        }
    }
}

/// What a rule says of the moment a window opens. Later the user decides.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Opening {
    pub workspace: Option<String>,
    pub size: Option<(f32, f32)>,
    pub place: Option<Anchor>,
    /// It gets a place, but the keyboard stays where it is.
    pub quiet: bool,
    pub pinned: bool,
}

/// What a window is told apart by.
#[derive(Clone, Copy, Debug, Default)]
pub struct Traits<'a> {
    /// The program's full path or file name.
    pub exe: &'a str,
    pub title: &'a str,
    pub class: &'a str,
    /// It stays above other windows, such as a browser's picture in picture.
    pub topmost: bool,
    /// Its size cannot be changed, as with many small tools.
    pub fixed: bool,
}

/// A program's name without its folder and `.exe`.
pub fn program(exe: &str) -> &str {
    let file = exe.rsplit(['\\', '/']).next().unwrap_or_default();
    match file.rsplit_once('.') {
        Some((stem, end)) if end.eq_ignore_ascii_case("exe") => stem,
        _ => file,
    }
}

impl Rule {
    fn fits(&self, window: Traits) -> bool {
        let exe = program(window.exe);
        let fits = |wanted: &Option<String>, has: &str| wanted.as_deref().is_none_or(|wanted| like(wanted, has));
        fits(&self.exe, exe) && fits(&self.title, window.title) && fits(&self.class, window.class)
    }

    /// Whether what it says makes sense only for a window that floats.
    fn wants_float(&self) -> bool {
        self.size.is_some() || self.place.is_some() || self.pinned
    }

    fn mistake(&self) -> Option<String> {
        let says = self.treat.is_some() || self.workspace.is_some() || self.focus.is_some() || self.wants_float();
        let good = |size: f32| (50.0..=10_000.0).contains(&size);
        let wrong = if self.exe.is_none() && self.title.is_none() && self.class.is_none() {
            "a rule needs exe, title or class"
        } else if !says {
            "a rule needs something to do, such as do = \"float\" or workspace = \"mail\""
        } else if self.treat == Some(Treat::Tile) && self.wants_float() {
            "size, place and pinned are for windows that float, not for do = \"tile\""
        } else if self.treat == Some(Treat::Ignore)
            && (self.workspace.is_some() || self.focus.is_some() || self.wants_float())
        {
            "a window that is ignored is left alone altogether"
        } else if self.pinned && self.workspace.is_some() {
            "a pinned window is on every workspace, and so on none of its own"
        } else if self.workspace.as_ref().is_some_and(|name| !is_workspace(name)) {
            return Some(format!("a workspace's name is one word of up to {LONGEST} letters"));
        } else if self.size.is_some_and(|(width, height)| !good(width) || !good(height)) {
            "size is a width and a height from 50 to 10000, such as [900, 600]"
        } else {
            return None;
        };
        Some(wrong.into())
    }
}

/// Whether `text` is `pattern`, in which `*` stands for any text, compared without case.
fn like(pattern: &str, text: &str) -> bool {
    let (pattern, text) = (pattern.to_lowercase(), text.to_lowercase());
    let Some((start, rest)) = pattern.split_once('*') else { return pattern == text };
    let Some(mut left) = text.strip_prefix(start) else { return false };
    let mut parts: Vec<&str> = rest.split('*').collect();
    let end = parts.pop().unwrap_or_default();
    for part in parts {
        // The earliest place leaves the most for what follows.
        let Some(at) = left.find(part) else { return false };
        left = &left[at + part.len()..];
    }
    left.ends_with(end)
}

impl Config {
    pub fn parse(text: &str) -> Result<Self, ConfigError> {
        let mut config: Self = toml::from_str(text).map_err(|error| {
            let at = error.span().map_or(0, |span| span.start);
            ConfigError::at(text, at, error.message())
        })?;
        let range = |value: &Spanned<f32>, name: &str, min: f32, max: f32| {
            let v = *value.get_ref();
            let wrong =
                || ConfigError::at(text, value.span().start, format!("{name} must be from {min} to {max}, not {v}"));
            (min..=max).contains(&v).then_some(()).ok_or_else(wrong)
        };
        range(&config.layout.master, "master", 10.0, 90.0)?;
        let count = |value: &Spanned<usize>, name: &str| {
            let (at, count) = (value.span().start, value.get_ref());
            let wrong = || ConfigError::at(text, at, format!("{name} must be from 1 to {MASTERS}, not {count}"));
            (1..=MASTERS).contains(count).then_some(()).ok_or_else(wrong)
        };
        count(&config.layout.masters, "masters")?;
        count(&config.layout.columns, "columns")?;
        range(&config.gaps.inner, "inner", 0.0, 64.0)?;
        range(&config.gaps.outer, "outer", 0.0, 64.0)?;
        if let Err(message) = config.hotkeys("Mod+A", false) {
            return Err(ConfigError::at(text, config.modifier.span().start, message));
        }
        config.check_keys(text, &config.keys, false)?;
        for (name, mode) in &config.modes {
            let wrong = |message: String| Err(ConfigError::at(text, name.span().start, message));
            if !is_workspace(name.get_ref()) {
                return wrong(format!("a mode's name is one word of up to {LONGEST} letters"));
            }
            config.check_keys(text, &mode.keys, true)?;
            if config.mode(name.get_ref()).is_none_or(|keys| keys.is_empty()) {
                return wrong("a mode needs keys".into());
            }
        }
        for (name, own) in &config.workspaces {
            let wrong = |at: usize, message: String| Err(ConfigError::at(text, at, message));
            if !is_workspace(name.get_ref()) {
                return wrong(name.span().start, format!("a workspace's name is one word of up to {LONGEST} letters"));
            }
            if config.numbers.separate {
                let short = plain(name.get_ref());
                if short != *name.get_ref() {
                    return wrong(name.span().start, format!("a workspace of screen 1 is just [workspace.{short}]"));
                }
                if let (Some((_, number)), Some(screen)) = (numbered(&short), &own.screen) {
                    let says =
                        format!("every screen has its own {number}; that of screen 2 is [workspace.\"2:{number}\"]");
                    return wrong(screen.span().start, says);
                }
            }
            if let Some(screen) = own.screen.as_ref().filter(|screen| *screen.get_ref() == 0) {
                return wrong(screen.span().start, "screens are counted from 1, which is the main one".into());
            }
            own.masters.as_ref().map_or(Ok(()), |masters| count(masters, "masters"))?;
            own.columns.as_ref().map_or(Ok(()), |columns| count(columns, "columns"))?;
            own.gaps.inner.as_ref().map_or(Ok(()), |inner| range(inner, "inner", 0.0, 64.0))?;
            own.gaps.outer.as_ref().map_or(Ok(()), |outer| range(outer, "outer", 0.0, 64.0))?;
        }
        for rule in &config.rules {
            if let Some(mistake) = rule.get_ref().mistake() {
                return Err(ConfigError::at(text, rule.span().start, mistake));
            }
        }
        config.rule_lines = config.rules.iter().map(|rule| line_of(text, rule.span().start)).collect();
        Ok(config)
    }

    /// `plain` is for the keys of a mode, which need no modifier.
    fn check_keys(&self, text: &str, keys: &Keys, plain: bool) -> Result<(), ConfigError> {
        let wrong = |at: usize, message: String| Err(ConfigError::at(text, at, message));
        let mut seen: Vec<(Command, Vec<Hotkey>)> = Vec::new();
        // As they are in the file, so that of two the second is the wrong one.
        let mut keys: Vec<_> = keys.iter().collect();
        keys.sort_by_key(|(name, _)| name.span().start);
        for (name, shortcuts) in keys {
            let command = match Command::parse(name.get_ref()) {
                Ok(command) => command,
                Err(message) => return wrong(name.span().start, message),
            };
            if let Command::StartMode(mode) = &command
                && self.mode(mode).is_none()
            {
                return wrong(name.span().start, format!("there is no [mode.{mode}]"));
            }
            let hotkeys = match self.hotkeys(shortcuts.get_ref(), plain) {
                Ok(hotkeys) => hotkeys,
                Err(message) => return wrong(shortcuts.span().start, message),
            };
            if hotkeys.contains(&ESCAPE) {
                return wrong(shortcuts.span().start, "Escape ends every mode, and can do nothing else".into());
            }
            if seen.iter().any(|(other, _)| *other == command) {
                return wrong(name.span().start, format!("{command} is there twice"));
            }
            for hotkey in &hotkeys {
                if let Some((other, _)) = seen.iter().find(|(_, others)| others.contains(hotkey)) {
                    return wrong(shortcuts.span().start, format!("{hotkey} is for {other} already"));
                }
            }
            seen.push((command, hotkeys));
        }
        Ok(())
    }

    /// Reads shortcuts, in which `Mod` is the modifier of the settings; none for an empty text. Only with `plain` may a key
    /// stand alone, which would be taken from every program.
    fn hotkeys(&self, text: &str, plain: bool) -> Result<Vec<Hotkey>, String> {
        if text.trim().is_empty() {
            return Ok(Vec::new());
        }
        let part = |part: &str| {
            let part = part.trim();
            if part.eq_ignore_ascii_case("mod") { self.modifier.get_ref().clone() } else { part.into() }
        };
        let read = |one: &str| {
            if plain && !one.contains('+') {
                // The shell's parser wants a modifier.
                return Hotkey::parse(&format!("Alt+{one}")).map(|hotkey| Hotkey { modifiers: 0, ..hotkey });
            }
            Hotkey::parse(&one.split('+').map(part).collect::<Vec<String>>().join("+"))
        };
        text.split(',').map(read).collect()
    }

    /// What `Mod` stands for, as the bits of a `Hotkey`.
    pub fn modifiers(&self) -> u32 {
        self.hotkeys("Mod+A", false).ok().and_then(|keys| Some(keys.first()?.modifiers)).unwrap_or(0)
    }

    /// The shortcuts in use.
    pub fn shortcuts(&self) -> Vec<(Hotkey, Command)> {
        self.with_defaults(&Command::DEFAULTS, &self.keys, false)
    }

    /// The workspaces that a shortcut has drop in over others.
    pub fn scratchpads(&self) -> Vec<String> {
        let name = |(_, command)| if let Command::Toggle(name) = command { Some(name) } else { None };
        self.shortcuts().into_iter().filter_map(name).collect()
    }

    /// The keys of a mode, without Escape, which ends every one. None when there is no such mode.
    pub fn mode(&self, name: &str) -> Option<Vec<(Hotkey, Command)>> {
        let own = self.modes.get(name).map(|mode| &mode.keys);
        let defaults = MODES.iter().find(|(mode, _)| *mode == name).map_or(&[][..], |(_, keys)| *keys);
        (own.is_some() || !defaults.is_empty()).then(|| self.with_defaults(defaults, own.unwrap_or(&Keys::new()), true))
    }

    /// The user's shortcuts and those of the defaults that they leave: a command has the user's or the default ones, and a
    /// key of the user's is taken from the default that has it.
    fn with_defaults(&self, defaults: &[(&str, &str)], own: &Keys, plain: bool) -> Vec<(Hotkey, Command)> {
        // What cannot be read was refused by `parse`.
        let read = |name: &str, keys: &str| Some((self.hotkeys(keys, plain).ok()?, Command::parse(name).ok()?));
        let own: Vec<(Vec<Hotkey>, Command)> =
            own.iter().filter_map(|(name, keys)| read(name.get_ref(), keys.get_ref())).collect();
        let each = |(keys, command): (Vec<Hotkey>, Command)| {
            keys.into_iter().map(move |hotkey| (hotkey, command.clone())).collect::<Vec<_>>()
        };
        let free = |(hotkey, command): &(Hotkey, Command)| {
            !own.iter().any(|(keys, other)| other == command || keys.contains(hotkey))
        };
        let defaults = defaults.iter().filter_map(|(name, keys)| read(name, keys)).flat_map(each).filter(free);
        defaults.chain(own.iter().cloned().flat_map(each)).collect()
    }

    /// What to do with a window: as its first rule says; without one, windows kept on top and those of a fixed size float
    /// and others tile.
    pub fn treat(&self, window: Traits) -> (Treat, Reason) {
        let rule = self.rules.iter().zip(&self.rule_lines).find(|(rule, _)| rule.get_ref().fits(window));
        let says = rule.and_then(|(rule, line)| {
            let rule = rule.get_ref();
            Some((rule.treat.or(rule.wants_float().then_some(Treat::Float))?, *line))
        });
        match says {
            Some((treat, line)) => (treat, Reason::Rule(line)),
            None if window.topmost => (Treat::Float, Reason::OnTop),
            None if window.fixed => (Treat::Float, Reason::Fixed),
            None => (Treat::Tile, Reason::Ordinary),
        }
    }
}

impl Config {
    /// What else the first rule that fits says of a window that opens.
    pub fn opening(&self, window: Traits) -> Opening {
        let rule = self.rules.iter().map(Spanned::get_ref).find(|rule| rule.fits(window));
        rule.map_or_else(Opening::default, |rule| Opening {
            workspace: rule
                .workspace
                .as_ref()
                .map(|name| if self.numbers.separate { plain(name) } else { name.clone() }),
            size: rule.size,
            place: rule.place,
            quiet: rule.focus == Some(false),
            pinned: rule.pinned,
        })
    }
}

/// Whether what is to be done with a window changed with the settings, so that it is done anew. Otherwise what became of
/// the window stays: its user may have made it float.
pub fn is_news(old: (Treat, Reason), new: (Treat, Reason)) -> bool {
    let by_rule = |reason| matches!(reason, Reason::Rule(_));
    // A new rule counts also when it says what would have been done anyway: the window may float for want of room.
    old.0 != new.0 || by_rule(new.1) && !by_rule(old.1)
}

/// What a new tiles.toml holds: every option at its default, switched off.
pub const TEMPLATE: &str = "\
# tiles.toml: Mochi Tiles settings.
# Colours, corners and motion are Mochi Shell's: [glaze] in mochi.toml, or Mochi Tune.

# mod = \"Alt\"                   # what Mod stands for in [keys]: Alt, Win, Win+Alt …

# [keys]                        # a line changes one shortcut, the others stay; \"\" switches one off, commas are for several
# \"window.focus left\" = \"Mod+H\"          # goes to the window that way, or on to the next screen
# \"window.focus down\" = \"Mod+J\"
# \"window.focus up\" = \"Mod+K\"
# \"window.focus right\" = \"Mod+L\"
# \"window.focus floating\" = \"Mod+Shift+V\"  # goes to the next floating window, and after the last one back to the tiles
# \"window.urgent\" = \"Mod+U\"              # goes to the window that asked for attention last
# \"window.move left\" = \"Mod+Shift+H\"     # changes places with the window that way, or goes to the next screen
# \"window.move down\" = \"Mod+Shift+J\"
# \"window.move up\" = \"Mod+Shift+K\"
# \"window.move right\" = \"Mod+Shift+L\"
# \"window.grow right\" = \"Mod+Plus\"       # wider; hold it to go on
# \"window.grow left\" = \"Mod+Minus\"       # narrower
# \"window.grow down\" = \"Mod+Shift+Plus\"  # taller
# \"window.grow up\" = \"Mod+Shift+Minus\"   # lower
# \"window.float\" = \"Mod+V\"               # out of its tile, or back into one
# \"window.pin\" = \"\"                     # on every workspace and above others, or on one again
# \"window.fullscreen\" = \"Mod+F\"
# \"window.close\" = \"Mod+Q\"
# \"layout.turn\" = \"Mod+T\"                # beside each other, or one above the other
# \"layout.next\" = \"Mod+M\"
# \"layout.open next\" = \"Mod+O\"         # chooses where the next window opens; again, the next side, and then off
# \"layout.open left\" = \"\"
# \"layout.open down\" = \"\"
# \"layout.open up\" = \"\"
# \"layout.open right\" = \"\"
# \"layout.use dwindle\" = \"\"              # the layouts by name: dwindle, master, monocle, scrolling
# \"layout.use master\" = \"\"
# \"layout.use monocle\" = \"\"
# \"layout.use scrolling\" = \"\"
# \"layout.columns more\" = \"\"           # one more column in view in the scrolling layout
# \"layout.columns fewer\" = \"\"
# \"layout.masters more\" = \"\"           # one more large window in the master layout
# \"layout.masters fewer\" = \"\"
# \"layout.side centre\" = \"\"            # where those are: left, right, top, bottom, centre
# \"workspace.show 1\" = \"Mod+1\"          # a name will do as well: \"workspace.show mail\"
# \"workspace.show 2\" = \"Mod+2\"
# \"workspace.show 3\" = \"Mod+3\"
# \"workspace.show 4\" = \"Mod+4\"
# \"workspace.show 5\" = \"Mod+5\"
# \"workspace.show 6\" = \"Mod+6\"
# \"workspace.show 7\" = \"Mod+7\"
# \"workspace.show 8\" = \"Mod+8\"
# \"workspace.show 9\" = \"Mod+9\"
# \"window.take 1\" = \"Mod+Shift+1\"       # goes there with the window
# \"window.take 2\" = \"Mod+Shift+2\"
# \"window.take 3\" = \"Mod+Shift+3\"
# \"window.take 4\" = \"Mod+Shift+4\"
# \"window.take 5\" = \"Mod+Shift+5\"
# \"window.take 6\" = \"Mod+Shift+6\"
# \"window.take 7\" = \"Mod+Shift+7\"
# \"window.take 8\" = \"Mod+Shift+8\"
# \"window.take 9\" = \"Mod+Shift+9\"
# \"window.send 1\" = \"\"                   # sends the window there and stays; for any workspace
# \"workspace.toggle scratchpad\" = \"Mod+S\"      # drops in over the workspace in use, and goes again; any name will do
# \"window.send scratchpad\" = \"Mod+Shift+S\"
# \"workspace.next\" = \"Mod+Period\"       # of the screen in use
# \"workspace.previous\" = \"Mod+Comma\"
# \"workspace.last\" = \"Mod+Backtick\"     # the one in use before
# \"workspace.overview\" = \"Mod+W\"      # a picture of every workspace to choose from
# \"workspace.move left\" = \"\"             # the whole workspace goes to the screen that way
# \"workspace.move down\" = \"\"
# \"workspace.move up\" = \"\"
# \"workspace.move right\" = \"\"
# \"group.toggle\" = \"Mod+G\"             # a tile that several windows share, with tabs; what opens while it is in use joins it
# \"group.next\" = \"Mod+N\"
# \"group.previous\" = \"Mod+Shift+N\"
# \"group.join left\" = \"\"              # shares the tile that way
# \"group.join down\" = \"\"
# \"group.join up\" = \"\"
# \"group.join right\" = \"\"
# \"group.leave\" = \"\"
# \"mode.start group\" = \"Mod+Shift+G\"   # below
# \"mode.start resize\" = \"Mod+R\"        # more keys until Escape, or until none was pressed for a while
# \"mode.end\" = \"\"                       # as Escape does
# \"tiles.shortcuts\" = \"Mod+I\"         # shows every shortcut in use; again, or Escape, and they are gone
# \"tiles.update\" = \"\"                   # looks for a new version, and asks whether to install it
# \"tiles.pause\" = \"Mod+Shift+P\"          # moves nothing and frees the other shortcuts, until pressed again
# \"tiles.quit\" = \"Mod+Shift+E\"           # puts every window back and ends, also while paused

# Keys that count only while a mode lasts, here the two there are. A table for each: \"mode.start <name>\" starts it.
# [mode.resize]
# keys = { \"window.grow left\" = \"Left, H\", \"window.grow down\" = \"Down, J\", \"window.grow up\" = \"Up, K\", \"window.grow right\" = \"Right, L\" }
# [mode.group]
# keys = { \"group.join left\" = \"Left, H\", \"group.join down\" = \"Down, J\", \"group.join up\" = \"Up, K\", \"group.join right\" = \"Right, L\", \"group.leave\" = \"Space\" }

# [layout]
# default = \"dwindle\"           # dwindle | master | monocle | scrolling
# master = 55                   # 10 to 90: the large windows' share in the master layout, percent
# masters = 1                   # 1 to 9: how many of the first windows are large there
# side = \"left\"                 # where they are: left | right | top | bottom | centre, with the others at both sides
# columns = 2                   # 1 to 9: how many columns of the scrolling layout are in view

# [gaps]
# inner = 8                     # 0 to 64 DIPs between windows
# outer = 8                     # 0 to 64 DIPs to the edges of the screen or Mochi's Bar
# alone = true                  # false: a window that is the only one to be seen has neither gaps nor a border

# [mouse]
# drag = true                   # with Mod held, anywhere in a window: the left button moves it, the right one resizes it
# focus = false                 # true: the window that the pointer comes to gets the keyboard
# follow = false                # true: the pointer goes along when a shortcut goes to another window

# [motion]
# windows = false               # true: windows glide to another place. On trial

# [games]
# shortcuts = false             # true: the shortcuts work also while a game has the whole screen

# [updates]
# daily = false                 # true: looks at github.com once a day for a new version, and says so. Installs nothing by itself

# [workspaces]
# separate = false              # true: every screen has its own 1 to 9, and Mod+2 stays on the screen in use

# What is different about one workspace; a table for each. What is not given is as everywhere.
# [workspace.mail]
# screen = 1                    # where it belongs: 1 is the main one, then from left to right
# layout = \"master\"             # the layout it begins with
# masters = 1
# side = \"left\"
# columns = 2
# gaps = { inner = 0, outer = 0, alone = false }
# keep = true                   # there from the start, and also without a window

# The first rule that fits a window decides. Give any of exe (without .exe), title and class; * is any text.
# [[rule]]
# exe = \"calculatorapp\"
# do = \"float\"                  # tile | float | ignore
# These count when the window opens. size, place and pinned have it float.
# workspace = \"mail\"            # opens there
# size = [900, 600]             # DIPs
# place = \"centre\"              # centre, left, right, top, bottom, top-left, top-right, bottom-left, bottom-right
# focus = false                 # the keyboard stays where it is
# pinned = false                # true: on every workspace, above other windows
";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mistakes_name_their_line() {
        let line = |text: &str| Config::parse(text).unwrap_err().line;
        assert_eq!(line("[gaps]\ninner = 8\nouter = 65"), 3);
        assert_eq!(line("[layout]\ndefault = 'spiral'"), 2);
        assert_eq!(line("[layout]\nmaster = 5"), 2);
        assert_eq!(line("[layout]\nmaster = 50\nmasters = 0"), 3);
        assert_eq!(line("[layout]\nside = 'middle'"), 2);
        assert_eq!(line("[layout]\ncolumns = 0"), 2);
        assert_eq!(line("[workspace.1]\nside = 'top'\nmasters = 10"), 3);
        assert_eq!(line("[workspaces]\nseparate = true\n[workspace.2]\nscreen = 2"), 4);
        assert_eq!(line("[workspaces]\nseparate = true\n[workspace.'1:2']\nkeep = true"), 3);
        assert!(Config::parse("[workspaces]\nseparate = true\n[workspace.'2:2']\nkeep = true").is_ok());
        assert_eq!(line("[gaps]\n\n[[rule]]\ndo = 'float'"), 3);
        assert_eq!(line("[[rule]]\nexe = 'x'\ndo = 'hide'"), 3);
        for wrong in [
            "",
            "do = 'tile'\npinned = true",
            "do = 'ignore'\nworkspace = 'mail'",
            "pinned = true\nworkspace = 'mail'",
            "workspace = 'my mail'",
            "size = [10, 600]",
        ] {
            assert_eq!(line(&format!("\n[[rule]]\nexe = 'x'\n{wrong}")), 2, "{wrong}");
        }
        assert_eq!(line("[workspace.1]\nscreen = 0"), 2);
        assert_eq!(line("[workspace.1]\nlayout = 'master'\nscreen = -1"), 3);
        assert_eq!(line("[workspace.1]\nkeep = true\n[workspace.'my mail']\nkeep = true"), 3);
        assert_eq!(line("[workspace.1]\ngaps = { inner = 4, outer = 65 }"), 2);
        assert_eq!(line("[workspace.1]\ngap = 4"), 2);
        assert_eq!(line("[gaps]\nalone = 0"), 2);
        assert_eq!(line("[motion]\nwindows = 160"), 2);
        assert_eq!(line("[games]\nshortcuts = 'on'"), 2);
        assert_eq!(line("\nmod = 'Hyper'"), 2);
        assert_eq!(line("mod = ''"), 1);
        assert_eq!(line("[mouse]\ndrag = 'Alt'"), 2);
        assert_eq!(Config::parse("mod = 'Win+Alt'").unwrap().modifiers(), 0x9);
        assert_eq!(line("[keys]\n'window.float' = 'Mod+V'\n'window.dance' = 'Mod+D'"), 3);
        assert_eq!(line("[keys]\n'window.float' = 'V'"), 2);
        assert_eq!(line("[keys]\n'layout.next' = 'Mod+X'\n'window.float' = 'Alt+X'"), 3);
        assert_eq!(line("[keys]\n'window.focus left' = 'Mod+X'\n'window.focus  left' = 'Mod+Y'"), 3);
    }

    #[test]
    fn a_shortcut_of_the_users_changes_only_that_one() {
        let shortcuts = |text: &str| {
            let all = Config::parse(text).unwrap().shortcuts();
            move |command: &str| {
                let found = all.iter().find(|(_, other)| other.to_string() == command);
                found.map(|(hotkey, _)| hotkey.to_string())
            }
        };
        let all = shortcuts("");
        assert_eq!(all("window.focus left").as_deref(), Some("Alt+H"));
        assert_eq!(all("layout.use master"), None);
        let own = shortcuts("mod = 'Win+Alt'\n[keys]\n'window.focus left' = 'Mod+Left'\n'window.float' = ''");
        assert_eq!(own("window.focus left").as_deref(), Some("Win+Alt+Left"));
        assert_eq!((own("window.float"), own("window.close").as_deref()), (None, Some("Win+Alt+Q")));
        let taken = shortcuts("[keys]\n'layout.use master' = 'Alt+M'");
        assert_eq!((taken("layout.use master").as_deref(), taken("layout.next")), (Some("Alt+M"), None));
        let both = Config::parse("[keys]\n'window.focus left' = 'Mod+H, Mod+Left'").unwrap().shortcuts();
        assert_eq!(both.iter().filter(|(_, command)| command.to_string() == "window.focus left").count(), 2);
    }

    #[test]
    fn a_mode_has_plain_keys_and_escape_stays_free() {
        let of = |text: &str, mode: &str| {
            let keys = Config::parse(text).unwrap().mode(mode)?;
            let mut all: Vec<_> = keys.iter().map(|(key, command)| format!("{key} {command}")).collect();
            all.sort();
            Some(all)
        };
        let resize = of("", "resize").unwrap();
        assert_eq!((resize.len(), resize[1].as_str()), (8, "H window.grow left"));
        assert_eq!(of("", "move"), None);
        let own = "[mode.resize]\nkeys = { 'window.grow left' = 'A', 'window.float' = 'H, Shift+Down' }";
        let resize = of(own, "resize").unwrap();
        assert!(resize.contains(&"A window.grow left".into()) && resize.contains(&"H window.float".into()));
        assert!(
            resize.contains(&"Shift+Down window.float".into()) && !resize.contains(&"Left window.grow left".into())
        );
        let go =
            "[keys]\n'mode.start go' = 'Mod+G'\n[mode.go]\nkeys = { 'workspace.show mail' = 'M', 'mode.end' = 'Q' }";
        assert_eq!(of(go, "go").unwrap(), ["M workspace.show mail", "Q mode.end"]);
        let line = |text: &str| Config::parse(text).unwrap_err().line;
        assert_eq!(line("[mode.go]\nkeys = { 'window.float' = 'Escape' }"), 2);
        assert_eq!(line("[mode.go]\nkeys = { 'window.float' = 'Nope' }"), 2);
        assert_eq!(line("[mode.go]\nkeys = { 'window.float' = 'A', 'window.close' = 'B, A' }"), 2);
        assert_eq!(line("\n[mode.go]\nkeys = {}"), 2);
        assert_eq!(line("[keys]\n'window.float' = 'Mod+X'\n'mode.start go' = 'Mod+G'"), 3);
    }

    #[test]
    fn the_first_rule_that_fits_decides() {
        let rules = "[[rule]]\nexe = 'Code'\ntitle = '*settings*'\ndo = 'float'\n\
                     [[rule]]\nexe = 'code'\ndo = 'tile'\n[[rule]]\nclass = 'Tool*'\ndo = 'ignore'\n";
        let config = Config::parse(rules).unwrap();
        let treat = |exe, title, class| config.treat(Traits { exe, title, class, ..Traits::default() }).0;
        assert_eq!(treat(r"C:\Apps\Code.exe", "User Settings", "Tool1"), Treat::Float);
        assert_eq!(treat(r"C:\Apps\Code.EXE", "main.rs", "Tool1"), Treat::Tile);
        assert_eq!(treat(r"C:\Apps\encode.exe", "", "Tool1"), Treat::Ignore);
        assert_eq!(treat("", "", ""), Treat::Tile);
        let more = "[[rule]]\nexe = 'a'\nworkspace = 'mail'\nfocus = false\n[[rule]]\nexe = 'b'\nsize = [300, 200]\npinned = true";
        let more = Config::parse(more).unwrap();
        let of = |exe, topmost| {
            let window = Traits { exe, topmost, ..Traits::default() };
            (more.treat(window), more.opening(window))
        };
        let (treat, a) = of("a.exe", false);
        assert_eq!((treat, a.workspace.as_deref(), a.quiet), ((Treat::Tile, Reason::Ordinary), Some("mail"), true));
        assert_eq!(of("a.exe", true).0, (Treat::Float, Reason::OnTop), "it says nothing of that");
        let (treat, b) = of("b.exe", false);
        assert_eq!(
            (treat, b.size, b.pinned, b.quiet),
            ((Treat::Float, Reason::Rule(5)), Some((300.0, 200.0)), true, false)
        );
        assert_eq!(of("c.exe", false).1, Opening::default());
        let on_top = |exe| config.treat(Traits { exe, topmost: true, ..Traits::default() }).0;
        assert_eq!((on_top("zen.exe"), on_top("code.exe")), (Treat::Float, Treat::Tile));
        let fixed = |exe| config.treat(Traits { exe, fixed: true, ..Traits::default() }).0;
        assert_eq!((fixed("charmap.exe"), fixed("code.exe")), (Treat::Float, Treat::Tile));
        let why = |exe, topmost| config.treat(Traits { exe, topmost, ..Traits::default() }).1;
        assert_eq!(
            (why("code.exe", true), why("a.exe", true), why("a.exe", false)),
            (Reason::Rule(5), Reason::OnTop, Reason::Ordinary)
        );
    }

    #[test]
    fn only_a_rule_that_changes_something_for_a_window_is_news() {
        let (tile, float) = ((Treat::Tile, Reason::Ordinary), (Treat::Float, Reason::Fixed));
        let rule = |treat, line| (treat, Reason::Rule(line));
        assert!(is_news(tile, rule(Treat::Float, 3)) && is_news(rule(Treat::Float, 3), tile));
        assert!(is_news(tile, rule(Treat::Tile, 3)) && is_news(rule(Treat::Ignore, 1), float));
        assert!(!is_news(rule(Treat::Float, 3), rule(Treat::Float, 9)), "it only moved to another line");
        assert!(!is_news(rule(Treat::Tile, 3), tile) && !is_news(float, float));
    }

    #[test]
    fn stars_stand_for_any_text() {
        for (pattern, text) in [("*", ""), ("a*c", "abcbc"), ("*b*", "ABC"), ("a**c", "ac"), ("ż*", "ŻÓŁĆ")] {
            assert!(like(pattern, text), "{pattern} {text}");
        }
        for (pattern, text) in [("a*a", "a"), ("ab*bc", "abc"), ("a", "ab"), ("*x*", "abc"), ("", "a")] {
            assert!(!like(pattern, text), "{pattern} {text}");
        }
    }

    #[test]
    fn the_template_shows_the_defaults() {
        assert_eq!(Config::parse(TEMPLATE).unwrap(), Config::default());
        let on: String = TEMPLATE
            .lines()
            .filter_map(|line| line.strip_prefix("# ").filter(|line| line.starts_with('[') || line.contains(" = ")))
            .map(|line| format!("{line}\n"))
            .collect();
        let written = Config::parse(&on).unwrap();
        assert_eq!(written.keys.len(), Command::DEFAULTS.len());
        let sorted = |config: &Config| {
            let mut all: Vec<_> =
                config.shortcuts().iter().map(|(hotkey, command)| format!("{command} {hotkey}")).collect();
            all.sort();
            all
        };
        assert_eq!(sorted(&written), sorted(&Config::default()));
        let resize = |config: &Config| config.mode("resize").unwrap().len();
        assert_eq!((written.modes.len(), resize(&written)), (2, resize(&Config::default())));
        let (is, default) = (&written, Config::default());
        assert_eq!((is.layout.default, is.rules.len(), is.workspaces.len()), (default.layout.default, 1, 1));
        assert_eq!(is.layout.master.get_ref(), default.layout.master.get_ref());
        assert_eq!((is.layout.masters.get_ref(), is.layout.side), (&1, default.layout.side));
        assert_eq!(is.layout.columns.get_ref(), default.layout.columns.get_ref());
        assert_eq!((&is.mouse, &is.motion, &is.updates), (&default.mouse, &default.motion, &default.updates));
        assert_eq!(is.gaps.inner.get_ref(), default.gaps.inner.get_ref());
        assert_eq!(is.gaps.outer.get_ref(), default.gaps.outer.get_ref());
        assert_eq!(is.gaps.alone, default.gaps.alone);
    }
}
