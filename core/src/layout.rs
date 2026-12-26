//! The layouts, and which window lies beside another.

use std::collections::HashMap;

use mochi_core::geometry::Rect;
use mochi_core::snap::Dir;
use serde::Deserialize;

use crate::Id;
use crate::tree::{Tree, share};

/// The smallest width and height windows take, pixels. Those that are not in it take any.
pub type Smallest = HashMap<Id, (i32, i32)>;

/// What a layout has to share, pixels.
#[derive(Clone, Copy, Debug)]
pub struct Room<'a> {
    pub area: Rect,
    /// What a window gets that is the only one to be seen, when that is more.
    pub alone: Option<Rect>,
    /// Between windows.
    pub gap: i32,
    /// No tile gets smaller than this while there is room, whatever its window would take.
    pub floor: (i32, i32),
    pub smallest: &'a Smallest,
}

impl Room<'_> {
    /// The least a window needs; never more than there is.
    pub fn least(&self, id: Id) -> (i32, i32) {
        let (width, height) = self.smallest.get(&id).copied().unwrap_or_default();
        (width.max(self.floor.0).min(self.area.width), height.max(self.floor.1).min(self.area.height))
    }
}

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

    /// Whether no more than one of the tree's windows can be seen at a time.
    pub fn shows_one(self, tree: &Tree) -> bool {
        self == Self::Monocle || tree.windows().len() == 1
    }

    /// Where the tree's windows go. `master` is the first window's share in the master layout.
    pub fn places(self, tree: &Tree, room: &Room, master: f32) -> Vec<(Id, Rect)> {
        if let Some(alone) = room.alone.filter(|_| self.shows_one(tree)) {
            return tree.windows().into_iter().map(|id| (id, alone)).collect();
        }
        match self {
            Self::Dwindle => tree.places(room),
            Self::Master => stack(&tree.windows(), room, master),
            Self::Monocle => tree.windows().into_iter().map(|id| (id, room.area)).collect(),
        }
    }
}

fn stack(windows: &[Id], room: &Room, master: f32) -> Vec<(Id, Rect)> {
    let Room { area, gap, .. } = *room;
    let Some((&first, others)) = windows.split_first() else { return Vec::new() };
    if others.is_empty() {
        return vec![(first, area)];
    }
    let needs: Vec<(i32, i32)> = others.iter().map(|id| room.least(*id)).collect();
    let widest = needs.iter().map(|(width, _)| *width).max().unwrap_or(0);
    let wide = share(area.width - gap, master, (room.least(first).0, widest));
    let left = Rect { width: wide, ..area };
    let right = Rect { x: area.x + wide + gap, width: (area.width - gap - wide).max(1), ..area };
    let count = others.len() as i32;
    let heights = heights((right.height - gap * (count - 1)).max(count), needs.iter().map(|(_, height)| *height));
    let mut y = right.y;
    let place = |(&id, height): (&Id, i32)| {
        let place = Rect { y, height, ..right };
        y += height + gap;
        (id, place)
    };
    std::iter::once((first, left)).chain(others.iter().zip(heights).map(place)).collect()
}

/// Shares `free` pixels evenly, but for those that need more than that. All get the same when there is not enough.
fn heights(free: i32, needs: impl Iterator<Item = i32>) -> Vec<i32> {
    let needs: Vec<i32> = needs.collect();
    let enough = needs.iter().sum::<i32>() <= free;
    let (mut left, mut even) = (free, needs.len() as i32);
    let mut own = vec![None; needs.len()];
    // One that needs more leaves less for the others, of which another may need more then.
    while enough && let Some(at) = (0..needs.len()).find(|at| own[*at].is_none() && needs[*at] * even > left) {
        own[at] = Some(needs[at]);
        left -= needs[at];
        even -= 1;
    }
    let mut nth = 0;
    let shared = own.into_iter().map(|own| {
        own.unwrap_or_else(|| {
            // Each edge is rounded from the whole, so what is left over is spread and the last ends where the area does.
            let edge = |nth: i32| (i64::from(left) * i64::from(nth) / i64::from(even)) as i32;
            nth += 1;
            edge(nth) - edge(nth - 1)
        })
    });
    shared.collect()
}

/// Where a window of `size` goes that does not take the size of its tile: in the middle of it, but on the screen, with
/// its title in reach when it is larger than that.
pub fn centred(size: (i32, i32), tile: Rect, screen: Rect) -> Rect {
    let middle = |at: i32, tile: i32, size: i32, start: i32, space: i32| {
        (at + (tile - size) / 2).min(start + space - size).max(start)
    };
    let (width, height) = size;
    Rect {
        x: middle(tile.x, tile.width, width, screen.x, screen.width),
        y: middle(tile.y, tile.height, height, screen.y, screen.height),
        width,
        height,
    }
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

    fn room(gap: i32, smallest: &Smallest) -> Room<'_> {
        Room { area: AREA, alone: None, gap, floor: (0, 0), smallest }
    }

    fn tree(count: Id) -> Tree {
        let mut tree = Tree::default();
        (1..=count).for_each(|id| tree.insert(id, Some(id - 1)));
        tree
    }

    #[test]
    fn the_stack_shares_the_height_to_the_last_pixel() {
        let places = Layout::Master.places(&tree(4), &room(7, &Smallest::new()), 0.6);
        assert_eq!(places[0].1, Rect::new(-1920, 40, 1148, 1000));
        let stack: Vec<Rect> = places[1..].iter().map(|(_, r)| *r).collect();
        assert!(stack.windows(2).all(|pair| pair[1].y - pair[0].bottom() == 7));
        assert_eq!((stack[0].y, stack[2].bottom(), stack[2].right()), (40, 1040, 0));
        assert_eq!(Layout::Master.places(&tree(1), &room(7, &Smallest::new()), 0.6), [(1, AREA)]);
    }

    #[test]
    fn whatever_is_opened_windows_never_overlap_or_leave_the_screen() {
        for layout in [Layout::Dwindle, Layout::Master] {
            for (count, gap) in [(1, 0), (2, 8), (5, 8), (9, 20), (12, 3)] {
                let places = layout.places(&tree(count), &room(gap, &Smallest::new()), 0.55);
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
        let places = Layout::Master.places(&tree(4), &room(8, &Smallest::new()), 0.5);
        assert_eq!(beside(&places, 1, Dir::Right, &[3, 1, 2]), Some(3));
        assert_eq!(beside(&places, 1, Dir::Right, &[]), Some(2));
        assert_eq!(beside(&places, 3, Dir::Up, &[]), Some(2));
        assert_eq!(beside(&places, 4, Dir::Left, &[]), Some(1));
        assert_eq!(beside(&places, 1, Dir::Left, &[]), None);
        assert_eq!(beside(&places, 9, Dir::Left, &[]), None);
    }

    #[test]
    fn the_stack_gives_each_window_what_it_needs() {
        let smallest = Smallest::from([(1, (300, 300)), (2, (900, 100)), (3, (200, 500)), (4, (0, 260))]);
        let places = Layout::Master.places(&tree(4), &room(10, &smallest), 0.6);
        let sizes: Vec<(i32, i32)> = places.iter().map(|(_, r)| (r.width, r.height)).collect();
        assert_eq!(sizes, [(1010, 1000), (900, 220), (900, 500), (900, 260)]);
        assert_eq!(places[3].1.bottom(), AREA.bottom());
        let too_much = Smallest::from([(2, (0, 400)), (3, (0, 400)), (4, (0, 400))]);
        let places = Layout::Master.places(&tree(4), &room(10, &too_much), 0.6);
        assert!(places[1..].iter().all(|(_, r)| (326..=327).contains(&r.height)), "{places:?}");
    }

    #[test]
    fn a_window_that_does_not_fit_is_in_the_middle_but_on_the_screen() {
        let screen = Rect::new(0, 36, 1000, 700);
        let tile = Rect::new(400, 300, 200, 200);
        assert_eq!(centred((300, 100), tile, screen), Rect::new(350, 350, 300, 100));
        assert_eq!(centred((500, 400), Rect::new(800, 536, 200, 200), screen), Rect::new(500, 336, 500, 400));
        assert_eq!(centred((1200, 900), tile, screen), Rect::new(0, 36, 1200, 900));
    }
}
