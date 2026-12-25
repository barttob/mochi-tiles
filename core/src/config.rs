//! tiles.toml: Mochi Tiles' settings. Colours, corners and motion are not among them: those are Mochi Shell's
//! `[glaze]`.
//!
//! Every table refuses names it does not know and checks its values, so a mistake is shown with its line and the last
//! settings that worked stay.

use mochi_core::config::ConfigError;
use serde::Deserialize;
use toml::Spanned;

use crate::layout::Layout;

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Config {
    pub layout: LayoutConfig,
    pub gaps: Gaps,
    /// The first that fits a window decides.
    #[serde(rename = "rule")]
    pub rules: Vec<Spanned<Rule>>,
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
        let config: Self = toml::from_str(text).map_err(|error| {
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
        for rule in &config.rules {
            let Rule { exe, title, class, .. } = rule.get_ref();
            if exe.is_none() && title.is_none() && class.is_none() {
                return Err(ConfigError::at(text, rule.span().start, "a rule needs exe, title or class"));
            }
        }
        Ok(config)
    }

    /// What to do with a window: as its first rule says; without one, windows kept on top and those of a fixed size float
    /// and others tile.
    pub fn treat(&self, window: Traits) -> Treat {
        let rule = self.rules.iter().map(Spanned::get_ref).find(|rule| rule.fits(window));
        let floats = window.topmost || window.fixed;
        rule.map_or(if floats { Treat::Float } else { Treat::Tile }, |rule| rule.treat)
    }
}

/// What a new tiles.toml holds: every option at its default, switched off.
pub const TEMPLATE: &str = "\
# tiles.toml: Mochi Tiles settings.
# Colours, corners and motion are Mochi Shell's: [glaze] in mochi.toml, or Mochi Tune.

# [layout]
# default = \"dwindle\"           # dwindle | master | monocle
# master = 55                   # 10 to 90: the first window's share in the master layout, percent

# [gaps]
# inner = 8                     # 0 to 64 DIPs between windows
# outer = 8                     # 0 to 64 DIPs to the edges of the screen or Mochi's Bar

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
    }

    #[test]
    fn the_first_rule_that_fits_decides() {
        let rules = "[[rule]]\nexe = 'Code'\ntitle = '*settings*'\ndo = 'float'\n\
                     [[rule]]\nexe = 'code'\ndo = 'tile'\n[[rule]]\nclass = 'Tool*'\ndo = 'ignore'\n";
        let config = Config::parse(rules).unwrap();
        let treat = |exe, title, class| config.treat(Traits { exe, title, class, ..Traits::default() });
        assert_eq!(treat(r"C:\Apps\Code.exe", "User Settings", "Tool1"), Treat::Float);
        assert_eq!(treat(r"C:\Apps\Code.EXE", "main.rs", "Tool1"), Treat::Tile);
        assert_eq!(treat(r"C:\Apps\encode.exe", "", "Tool1"), Treat::Ignore);
        assert_eq!(treat("", "", ""), Treat::Tile);
        let on_top = |exe| config.treat(Traits { exe, topmost: true, ..Traits::default() });
        assert_eq!((on_top("zen.exe"), on_top("code.exe")), (Treat::Float, Treat::Tile));
        let fixed = |exe| config.treat(Traits { exe, fixed: true, ..Traits::default() });
        assert_eq!((fixed("charmap.exe"), fixed("code.exe")), (Treat::Float, Treat::Tile));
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
        let (is, default) = (&written, Config::default());
        assert_eq!((is.layout.default, is.rules.len()), (default.layout.default, 1));
        assert_eq!(is.layout.master.get_ref(), default.layout.master.get_ref());
        assert_eq!(is.gaps.inner.get_ref(), default.gaps.inner.get_ref());
        assert_eq!(is.gaps.outer.get_ref(), default.gaps.outer.get_ref());
    }
}
