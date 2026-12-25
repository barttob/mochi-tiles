//! The layouts, and which window lies beside another.

use mochi_core::geometry::Rect;
use mochi_core::snap::Dir;
use serde::Deserialize;

use crate::Id;
use crate::tree::Tree;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    /// Each window halves the one it opens beside.
    #[default]
    Dwindle,
    /// The first window large at the left, the others stacked at the right.
    Master,
    /// Every window as large as the screen, the one in use in front.
    Monocle,
}

impl Layout {
    pub const ALL: [Self; 3] = [Self::Dwindle, Self::Master, Self::Monocle];

    pub fn name(self) -> &'static str {
        match self {
            Self::Dwindle => "dwindle",
            Self::Master => "master",
            Self::Monocle => "monocle",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|layout| layout.name() == name)
    }

    /// Where the tree's windows go in `area`, pixels. `master` is the first window's share in the master layout.
    pub fn places(self, tree: &Tree, area: Rect, gap: i32, master: f32) -> Vec<(Id, Rect)> {
        match self {
            Self::Dwindle => tree.places(area, gap),
            Self::Master => stack(&tree.windows(), area, gap, master),
            Self::Monocle => tree.windows().into_iter().map(|id| (id, area)).collect(),
        }
    }
}

fn stack(windows: &[Id], area: Rect, gap: i32, master: f32) -> Vec<(Id, Rect)> {
    let Some((&first, others)) = windows.split_first() else { return Vec::new() };
    if others.is_empty() {
        return vec![(first, area)];
    }
    let wide = (((area.width - gap) as f32 * master).round() as i32).clamp(1, (area.width - gap - 1).max(1));
    let left = Rect { width: wide, ..area };
    let right = Rect { x: area.x + wide + gap, width: (area.width - gap - wide).max(1), ..area };
    let count = others.len() as i32;
    let free = (right.height - gap * (count - 1)).max(count);
    let place = |(i, &id): (usize, &Id)| {
        // Each edge is rounded from the whole, so what is left over is spread and the last ends where the area does.
        let edge = |i: i32| (i64::from(free) * i64::from(i) / i64::from(count)) as i32;
        let (from, to) = (edge(i as i32), edge(i as i32 + 1));
        (id, Rect { y: right.y + from + gap * i as i32, height: to - from, ..right })
    };
    std::iter::once((first, left)).chain(others.iter().enumerate().map(place)).collect()
}

/// The window in direction `dir` from `from`: the nearest that shares some of its height (or width), and of those
/// equally near the first in `recent`, the windows by last use.
pub fn beside(places: &[(Id, Rect)], from: Id, dir: Dir, recent: &[Id]) -> Option<Id> {
    let own = places.iter().find(|(id, _)| *id == from)?.1;
    let shared = |a: (i32, i32), b: (i32, i32)| a.0 < b.1 && b.0 < a.1;
    let away = |r: &Rect| {
        let (away, level) = match dir {
            Dir::Left => (own.x - r.right(), shared((own.y, own.bottom()), (r.y, r.bottom()))),
            Dir::Right => (r.x - own.right(), shared((own.y, own.bottom()), (r.y, r.bottom()))),
            Dir::Up => (own.y - r.bottom(), shared((own.x, own.right()), (r.x, r.right()))),
            Dir::Down => (r.y - own.bottom(), shared((own.x, own.right()), (r.x, r.right()))),
        };
        (away >= 0 && level).then_some(away)
    };
    let used = |id: Id| recent.iter().position(|other| *other == id).unwrap_or(usize::MAX);
    let found = places.iter().filter(|(id, _)| *id != from).filter_map(|(id, r)| Some((away(r)?, used(*id), *id)));
    found.min_by_key(|(away, used, _)| (*away, *used)).map(|(_, _, id)| id)
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect::new(-1920, 40, 1920, 1000);

    fn tree(count: Id) -> Tree {
        let mut tree = Tree::default();
        (1..=count).for_each(|id| tree.insert(id, Some(id - 1)));
        tree
    }

    #[test]
    fn the_stack_shares_the_height_to_the_last_pixel() {
        let places = Layout::Master.places(&tree(4), AREA, 7, 0.6);
        assert_eq!(places[0].1, Rect::new(-1920, 40, 1148, 1000));
        let stack: Vec<Rect> = places[1..].iter().map(|(_, r)| *r).collect();
        assert!(stack.windows(2).all(|pair| pair[1].y - pair[0].bottom() == 7));
        assert_eq!((stack[0].y, stack[2].bottom(), stack[2].right()), (40, 1040, 0));
        assert_eq!(Layout::Master.places(&tree(1), AREA, 7, 0.6), [(1, AREA)]);
    }

    #[test]
    fn whatever_is_opened_windows_never_overlap_or_leave_the_screen() {
        for layout in [Layout::Dwindle, Layout::Master] {
            for (count, gap) in [(1, 0), (2, 8), (5, 8), (9, 20), (12, 3)] {
                let places = layout.places(&tree(count), AREA, gap, 0.55);
                assert_eq!(places.len(), count as usize);
                for (i, (_, a)) in places.iter().enumerate() {
                    let inside = a.x >= AREA.x && a.y >= AREA.y && a.right() <= AREA.right();
                    assert!(inside && a.bottom() <= AREA.bottom() && a.width > 0 && a.height > 0, "{layout:?} {a:?}");
                    assert!(places[i + 1..].iter().all(|(_, b)| !a.overlaps(b)), "{layout:?} with {count}");
                }
            }
        }
    }

    #[test]
    fn focus_goes_to_the_neighbour_last_used() {
        let places = Layout::Master.places(&tree(4), AREA, 8, 0.5);
        assert_eq!(beside(&places, 1, Dir::Right, &[3, 1, 2]), Some(3));
        assert_eq!(beside(&places, 1, Dir::Right, &[]), Some(2));
        assert_eq!(beside(&places, 3, Dir::Up, &[]), Some(2));
        assert_eq!(beside(&places, 4, Dir::Left, &[]), Some(1));
        assert_eq!(beside(&places, 1, Dir::Left, &[]), None);
        assert_eq!(beside(&places, 9, Dir::Left, &[]), None);
    }
}
