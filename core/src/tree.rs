//! The dwindle layout's tree: every window is a leaf, every split shares its area between two halves. Opening a window
//! halves the one it opens beside; closing one gives its area back to its other half.

use mochi_core::geometry::Rect;

use crate::Id;
use crate::layout::Room;

/// How far a split may go from even.
pub(crate) const RATIO: std::ops::RangeInclusive<f32> = 0.1..=0.9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// Side by side.
    Across,
    /// One above the other.
    Down,
}

impl Axis {
    /// The way that leaves both halves of `area` closest to square.
    fn of(area: Rect) -> Self {
        if area.width >= area.height { Self::Across } else { Self::Down }
    }

    pub fn other(self) -> Self {
        match self {
            Self::Across => Self::Down,
            Self::Down => Self::Across,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Node {
    Window(Id),
    Split {
        /// None follows the shape of the area, so a split turns by itself when what is around it changes.
        axis: Option<Axis>,
        /// The first half's share.
        ratio: f32,
        halves: Box<[Node; 2]>,
    },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tree {
    pub(crate) root: Option<Node>,
}

impl Tree {
    /// Every window, from the first half of each split to the second.
    pub fn windows(&self) -> Vec<Id> {
        let mut out = Vec::new();
        if let Some(root) = &self.root {
            root.collect(&mut out);
        }
        out
    }

    pub fn contains(&self, id: Id) -> bool {
        self.root.as_ref().is_some_and(|root| root.holds(id))
    }

    /// Adds `id`, halving the window `beside` (the last one when it is not here). Does nothing when it is there.
    pub fn insert(&mut self, id: Id, beside: Option<Id>) {
        if self.contains(id) {
            return;
        }
        let beside = beside.filter(|&other| self.contains(other)).or_else(|| self.windows().last().copied());
        match (&mut self.root, beside) {
            (Some(root), Some(beside)) => root.split(beside, id),
            (root, _) => *root = Some(Node::Window(id)),
        }
    }

    /// Takes `id` out; what it shared an area with has it alone then.
    pub fn remove(&mut self, id: Id) {
        self.root = self.root.take().and_then(|root| root.without(id));
    }

    /// Has `a` and `b` change places. Does nothing unless both are here.
    pub fn swap(&mut self, a: Id, b: Id) {
        if let Some(root) = self.root.as_mut().filter(|root| root.holds(a) && root.holds(b)) {
            root.each(&mut |id| {
                *id = match *id {
                    id if id == a => b,
                    id if id == b => a,
                    id => id,
                };
            });
        }
    }

    /// Where each window goes. All get their smallest size, if there is room for that.
    pub fn places(&self, room: &Room) -> Vec<(Id, Rect)> {
        let mut out = Vec::new();
        if let Some(root) = &self.root {
            root.place(room.area, room.area, room, &mut out);
        }
        out
    }

    /// Gives `id` a larger (or with a negative `by`, smaller) share along `axis` of the nearest split that goes that
    /// way. False when there is none. Every split keeps its way from then on: without that, making a
    /// window narrower could turn the split beside it over.
    pub fn resize(&mut self, id: Id, axis: Axis, by: f32, room: &Room) -> bool {
        let Some(root) = self.root.as_mut().filter(|root| root.holds(id)) else { return false };
        root.keep_ways(room.area, room);
        root.resize(id, axis, by, room.area, room.area, room)
    }

    /// Turns the split `id` is in, and keeps it that way whatever its shape.
    pub fn turn(&mut self, id: Id, room: &Room) {
        if let Some(root) = self.root.as_mut() {
            root.turn(id, room.area, room);
        }
    }
}

/// The first part's share of `free` pixels, by `ratio` as far as both parts get what they need.
pub(crate) fn share(free: i32, ratio: f32, needs: (i32, i32)) -> i32 {
    let first = ((free as f32 * ratio).round() as i32).clamp(1, (free - 1).max(1));
    if needs.0 + needs.1 > free { first } else { first.clamp(needs.0, free - needs.1) }
}

/// The pixels two parts share. A length smaller than its gap still gives both a pixel.
fn free(whole: i32, gap: i32) -> i32 {
    whole - gap.min((whole - 2).max(0))
}

/// `area` in two with a gap between, the first with `ratio` of it, unless one needs more.
fn halves(area: Rect, axis: Axis, ratio: f32, gap: i32, needs: [(i32, i32); 2]) -> [Rect; 2] {
    let split = |whole: i32, needs: (i32, i32)| {
        let free = free(whole, gap);
        let first = share(free, ratio, needs);
        (first, first + whole - free, (free - first).max(1))
    };
    let [a, b] = needs;
    match axis {
        Axis::Across => {
            let (first, at, second) = split(area.width, (a.0, b.0));
            [Rect { width: first, ..area }, Rect { x: area.x + at, width: second, ..area }]
        }
        Axis::Down => {
            let (first, at, second) = split(area.height, (a.1, b.1));
            [Rect { height: first, ..area }, Rect { y: area.y + at, height: second, ..area }]
        }
    }
}

/// The halves of a split.
struct Divided {
    needs: [(i32, i32); 2],
    /// By its ratio alone. The splits inside go by the shape of these: going by the areas they get, one could turn over
    /// for what another window needs, and then need something else itself.
    even: [Rect; 2],
    areas: [Rect; 2],
}

fn divide(nodes: &[Node; 2], even: Rect, area: Rect, axis: Axis, ratio: f32, room: &Room) -> Divided {
    let even = halves(even, axis, ratio, room.gap, [(0, 0); 2]);
    let needs = [nodes[0].needs(even[0], room), nodes[1].needs(even[1], room)];
    Divided { needs, even, areas: halves(area, axis, ratio, room.gap, needs) }
}

impl Node {
    fn collect(&self, out: &mut Vec<Id>) {
        match self {
            Self::Window(id) => out.push(*id),
            Self::Split { halves, .. } => halves.iter().for_each(|half| half.collect(out)),
        }
    }

    fn holds(&self, id: Id) -> bool {
        match self {
            Self::Window(own) => *own == id,
            Self::Split { halves, .. } => halves.iter().any(|half| half.holds(id)),
        }
    }

    fn each(&mut self, f: &mut impl FnMut(&mut Id)) {
        match self {
            Self::Window(id) => f(id),
            Self::Split { halves, .. } => halves.iter_mut().for_each(|half| half.each(f)),
        }
    }

    fn split(&mut self, beside: Id, id: Id) {
        match self {
            Self::Window(own) if *own == beside => {
                let halves = Box::new([Self::Window(beside), Self::Window(id)]);
                *self = Self::Split { axis: None, ratio: 0.5, halves };
            }
            Self::Window(_) => {}
            Self::Split { halves, .. } => halves.iter_mut().for_each(|half| half.split(beside, id)),
        }
    }

    fn without(self, id: Id) -> Option<Self> {
        match self {
            Self::Window(own) => (own != id).then_some(self),
            Self::Split { axis, ratio, halves } => {
                let [first, second] = *halves;
                match (first.without(id), second.without(id)) {
                    (Some(first), Some(second)) => Some(Self::Split { axis, ratio, halves: Box::new([first, second]) }),
                    (left, right) => left.or(right),
                }
            }
        }
    }

    /// The smallest width and height it can have, its splits going the way they do in `even`.
    fn needs(&self, even: Rect, room: &Room) -> (i32, i32) {
        match self {
            Self::Window(id) => room.least(*id),
            Self::Split { axis, ratio, halves: nodes } => {
                let along = axis.unwrap_or(Axis::of(even));
                let [a, b] = divide(nodes, even, even, along, *ratio, room).needs;
                match along {
                    Axis::Across => (a.0 + b.0 + room.gap, a.1.max(b.1)),
                    Axis::Down => (a.0.max(b.0), a.1 + b.1 + room.gap),
                }
            }
        }
    }

    fn place(&self, even: Rect, area: Rect, room: &Room, out: &mut Vec<(Id, Rect)>) {
        match self {
            Self::Window(id) => out.push((*id, area)),
            Self::Split { axis, ratio, halves: nodes } => {
                let halves = divide(nodes, even, area, axis.unwrap_or(Axis::of(even)), *ratio, room);
                for (at, node) in nodes.iter().enumerate() {
                    node.place(halves.even[at], halves.areas[at], room, out);
                }
            }
        }
    }

    fn keep_ways(&mut self, even: Rect, room: &Room) {
        let Self::Split { axis, ratio, halves: nodes } = self else { return };
        let along = *axis.get_or_insert(Axis::of(even));
        let halves = halves(even, along, *ratio, room.gap, [(0, 0); 2]);
        nodes.iter_mut().zip(halves).for_each(|(node, even)| node.keep_ways(even, room));
    }

    fn resize(&mut self, id: Id, wanted: Axis, by: f32, even: Rect, area: Rect, room: &Room) -> bool {
        let Self::Split { axis, ratio, halves: nodes } = self else { return false };
        let along = axis.unwrap_or(Axis::of(even));
        let Divided { needs, even, areas } = divide(nodes, even, area, along, *ratio, room);
        let half = usize::from(!nodes[0].holds(id));
        if nodes[half].resize(id, wanted, by, even[half], areas[half], room) {
            return true;
        }
        if along != wanted {
            return false;
        }
        let by = if half == 0 { by } else { -by };
        let (first, whole, needs) = match along {
            Axis::Across => (areas[0].width, area.width, (needs[0].0, needs[1].0)),
            Axis::Down => (areas[0].height, area.height, (needs[0].1, needs[1].1)),
        };
        // From what it is, not from what was asked for: where a window cannot get smaller, the way back starts at once.
        let free = free(whole, room.gap);
        let is = |first: i32| first as f32 / free as f32;
        let from = if (is(first) - *ratio).abs() * free as f32 > 1.0 { is(first) } else { *ratio };
        let asked = (from + by).clamp(*RATIO.start(), *RATIO.end());
        let gets = share(free, asked, needs);
        *ratio = if (is(gets) - asked).abs() * free as f32 > 1.0 { is(gets) } else { asked };
        true
    }

    fn turn(&mut self, id: Id, even: Rect, room: &Room) {
        let Self::Split { axis, ratio, halves: nodes } = self else { return };
        let along = axis.unwrap_or(Axis::of(even));
        if nodes.contains(&Self::Window(id)) {
            *axis = Some(along.other());
            return;
        }
        let halves = halves(even, along, *ratio, room.gap, [(0, 0); 2]);
        for (node, even) in nodes.iter_mut().zip(halves) {
            if node.holds(id) {
                node.turn(id, even, room);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::Smallest;

    const AREA: Rect = Rect::new(0, 0, 1010, 600);

    fn tree(count: Id) -> Tree {
        let mut tree = Tree::default();
        (1..=count).for_each(|id| tree.insert(id, Some(id - 1)));
        tree
    }

    fn room(smallest: &Smallest) -> Room<'_> {
        Room { area: AREA, gap: 10, floor: (0, 0), smallest }
    }

    fn at(tree: &Tree, id: Id) -> Rect {
        tree.places(&room(&Smallest::new())).into_iter().find(|(other, _)| *other == id).unwrap().1
    }

    #[test]
    fn each_new_window_halves_the_one_before() {
        let tree = tree(3);
        assert_eq!(at(&tree, 1), Rect::new(0, 0, 500, 600));
        assert_eq!(at(&tree, 2), Rect::new(510, 0, 500, 295));
        assert_eq!(at(&tree, 3), Rect::new(510, 305, 500, 295));
    }

    #[test]
    fn a_closed_window_leaves_its_area_to_its_other_half() {
        let mut tree = tree(3);
        tree.remove(2);
        assert_eq!(at(&tree, 3), Rect::new(510, 0, 500, 600));
        tree.remove(1);
        assert_eq!(at(&tree, 3), AREA);
        tree.remove(3);
        assert_eq!(tree, Tree::default());
        tree.remove(3);
        tree.insert(4, Some(99));
        assert_eq!(tree.windows(), [4]);
    }

    #[test]
    fn resizing_moves_the_nearest_edge_that_goes_that_way() {
        let mut tree = tree(3);
        assert!(tree.resize(3, Axis::Across, 0.1, &room(&Smallest::new())));
        assert_eq!(at(&tree, 1).width, 400);
        assert!(tree.resize(2, Axis::Down, 0.1, &room(&Smallest::new())));
        assert_eq!(at(&tree, 2).height, 354);
        assert!(!tree.resize(1, Axis::Down, 0.1, &room(&Smallest::new())), "nothing above or below it");
        assert!(!tree.resize(9, Axis::Across, 0.1, &room(&Smallest::new())));
        for _ in 0..50 {
            tree.resize(1, Axis::Across, -0.1, &room(&Smallest::new()));
        }
        assert_eq!(at(&tree, 1).width, 100, "a window never shrinks away");
    }

    #[test]
    fn turning_and_swapping_keep_every_window() {
        let mut tree = tree(3);
        tree.turn(2, &room(&Smallest::new()));
        assert_eq!((at(&tree, 2).height, at(&tree, 3).height), (600, 600));
        tree.swap(1, 3);
        assert_eq!(tree.windows(), [3, 2, 1]);
        tree.swap(1, 9);
        assert_eq!(tree.windows(), [3, 2, 1]);
    }

    #[test]
    fn windows_get_their_smallest_size_while_there_is_room() {
        let mut tree = tree(3);
        let smallest = Smallest::from([(1, (100, 100)), (2, (700, 200)), (3, (300, 400))]);
        let at =
            |tree: &Tree, id: Id| tree.places(&room(&smallest)).into_iter().find(|(other, _)| *other == id).unwrap().1;
        assert_eq!((at(&tree, 1).width, at(&tree, 2).width), (300, 700));
        assert_eq!(
            (at(&tree, 2).height, at(&tree, 3).height),
            (295, 295),
            "600 are too few for both, so they share evenly"
        );
        tree.remove(3);
        for _ in 0..9 {
            tree.resize(1, Axis::Across, 0.05, &room(&smallest));
        }
        assert_eq!(at(&tree, 1).width, 300, "the other cannot get smaller");
        tree.resize(1, Axis::Across, -0.05, &room(&smallest));
        assert_eq!(at(&tree, 1).width, 250, "and one step back is one step");
    }
}
