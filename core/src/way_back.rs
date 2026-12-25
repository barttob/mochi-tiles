//! What windows were like before Mochi Tiles changed them, as it is kept on the disk so that it can always be undone.

use std::fmt::Write;

use mochi_core::geometry::Rect;
use mochi_core::taskbar::Owner;

use crate::Id;

const HEADER: &str = "mochi-tiles-windows 1";

/// A window before its first change. A handle is used again once its window is gone, so the process belongs to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Was {
    pub id: Id,
    pub pid: u32,
    pub started: u64,
    /// Where it was on the screen, its invisible borders included.
    pub rect: Rect,
    /// Its place when neither maximised nor minimised, counted as Windows counts it: from the main screen's work area.
    pub normal: Rect,
    pub visible: bool,
    pub maximised: bool,
    pub topmost: bool,
    /// Only its border was given a colour: the rest is the user's to change, and is left as it is.
    pub border_only: bool,
}

/// Every window one run of Mochi Tiles has changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    pub owner: Owner,
    pub windows: Vec<Was>,
}

impl Saved {
    pub fn to_text(&self) -> String {
        let mut text = format!("{HEADER}\nowner {} {}\n", self.owner.pid, self.owner.started);
        for was in &self.windows {
            let (r, n) = (was.rect, was.normal);
            let _ = write!(text, "window {} {} {}", was.id, was.pid, was.started);
            for number in [r.x, r.y, r.width, r.height, n.x, n.y, n.width, n.height] {
                let _ = write!(text, " {number}");
            }
            let words = [
                (was.visible, "visible"),
                (was.maximised, "maximised"),
                (was.topmost, "topmost"),
                (was.border_only, "border-only"),
            ];
            for (is, word) in words {
                if is {
                    let _ = write!(text, " {word}");
                }
            }
            text.push('\n');
        }
        text
    }

    /// Reads all that can be read, and the numbers of the lines that cannot: one bad line must not cost the others
    /// their windows. Without a readable owner it is nobody's (process 0).
    pub fn parse(text: &str) -> (Self, Vec<usize>) {
        let mut saved = Self { owner: Owner { pid: 0, started: 0 }, windows: Vec::new() };
        let mut wrong = Vec::new();
        let mut lines = text.lines();
        if lines.next().map(str::trim) != Some(HEADER) {
            wrong.push(1);
        }
        for (at, line) in lines.enumerate() {
            let read = match line.trim().split_once(' ') {
                Some(("owner", rest)) => owner(rest).map(|owner| saved.owner = owner),
                Some(("window", rest)) => window(rest).map(|was| saved.windows.push(was)),
                _ => None,
            };
            if read.is_none() {
                wrong.push(at + 2);
            }
        }
        if saved.owner.pid == 0 && wrong.is_empty() {
            wrong.push(2);
        }
        (saved, wrong)
    }
}

fn owner(text: &str) -> Option<Owner> {
    let (pid, started) = text.split_once(' ')?;
    Some(Owner { pid: pid.parse().ok()?, started: started.parse().ok()? })
}

fn window(text: &str) -> Option<Was> {
    let mut words = text.split(' ');
    let (id, pid, started) = (words.next()?.parse().ok()?, words.next()?.parse().ok()?, words.next()?.parse().ok()?);
    let mut rect = || {
        let mut number = || words.next()?.parse().ok();
        Some(Rect::new(number()?, number()?, number()?, number()?))
    };
    let (rect, normal) = (rect()?, rect()?);
    let mut was =
        Was { id, pid, started, rect, normal, visible: false, maximised: false, topmost: false, border_only: false };
    for word in words {
        match word {
            "visible" => was.visible = true,
            "maximised" => was.maximised = true,
            "topmost" => was.topmost = true,
            "border-only" => was.border_only = true,
            _ => return None,
        }
    }
    Some(was)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved() -> Saved {
        let plain = Was {
            id: 0x1234,
            pid: 42,
            started: 133_000_000_000_000_000,
            rect: Rect::new(-1440, -634, 800, 600),
            normal: Rect::new(-1440, -670, 800, 600),
            visible: true,
            maximised: false,
            topmost: false,
            border_only: false,
        };
        let other = Was { id: -7, visible: false, maximised: true, topmost: true, border_only: true, ..plain.clone() };
        Saved { owner: Owner { pid: 4242, started: 7 }, windows: vec![plain, other] }
    }

    #[test]
    fn round_trips() {
        assert_eq!(Saved::parse(&saved().to_text()), (saved(), vec![]));
        assert_eq!(Saved::parse(&saved().to_text().replace('\n', "\r\n")), (saved(), vec![]));
    }

    #[test]
    fn a_damaged_line_costs_only_itself() {
        let text = saved().to_text().replacen("window 4660 42", "window 4660 x", 1);
        assert_eq!(Saved::parse(&text), (Saved { windows: saved().windows[1..].to_vec(), ..saved() }, vec![3]));

        let text = saved().to_text();
        let cut = &text[..text.len() - " 600 maximised topmost border-only\n".len()];
        assert_eq!(Saved::parse(cut), (Saved { windows: saved().windows[..1].to_vec(), ..saved() }, vec![4]));
        let newer = text.replacen(HEADER, "mochi-tiles-windows 2", 1);
        assert_eq!(Saved::parse(&newer), (saved(), vec![1]));
    }

    #[test]
    fn a_file_without_an_owner_is_nobodys() {
        let text = saved().to_text().replacen("owner 4242 7\n", "", 1);
        let (read, wrong) = Saved::parse(&text);
        assert_eq!((read.owner.pid, read.windows.len(), wrong), (0, 2, vec![2]));
        assert_eq!(Saved::parse("").1, [1]);
    }
}
