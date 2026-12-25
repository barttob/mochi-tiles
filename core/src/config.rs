//! tiles.toml: Mochi Tiles' settings. Colours, corners and motion are not among them: those are Mochi Shell's
//! `[glaze]`.
//!
//! Every table refuses names it does not know and checks its values, so a mistake is shown with its line and the last
//! settings that worked stay.

use std::collections::BTreeMap;

use mochi_core::config::{ConfigError, line_of};
use mochi_core::hotkey::Hotkey;
use serde::Deserialize;
use toml::Spanned;

use crate::command::{Command, LONGEST, is_workspace};
use crate::layout::Layout;
use crate::why::Reason;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Config {
    /// What `Mod` stands for in `keys`.
    #[serde(rename = "mod")]
    modifier: Spanned<String>,
    /// The shortcuts that differ from `Command::DEFAULTS`, by command.
    keys: BTreeMap<Spanned<String>, Spanned<String>>,
    pub layout: LayoutConfig,
    pub gaps: Gaps,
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
            keys: BTreeMap::new(),
            layout: LayoutConfig::default(),
            gaps: Gaps::default(),
            workspaces: Workspaces::new(),
            rules: Vec::new(),
            rule_lines: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct LayoutConfig {
    pub default: Layout,
    /// The first window's share in the master layout, percent.
    pub master: Spanned<f32>,
}

impl Default for LayoutConfig {
    fn default() -> Self {
        Self { default: Layout::default(), master: spanned(55.0) }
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
}

impl Default for Gaps {
    fn default() -> Self {
        Self { inner: spanned(8.0), outer: spanned(8.0) }
    }
}

pub type Workspaces = BTreeMap<Spanned<String>, WorkspaceConfig>;

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct WorkspaceConfig {
    /// The number of the screen it belongs to, from 1, which is the main one.
    pub screen: Option<Spanned<usize>>,
    /// The layout it begins with.
    pub layout: Option<Layout>,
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
    #[serde(rename = "do")]
    pub treat: Treat,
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
        range(&config.gaps.inner, "inner", 0.0, 64.0)?;
        range(&config.gaps.outer, "outer", 0.0, 64.0)?;
        config.check_keys(text)?;
        for (name, own) in &config.workspaces {
            let wrong = |at: usize, message: String| Err(ConfigError::at(text, at, message));
            if !is_workspace(name.get_ref()) {
                return wrong(name.span().start, format!("a workspace's name is one word of up to {LONGEST} letters"));
            }
            if let Some(screen) = own.screen.as_ref().filter(|screen| *screen.get_ref() == 0) {
                return wrong(screen.span().start, "screens are counted from 1, which is the main one".into());
            }
            own.gaps.inner.as_ref().map_or(Ok(()), |inner| range(inner, "inner", 0.0, 64.0))?;
            own.gaps.outer.as_ref().map_or(Ok(()), |outer| range(outer, "outer", 0.0, 64.0))?;
        }
        for rule in &config.rules {
            let Rule { exe, title, class, .. } = rule.get_ref();
            if exe.is_none() && title.is_none() && class.is_none() {
                return Err(ConfigError::at(text, rule.span().start, "a rule needs exe, title or class"));
            }
        }
        config.rule_lines = config.rules.iter().map(|rule| line_of(text, rule.span().start)).collect();
        Ok(config)
    }

    fn check_keys(&self, text: &str) -> Result<(), ConfigError> {
        let wrong = |at: usize, message: String| Err(ConfigError::at(text, at, message));
        if let Err(message) = self.hotkey("Mod+A") {
            return wrong(self.modifier.span().start, message);
        }
        let mut seen: Vec<(Command, Option<Hotkey>)> = Vec::new();
        // As they are in the file, so that of two the second is the wrong one.
        let mut keys: Vec<_> = self.keys.iter().collect();
        keys.sort_by_key(|(name, _)| name.span().start);
        for (name, shortcut) in keys {
            let command = match Command::parse(name.get_ref()) {
                Ok(command) => command,
                Err(message) => return wrong(name.span().start, message),
            };
            let hotkey = match self.hotkey(shortcut.get_ref()) {
                Ok(hotkey) => hotkey,
                Err(message) => return wrong(shortcut.span().start, message),
            };
            if seen.iter().any(|(other, _)| *other == command) {
                return wrong(name.span().start, format!("{command} is there twice"));
            }
            let taken = seen.iter().find(|(_, other)| hotkey.is_some() && *other == hotkey);
            if let (Some((other, _)), Some(hotkey)) = (taken, hotkey) {
                return wrong(shortcut.span().start, format!("{hotkey} is for {other} already"));
            }
            seen.push((command, hotkey));
        }
        Ok(())
    }

    /// Reads a shortcut, in which `Mod` is the modifier of the settings; None for an empty one.
    fn hotkey(&self, text: &str) -> Result<Option<Hotkey>, String> {
        if text.trim().is_empty() {
            return Ok(None);
        }
        let part = |part: &str| {
            let part = part.trim();
            if part.eq_ignore_ascii_case("mod") { self.modifier.get_ref().clone() } else { part.into() }
        };
        Hotkey::parse(&text.split('+').map(part).collect::<Vec<String>>().join("+")).map(Some)
    }

    /// The shortcuts in use. One of the user's takes its keys from the default that has them.
    pub fn shortcuts(&self) -> Vec<(Hotkey, Command)> {
        // What cannot be read was refused by `parse`.
        let read = |name: &str, shortcut: &str| Some((self.hotkey(shortcut).ok()?, Command::parse(name).ok()?));
        let own: Vec<(Option<Hotkey>, Command)> =
            self.keys.iter().filter_map(|(name, shortcut)| read(name.get_ref(), shortcut.get_ref())).collect();
        let free = |(hotkey, command): &(Option<Hotkey>, Command)| {
            !own.iter().any(|(taken, other)| other == command || taken.is_some() && taken == hotkey)
        };
        let defaults = Command::DEFAULTS.iter().filter_map(|(name, shortcut)| read(name, shortcut)).filter(free);
        let all: Vec<_> = defaults.chain(own.iter().cloned()).collect();
        all.into_iter().filter_map(|(hotkey, command)| Some((hotkey?, command))).collect()
    }

    /// What to do with a window: as its first rule says; without one, windows kept on top and those of a fixed size float
    /// and others tile.
    pub fn treat(&self, window: Traits) -> (Treat, Reason) {
        let rule = self.rules.iter().zip(&self.rule_lines).find(|(rule, _)| rule.get_ref().fits(window));
        match rule {
            Some((rule, line)) => (rule.get_ref().treat, Reason::Rule(*line)),
            None if window.topmost => (Treat::Float, Reason::OnTop),
            None if window.fixed => (Treat::Float, Reason::Fixed),
            None => (Treat::Tile, Reason::Ordinary),
        }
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

# [keys]                        # a line changes one shortcut, the others stay; \"\" switches one off
# \"window.focus left\" = \"Mod+H\"          # goes to the window that way, or on to the next screen
# \"window.focus down\" = \"Mod+J\"
# \"window.focus up\" = \"Mod+K\"
# \"window.focus right\" = \"Mod+L\"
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
# \"window.fullscreen\" = \"Mod+F\"
# \"window.close\" = \"Mod+Q\"
# \"layout.turn\" = \"Mod+T\"                # beside each other, or one above the other
# \"layout.next\" = \"Mod+M\"
# \"layout.use dwindle\" = \"\"              # the layouts by name: dwindle, master, monocle
# \"layout.use master\" = \"\"
# \"layout.use monocle\" = \"\"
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
# \"workspace.next\" = \"Mod+Period\"       # of the screen in use
# \"workspace.previous\" = \"Mod+Comma\"
# \"workspace.last\" = \"Mod+Backtick\"     # the one in use before
# \"workspace.move left\" = \"\"             # the whole workspace goes to the screen that way
# \"workspace.move down\" = \"\"
# \"workspace.move up\" = \"\"
# \"workspace.move right\" = \"\"
# \"tiles.pause\" = \"Mod+Shift+P\"          # moves nothing and frees the other shortcuts, until pressed again
# \"tiles.quit\" = \"Mod+Shift+E\"           # puts every window back and ends, also while paused

# [layout]
# default = \"dwindle\"           # dwindle | master | monocle
# master = 55                   # 10 to 90: the first window's share in the master layout, percent

# [gaps]
# inner = 8                     # 0 to 64 DIPs between windows
# outer = 8                     # 0 to 64 DIPs to the edges of the screen or Mochi's Bar

# What is different about one workspace; a table for each. What is not given is as everywhere.
# [workspace.mail]
# screen = 1                    # where it belongs: 1 is the main one, then from left to right
# layout = \"master\"             # the layout it begins with
# gaps = { inner = 0, outer = 0 }
# keep = true                   # there from the start, and also without a window

# The first rule that fits a window decides. Give any of exe (without .exe), title and class; * is any text.
# [[rule]]
# exe = \"calculatorapp\"
# do = \"float\"                  # tile | float | ignore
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
        assert_eq!(line("[gaps]\n\n[[rule]]\ndo = 'float'"), 3);
        assert_eq!(line("[[rule]]\nexe = 'x'\ndo = 'hide'"), 3);
        assert_eq!(line("[workspace.1]\nscreen = 0"), 2);
        assert_eq!(line("[workspace.1]\nlayout = 'master'\nscreen = -1"), 3);
        assert_eq!(line("[workspace.1]\nkeep = true\n[workspace.'my mail']\nkeep = true"), 3);
        assert_eq!(line("[workspace.1]\ngaps = { inner = 4, outer = 65 }"), 2);
        assert_eq!(line("[workspace.1]\ngap = 4"), 2);
        assert_eq!(line("\nmod = 'Hyper'"), 2);
        assert_eq!(line("mod = ''"), 1);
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
        let (is, default) = (&written, Config::default());
        assert_eq!((is.layout.default, is.rules.len(), is.workspaces.len()), (default.layout.default, 1, 1));
        assert_eq!(is.layout.master.get_ref(), default.layout.master.get_ref());
        assert_eq!(is.gaps.inner.get_ref(), default.gaps.inner.get_ref());
        assert_eq!(is.gaps.outer.get_ref(), default.gaps.outer.get_ref());
    }
}
