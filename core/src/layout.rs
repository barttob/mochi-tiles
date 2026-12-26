//! The layouts, and which window lies beside another.

use std::collections::HashMap;

use mochi_core::geometry::Rect;
use mochi_core::snap::Dir;
use serde::Deserialize;

use crate::Id;
use crate::tree::{Axis, RATIO, Tree, share};

/// The smallest width and height windows take, pixels. Those that are not in it take any.
pub type Smallest = HashMap<Id, (i32, i32)>;

/// What a layout has to share, pixels.
#[derive(Clone, Copy, Debug)]
pub struct Room<'a> {
    pub area: Rect,
    /// What a window gets that is the only one to be seen, when that is more.
    pub alone: Option<Rect>,
    /// The height of the tabs above a group, with the space under them.
    pub tabs: i32,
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
    /// The first window large, the others stacked beside it, as `Master` says.
    Master,
    /// Every window as large as the screen, the one in use in front.
    Monocle,
    /// Columns beside each other, more than the screen shows, as `Strip` says.
    Scrolling,
}

impl Layout {
    pub const ALL: [Self; 4] = [Self::Dwindle, Self::Master, Self::Monocle, Self::Scrolling];

    pub fn name(self) -> &'static str {
        match self {
            Self::Dwindle => "dwindle",
            Self::Master => "master",
            Self::Monocle => "monocle",
            Self::Scrolling => "scrolling",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|layout| layout.name() == name)
    }

    /// The sides of a tile where a window can be put, the usual one first.
    pub fn sides(self) -> &'static [Dir] {
        match self {
            Self::Dwindle => &[Dir::Right, Dir::Down, Dir::Left, Dir::Up],
            Self::Scrolling => &[Dir::Right, Dir::Left],
            Self::Master | Self::Monocle => &[],
        }
    }

    /// Whether no more than one of the windows that have these places can be seen at a time.
    pub fn shows_one(self, places: &[(Id, Rect)]) -> bool {
        self == Self::Monocle || places.len() == 1
    }

    /// Where the tree's windows go. Those that are not there are out of view.
    pub fn places(self, tree: &Tree, room: &Room, master: &Master, strip: &Strip) -> Vec<(Id, Rect)> {
        let mut places = match self {
            Self::Dwindle => tree.places(room),
            Self::Master => stack(&tree.windows(), room, master),
            Self::Monocle => tree.windows().into_iter().map(|id| (id, room.area)).collect(),
            Self::Scrolling => strip.places(&tree.windows(), room),
        };
        if let Some(alone) = room.alone.filter(|_| self.shows_one(&places)) {
            places.iter_mut().for_each(|(_, place)| *place = alone);
        }
        places
    }
}

/// The most large windows the master layout can be asked for, and columns the scrolling one.
pub const MASTERS: usize = 9;

/// How the scrolling layout goes over its columns, one for each window. It shows whole ones only: Windows cannot cut a window off at the
/// edge of its screen, and what sticks out would be seen on the next one.
#[derive(Clone, Debug, PartialEq)]
pub struct Strip {
    /// How many are in view, if there are so many and they have room, from 1 to `MASTERS`.
    pub columns: usize,
    /// The first that is.
    pub(crate) start: usize,
    /// The window that is always in view.
    pub(crate) at: Option<Id>,
    /// How wide columns are beside others, which have 1.0.
    pub(crate) widths: Vec<(Id, f32)>,
}

impl Default for Strip {
    fn default() -> Self {
        Self::new(2)
    }
}

impl Strip {
    pub fn new(columns: usize) -> Self {
        Self { columns, start: 0, at: None, widths: Vec::new() }
    }

    fn width(&self, id: Id) -> f32 {
        self.widths.iter().find(|(other, _)| *other == id).map_or(1.0, |(_, width)| *width)
    }

    pub(crate) fn set_width(&mut self, id: Id, width: f32) {
        self.widths.retain(|(other, _)| *other != id);
        self.widths.push((id, width));
    }

    /// Has `new` be as wide as `old` was, whose place it takes.
    pub(crate) fn replace(&mut self, old: Id, new: Id) {
        if let Some((id, _)) = self.widths.iter_mut().find(|(id, _)| *id == old) {
            *id = new;
        }
    }

    /// Goes no further than it has to for `at` to be in view.
    pub(crate) fn follow(&mut self, windows: &[Id], at: Option<Id>) {
        self.at = at;
        self.start = self.first(windows);
    }

    fn first(&self, windows: &[Id]) -> usize {
        let seen = self.columns.min(windows.len());
        let start = self.start.min(windows.len() - seen);
        let at = self.at.and_then(|at| windows.iter().position(|id| *id == at));
        at.map_or(start, |at| start.clamp((at + 1).saturating_sub(seen), at))
    }

    /// Those in view: fewer when they need more room than there is.
    fn seen<'a>(&self, windows: &'a [Id], room: &Room) -> &'a [Id] {
        let start = self.first(windows);
        let mut seen = &windows[start..start + self.columns.min(windows.len())];
        let fits = |seen: &[Id]| {
            let gaps = room.gap * (seen.len() as i32 - 1);
            seen.iter().map(|id| room.least(*id).0).sum::<i32>() + gaps <= room.area.width
        };
        while seen.len() > 1 && !fits(seen) {
            let at = self.at.and_then(|at| seen.iter().position(|id| *id == at)).unwrap_or(0);
            // The one further away goes.
            seen = if at > seen.len() - 1 - at { &seen[1..] } else { &seen[..seen.len() - 1] };
        }
        seen
    }

    fn places(&self, windows: &[Id], room: &Room) -> Vec<(Id, Rect)> {
        let seen = self.seen(windows, room);
        let count = seen.len() as i32;
        let free = (room.area.width - room.gap * (count - 1)).max(count);
        let mut x = room.area.x;
        let widths = shares(free, seen.iter().map(|id| (self.width(*id), room.least(*id).0)));
        let place = |(id, width): (&Id, i32)| {
            let place = Rect { x, width, ..room.area };
            x += width + room.gap;
            (*id, place)
        };
        seen.iter().zip(widths).map(place).collect()
    }

    /// Notes the columns in view as wide as they are, and returns the pixels they share.
    fn settle(&mut self, places: &[(Id, Rect)]) -> f32 {
        let free = places.iter().map(|(_, place)| place.width).sum::<i32>() as f32;
        for (id, place) in places {
            self.set_width(*id, place.width as f32 / free * places.len() as f32);
        }
        free
    }

    /// Gives a column a share of what is in view that is larger by `by`; the others keep their widths to each other. False when it is
    /// alone there.
    pub(crate) fn grow(&mut self, id: Id, by: f32, windows: &[Id], room: &Room) -> bool {
        let places = self.places(windows, room);
        if places.len() < 2 || !places.iter().any(|(other, _)| *other == id) {
            return false;
        }
        self.settle(&places);
        let count = places.len() as f32;
        let share = (self.width(id) / count + by).clamp(*RATIO.start(), *RATIO.end());
        self.set_width(id, (count - self.width(id)) * share / (1.0 - share));
        true
    }

    /// Has the edge of a column on that side be at `at`, pixels, as far as it and the one beyond can get smaller. False when none in
    /// view is beyond it.
    pub(crate) fn set_edge(&mut self, id: Id, side: Dir, at: i32, windows: &[Id], room: &Room) -> bool {
        let places = self.places(windows, room);
        let Some(own) = places.iter().position(|(other, _)| *other == id) else { return false };
        let (first, end) = match side {
            Dir::Left if own > 0 => (own - 1, at - room.gap),
            Dir::Right if own + 1 < places.len() => (own, at),
            _ => return false,
        };
        let free = self.settle(&places);
        let [(left, a), (right, b)] = [places[first], places[first + 1]];
        let both = a.width + b.width;
        let wide = share(both, (end - a.x) as f32 / both as f32, (room.least(left).0, room.least(right).0));
        let width = |pixels: i32| pixels as f32 / free * places.len() as f32;
        self.set_width(left, width(wide));
        self.set_width(right, width(both - wide));
        true
    }
}

/// How the master layout divides the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Master {
    /// What the large windows have of the width, or of the height when they are at the top or the bottom.
    pub share: f32,
    /// How many of the first windows are the large ones, from 1 to `MASTERS`.
    pub count: usize,
    pub side: Side,
}

impl Default for Master {
    fn default() -> Self {
        Self { share: 0.55, count: 1, side: Side::Left }
    }
}

/// Where the large windows are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    #[default]
    Left,
    Right,
    Top,
    Bottom,
    /// The others are at both sides of them, first at the right.
    Centre,
}

impl Side {
    const ALL: [Self; 5] = [Self::Left, Self::Right, Self::Top, Self::Bottom, Self::Centre];

    pub fn name(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Top => "top",
            Self::Bottom => "bottom",
            Self::Centre => "centre",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|side| side.name() == name)
    }

    /// The way in which the large windows share with the others.
    pub fn axis(self) -> Axis {
        if matches!(self, Self::Top | Self::Bottom) { Axis::Down } else { Axis::Across }
    }
}

impl Master {
    /// In how many parts `windows` divide the screen along the axis: the large ones, and the others at one side or both.
    fn parts(&self, windows: usize) -> usize {
        match windows.saturating_sub(self.count) {
            0 => 1,
            others if self.side == Side::Centre && others > 1 => 3,
            _ => 2,
        }
    }

    /// What the parts share along the axis, pixels, and None when there is only one.
    pub fn free(&self, windows: usize, room: &Room) -> Option<f32> {
        let gaps = self.parts(windows) as i32 - 1;
        let whole = if self.side.axis() == Axis::Across { room.area.width } else { room.area.height };
        (gaps > 0).then(|| (whole - gaps * room.gap).max(1) as f32)
    }

    /// The share that puts an edge of the `nth` of `windows` at `at`, pixels. None when the large windows have no part in that
    /// edge.
    pub fn share_at(&self, nth: usize, windows: usize, edge: Dir, at: i32, room: &Room) -> Option<f32> {
        let free = self.free(windows, room)?;
        let (axis, is_end) = match edge {
            Dir::Left => (Axis::Across, false),
            Dir::Right => (Axis::Across, true),
            Dir::Up => (Axis::Down, false),
            Dir::Down => (Axis::Down, true),
        };
        if nth >= windows || axis != self.side.axis() {
            return None;
        }
        let Rect { x, y, .. } = room.area;
        let (start, end) = if axis == Axis::Across { (x, room.area.right()) } else { (y, room.area.bottom()) };
        let both = self.parts(windows) == 3;
        // Whether others are after the large windows, and before them.
        let after = both || !matches!(self.side, Side::Right | Side::Bottom);
        let before = both || !after;
        let is_after = if both { (nth - self.count.min(nth)).is_multiple_of(2) } else { after };
        // The edge of the large windows that goes along, and where it comes to be.
        let (their_end, at) = match nth < self.count {
            true if if is_end { after } else { before } => (is_end, at),
            false if is_after != is_end => (is_after, if is_after { at - room.gap } else { at + room.gap }),
            _ => return None,
        };
        let size = match (both, their_end) {
            (false, true) => at - start,
            (false, false) => end - at,
            // They stay in the middle, so the other edge moves as much.
            (true, true) => 2 * at - start - end,
            (true, false) => start + end - 2 * at,
        };
        Some(size as f32 / free)
    }
}

/// Worked out as if the large windows were at the left, then turned and mirrored.
fn stack(windows: &[Id], room: &Room, master: &Master) -> Vec<(Id, Rect)> {
    let across = master.side.axis() == Axis::Across;
    let turned = |r: Rect| if across { r } else { Rect::new(r.y, r.x, r.height, r.width) };
    let least = |id: &Id| {
        let (width, height) = room.least(*id);
        if across { (width, height) } else { (height, width) }
    };
    let (area, gap) = (turned(room.area), room.gap);
    let part = |ids: &[Id], x: i32, width: i32| {
        let count = ids.len() as i32;
        let free = (area.height - gap * (count - 1)).max(count);
        let mut y = area.y;
        let heights = shares(free, ids.iter().map(|id| (1.0, least(id).1)));
        let place = |(id, height): (&Id, i32)| {
            let place = Rect::new(x, y, width.max(1), height);
            y += height + gap;
            (*id, place)
        };
        ids.iter().zip(heights).map(place).collect::<Vec<_>>()
    };
    let widest = |ids: &[Id]| ids.iter().map(|id| least(id).0).max().unwrap_or(0);
    let (large, others) = windows.split_at(master.count.min(windows.len()));
    let mut places = match master.parts(windows.len()) {
        1 => part(large, area.x, area.width),
        2 => {
            let free = area.width - gap;
            let wide = share(free, master.share, (widest(large), widest(others)));
            [part(large, area.x, wide), part(others, area.x + wide + gap, free - wide)].concat()
        }
        _ => {
            let every_other = |from: usize| others.iter().copied().skip(from).step_by(2).collect::<Vec<_>>();
            let (after, before) = (every_other(0), every_other(1));
            let free = area.width - 2 * gap;
            let needs = (widest(&before), widest(&after));
            let wide = share(free, master.share, (widest(large), needs.0 + needs.1));
            let first = share(free - wide, 0.5, needs);
            let x = area.x + first + gap;
            [part(large, x, wide), part(&after, x + wide + gap, free - wide - first), part(&before, area.x, first)]
                .concat()
        }
    };
    for (_, place) in &mut places {
        if matches!(master.side, Side::Right | Side::Bottom) {
            place.x = area.x + area.right() - place.right();
        }
        *place = turned(*place);
    }
    places
}

/// Shares `free` pixels by weight, but for those that need more than that. When there is not enough for all, by need.
fn shares(free: i32, wanted: impl Iterator<Item = (f32, i32)>) -> Vec<i32> {
    let mut wanted: Vec<(f64, i32)> = wanted.map(|(weight, need)| (f64::from(weight), need)).collect();
    let enough = wanted.iter().map(|(_, need)| need).sum::<i32>() <= free;
    if !enough {
        // All lack as much for their size, so that windows overlap as little as can be.
        wanted.iter_mut().for_each(|(weight, need)| *weight = f64::from(*need));
    }
    let (mut left, mut all) = (free, wanted.iter().map(|(weight, _)| weight).sum::<f64>());
    let mut own = vec![None; wanted.len()];
    // One that needs more leaves less for the others, of which another may need more then.
    let lacks =
        |(weight, need): (f64, i32), left: i32, all: f64| f64::from(need) * all > f64::from(left) * weight + 1e-3;
    while enough && let Some(at) = (0..wanted.len()).find(|at| own[*at].is_none() && lacks(wanted[*at], left, all)) {
        own[at] = Some(wanted[at].1);
        left -= wanted[at].1;
        all -= wanted[at].0;
    }
    let mut before = 0.0;
    let shared = own.into_iter().zip(&wanted).map(|(own, (weight, _))| {
        own.unwrap_or_else(|| {
            // Each edge is rounded from the whole, so what is left over is spread and the last ends where the area does.
            let edge = |before: f64| (f64::from(left) * before / all + 1e-3).floor() as i32;
            let start = edge(before);
            before += weight;
            edge(before) - start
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
        Room { area: AREA, alone: None, tabs: 0, gap, floor: (0, 0), smallest }
    }

    fn of(share: f32) -> Master {
        Master { share, ..Master::default() }
    }

    fn tree(count: Id) -> Tree {
        let mut tree = Tree::default();
        (1..=count).for_each(|id| tree.insert(id, Some(id - 1)));
        tree
    }

    #[test]
    fn the_stack_shares_the_height_to_the_last_pixel() {
        let places = Layout::Master.places(&tree(4), &room(7, &Smallest::new()), &of(0.6), &Strip::default());
        assert_eq!(places[0].1, Rect::new(-1920, 40, 1148, 1000));
        let stack: Vec<Rect> = places[1..].iter().map(|(_, r)| *r).collect();
        assert!(stack.windows(2).all(|pair| pair[1].y - pair[0].bottom() == 7));
        assert_eq!((stack[0].y, stack[2].bottom(), stack[2].right()), (40, 1040, 0));
        assert_eq!(
            Layout::Master.places(&tree(1), &room(7, &Smallest::new()), &of(0.6), &Strip::default()),
            [(1, AREA)]
        );
    }

    #[test]
    fn the_strip_shows_whole_columns_and_goes_no_further_than_it_must() {
        let (none, windows) = (Smallest::new(), [1, 2, 3, 4, 5]);
        let room = room(10, &none);
        let mut strip = Strip::new(2);
        let mut seen = |at: Id| {
            strip.follow(&windows, Some(at));
            strip.places(&windows, &room).iter().map(|(id, _)| *id).collect::<Vec<_>>()
        };
        assert_eq!((seen(1), seen(2), seen(3)), (vec![1, 2], vec![1, 2], vec![2, 3]));
        assert_eq!((seen(2), seen(5), seen(4), seen(1)), (vec![2, 3], vec![4, 5], vec![4, 5], vec![1, 2]));
        assert_eq!(strip.places(&windows, &room)[1].1, Rect::new(-955, 40, 955, 1000));
        assert_eq!(strip.places(&[7], &room), [(7, AREA)], "fewer than there could be share all of it");
        assert_eq!(strip.places(&[], &room), []);

        let wide = Smallest::from([(4, (1200, 0)), (5, (900, 0))]);
        let narrow = Room { smallest: &wide, ..room };
        strip.follow(&windows, Some(5));
        assert_eq!(strip.places(&windows, &narrow), [(5, AREA)], "no room for both");
        strip.follow(&windows, Some(4));
        assert_eq!(strip.places(&windows, &narrow), [(4, AREA)]);
    }

    #[test]
    fn columns_in_view_share_their_widths() {
        let (none, windows) = (Smallest::from([(2, (300, 0))]), [1, 2, 3, 4]);
        let room = room(10, &none);
        let mut strip = Strip::new(3);
        strip.follow(&windows, Some(1));
        let widths = |strip: &Strip| strip.places(&windows, &room).iter().map(|(_, r)| r.width).collect::<Vec<_>>();
        assert_eq!(widths(&strip), [633, 633, 634]);
        assert!(strip.grow(1, 0.1, &windows, &room));
        let grown = widths(&strip);
        assert!((grown[0] - 823).abs() <= 1 && (grown[1] - grown[2]).abs() <= 1, "{grown:?}");
        assert!(strip.set_edge(2, Dir::Left, -1020, &windows, &room));
        let places = strip.places(&windows, &room);
        assert!((places[1].1.x + 1020).abs() <= 1 && (places[2].1.width - grown[2]).abs() <= 1, "{places:?}");
        assert!(strip.set_edge(1, Dir::Right, 5000, &windows, &room));
        assert_eq!(widths(&strip)[1], 300, "as narrow as it gets");
        assert!(
            !strip.set_edge(1, Dir::Left, 0, &windows, &room) && !strip.set_edge(3, Dir::Right, 0, &windows, &room)
        );
        assert!(
            !strip.set_edge(4, Dir::Left, 0, &windows, &room) && !strip.grow(4, 0.1, &windows, &room),
            "out of view"
        );
        assert_eq!(widths(&strip).iter().sum::<i32>(), 1900);
    }

    #[test]
    fn whatever_is_opened_windows_never_overlap_or_leave_the_screen() {
        for layout in [Layout::Dwindle, Layout::Master] {
            for (count, gap) in [(1, 0), (2, 8), (5, 8), (9, 20), (12, 3)] {
                let places =
                    layout.places(&tree(count), &room(gap, &Smallest::new()), &Master::default(), &Strip::default());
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
    fn the_large_windows_are_where_they_are_wanted() {
        let none = Smallest::new();
        let places = |side, count, windows| {
            let places = Layout::Master.places(
                &tree(windows),
                &room(10, &none),
                &Master { share: 0.5, count, side },
                &Strip::default(),
            );
            let of = |id: Id| places.iter().find(|(other, _)| *other == id).unwrap().1;
            (1..=windows).map(of).collect::<Vec<_>>()
        };
        let right = places(Side::Right, 1, 3);
        assert_eq!(right[0], Rect::new(-955, 40, 955, 1000));
        assert_eq!((right[1], right[2].bottom()), (Rect::new(-1920, 40, 955, 495), 1040));
        assert_eq!(places(Side::Top, 1, 2), [Rect::new(-1920, 40, 1920, 495), Rect::new(-1920, 545, 1920, 495)]);
        let bottom = places(Side::Bottom, 2, 3);
        assert_eq!((bottom[0].y, bottom[1].x, bottom[2]), (545, -955, Rect::new(-1920, 40, 1920, 495)));
        let centre = places(Side::Centre, 1, 4);
        assert_eq!(centre[0], Rect::new(-1435, 40, 950, 1000));
        assert_eq!(
            (centre[1].x, centre[2].x, centre[3].x),
            (-475, -1920, -475),
            "first at the right, then at the left"
        );
        assert_eq!((centre[2].width, centre[2].height, centre[1].height), (475, 1000, 495));
        assert_eq!(places(Side::Centre, 1, 2), places(Side::Left, 1, 2), "no side is left empty");
        assert_eq!(places(Side::Left, 5, 2), places(Side::Left, 2, 2), "all of them are large");
        assert_eq!(places(Side::Left, 2, 2)[1], Rect::new(-1920, 545, 1920, 495));
    }

    #[test]
    fn an_edge_of_the_large_windows_goes_where_it_is_dragged() {
        let none = Smallest::new();
        let room = room(10, &none);
        let edge = |r: &Rect, dir| match dir {
            Dir::Left => r.x,
            Dir::Right => r.right(),
            Dir::Up => r.y,
            Dir::Down => r.bottom(),
        };
        for side in Side::ALL {
            for (count, windows) in [(1, 2), (1, 5), (2, 3), (2, 6)] {
                let master = Master { share: 0.5, count, side };
                let places = |master| Layout::Master.places(&tree(windows as Id), &room, &master, &Strip::default());
                let before = places(master);
                let mut moved = 0;
                for dir in [Dir::Left, Dir::Right, Dir::Up, Dir::Down] {
                    for (id, place) in &before {
                        let to = edge(place, dir) + 60;
                        let Some(share) = master.share_at(*id as usize - 1, windows, dir, to, &room) else { continue };
                        let after = places(Master { share, ..master });
                        let is = edge(&after.iter().find(|(other, _)| other == id).unwrap().1, dir);
                        assert!((is - to).abs() <= 1, "{side:?} {count} of {windows}, {dir:?} of {id}: {is} for {to}");
                        moved += 1;
                    }
                }
                assert_eq!(moved, windows + if master.parts(windows) == 3 { count } else { 0 }, "{side:?}");
            }
        }
        assert_eq!(Master { count: 3, ..Master::default() }.share_at(0, 3, Dir::Right, 0, &room), None);
    }

    #[test]
    fn focus_goes_to_the_neighbour_last_used() {
        let places = Layout::Master.places(&tree(4), &room(8, &Smallest::new()), &of(0.5), &Strip::default());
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
        let places = Layout::Master.places(&tree(4), &room(10, &smallest), &of(0.6), &Strip::default());
        let sizes: Vec<(i32, i32)> = places.iter().map(|(_, r)| (r.width, r.height)).collect();
        assert_eq!(sizes, [(1010, 1000), (900, 220), (900, 500), (900, 260)]);
        assert_eq!(places[3].1.bottom(), AREA.bottom());
        let too_much = Smallest::from([(2, (0, 400)), (3, (0, 400)), (4, (0, 400))]);
        let places = Layout::Master.places(&tree(4), &room(10, &too_much), &of(0.6), &Strip::default());
        assert!(places[1..].iter().all(|(_, r)| (326..=327).contains(&r.height)), "{places:?}");
        let one_tall = Smallest::from([(2, (0, 600)), (3, (0, 200)), (4, (0, 200))]);
        let places = Layout::Master.places(&tree(4), &room(10, &one_tall), &of(0.6), &Strip::default());
        let heights: Vec<i32> = places[1..].iter().map(|(_, r)| r.height).collect();
        assert_eq!(heights, [588, 196, 196], "each lacks a little, not one of them half");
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
