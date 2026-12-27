//! What decided about a window, in words.

use mochi_core::geometry::Rect;

use crate::layout::Layout;

/// Why a window is tiled, floats or is left alone. The last thing that decided counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// Nothing speaks against tiling it.
    Ordinary,
    /// A rule in tiles.toml, in this line.
    Rule(usize),
    /// It stays above other windows.
    OnTop,
    /// Its size cannot be changed.
    Fixed,
    /// Its user has it shown on every virtual desktop.
    Everywhere,
    /// The user asked for it, or gave it a place.
    ByHand,
    /// It gets a tile once there is one.
    NoRoom,
    /// Its program moved it out of its tile again and again.
    Strayed,
    /// Windows does not let us move it.
    Refused,
}

/// What is known of a window.
#[derive(Clone, Debug, PartialEq)]
pub enum Facts {
    Tiled {
        layout: Layout,
        tile: Rect,
        /// Where it is; None while nobody looked.
        at: Option<Rect>,
        smallest: (i32, i32),
        reason: Reason,
    },
    Floats(Reason),
    Fullscreen,
    /// Hidden with its workspace, which has this name.
    Hidden(String),
    /// In a column of the scrolling layout that is out of view.
    Scrolled,
    /// In a group, behind another tab.
    BehindTab,
    Minimised,
    /// A rule says to leave it alone.
    Ignored(Reason),
    /// It covers a whole screen by itself, as a video or a game does.
    CoversScreen,
    /// `--only` names another program.
    NotAsked,
    /// Of the shell, or not ready yet.
    NotOne,
}

impl Facts {
    /// One sentence for each thing to know.
    pub fn say(&self) -> Vec<String> {
        let one = |text: &str| vec![text.to_string()];
        match self {
            Self::Tiled { layout, tile, at, smallest, reason } => {
                let place = format!("{}×{} at {}, {}", tile.width, tile.height, tile.x, tile.y);
                let mut out = vec![format!("tiled ({}), {place}{}", layout.name(), because(*reason, ","))];
                let at = at.unwrap_or(*tile);
                if smallest.0 > tile.width || smallest.1 > tile.height {
                    let (width, height) = smallest;
                    out.push(format!("it takes no less than {width}×{height}, so it is in the middle of its tile"));
                } else if (at.width - tile.width).abs() > 2 || (at.height - tile.height).abs() > 2 {
                    out.push(format!("its program keeps it at {}×{}", at.width, at.height));
                }
                out
            }
            Self::Floats(reason) => vec![format!("floats{}", because(*reason, ""))],
            Self::Fullscreen => one("has the whole screen, by window.fullscreen or its own button"),
            Self::Hidden(name) => vec![format!("on workspace {name}, which is not shown")],
            Self::Scrolled => one("tiled (scrolling), in a column that is out of view"),
            Self::BehindTab => one("tiled, in a group and behind another tab; group.next goes there"),
            Self::Minimised => one("minimised; it is taken care of when it comes back"),
            Self::Ignored(reason) => vec![format!("left alone{}", because(*reason, ","))],
            Self::CoversScreen => one("left alone while it covers a whole screen, as videos and games do"),
            Self::NotAsked => one("left alone, because --only names another program"),
            Self::NotOne => one("left alone: it belongs to the shell, or is not ready yet"),
        }
    }
}

/// ` because …`, after `comma` where the sentence needs one.
fn because(reason: Reason, comma: &str) -> String {
    let why = match reason {
        // Most windows, which needs no words.
        Reason::Ordinary => return String::new(),
        Reason::Rule(line) => format!("line {line} of tiles.toml says so"),
        Reason::OnTop => "it stays above other windows".into(),
        Reason::Fixed => "its size cannot be changed".into(),
        Reason::Everywhere => "it is shown on all desktops, and no workspace may hide it".into(),
        Reason::ByHand => "you had it float; window.float tiles it".into(),
        Reason::NoRoom => "there was no tile large enough for it; it gets one when there is room".into(),
        Reason::Strayed => "its program, or another one such as Snap, kept moving it out of its tile".into(),
        Reason::Refused => "Windows does not let us move it, which means that it runs as administrator".into(),
    };
    format!("{comma} because {why}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiled(at: Option<Rect>, smallest: (i32, i32), reason: Reason) -> Vec<String> {
        Facts::Tiled { layout: Layout::Dwindle, tile: Rect::new(8, 44, 850, 690), at, smallest, reason }.say()
    }

    #[test]
    fn a_tile_says_why_its_window_has_another_size() {
        assert_eq!(tiled(None, (0, 0), Reason::Ordinary), ["tiled (dwindle), 850×690 at 8, 44"]);
        let rule = tiled(Some(Rect::new(8, 44, 850, 690)), (300, 300), Reason::Rule(7));
        assert_eq!(rule, ["tiled (dwindle), 850×690 at 8, 44, because line 7 of tiles.toml says so"]);
        assert!(tiled(None, (900, 10), Reason::Ordinary)[1].contains("no less than 900×10"));
        let insists = tiled(Some(Rect::new(100, 200, 500, 300)), (0, 0), Reason::Ordinary);
        assert_eq!(insists[1], "its program keeps it at 500×300");
    }

    #[test]
    fn one_that_floats_always_says_why() {
        use Reason::{ByHand, Fixed, NoRoom, OnTop, Refused, Rule, Strayed};
        for reason in [Rule(3), OnTop, Fixed, ByHand, NoRoom, Strayed, Refused] {
            assert!(Facts::Floats(reason).say()[0].starts_with("floats because "), "{reason:?}");
        }
    }
}
