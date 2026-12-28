//! The dwindle layout's tree: every window is a leaf, every split shares its area between two halves. Opening a window
//! halves the one it opens beside; closing one gives its area back to its other half.

use mochi_core::geometry::Rect;
use mochi_core::snap::Dir;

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

    /// The one that this direction is along.
    pub fn toward(dir: Dir) -> Self {
        if matches!(dir, Dir::Left | Dir::Right) { Self::Across } else { Self::Down }
    }

    pub fn other(self) -> Self {
        match self {
            Self::Across => Self::Down,
            Self::Down => Self::Across,
        }
    }
}

/// Which way a split goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Way {
    /// By the shape of its area, so it turns by itself when what is around it changes.
    Shape,
    /// Against its shape, since there was no room the other way. By its shape again as soon as there is.
    Tight(Axis),
    /// As its user has it.
    Kept(Axis),
}

impl Way {
    fn along(self, area: Rect) -> Axis {
        match self {
            Self::Shape => Axis::of(area),
            Self::Tight(axis) | Self::Kept(axis) => axis,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Node {
    Window(Id),
    Split {
        way: Way,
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
            (Some(root), Some(beside)) => root.split(beside, id, None, Way::Shape),
            (root, _) => *root = Some(Node::Window(id)),
        }
    }

    /// Adds `id` beside another window along `axis`, whatever the shape of the area, until `loosen` finds room to go by that again.
    pub fn insert_tight(&mut self, id: Id, beside: Id, axis: Axis) {
        if let Some(root) = self.root.as_mut().filter(|root| root.holds(beside) && !root.holds(id)) {
            root.split(beside, id, None, Way::Tight(axis));
        }
    }

    /// Has the splits that went against their shape for want of room go by it again, where all is well then.
    pub fn loosen(&mut self, is_well: impl Fn(&Self) -> bool) {
        let mut skip = 0;
        loop {
            let mut next = self.clone();
            if !next.root.as_mut().is_some_and(|root| root.loosen(&mut skip.clone())) {
                return;
            }
            if is_well(&next) {
                *self = next;
            } else {
                skip += 1;
            }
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

    /// Has `new`, which is not here, take the place of `old`.
    pub fn replace(&mut self, old: Id, new: Id) {
        if let Some(root) = self.root.as_mut() {
            root.each(&mut |id| *id = if *id == old { new } else { *id });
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
        root.resize(id, axis, by, room.area, room.area, room).is_some()
    }

    /// Has the edge of `id` on that side be at `at`, pixels, as far as every window gets what it needs. False when that is an edge of
    /// the whole area. Every split keeps its way from then on.
    pub fn set_edge(&mut self, id: Id, side: Dir, at: i32, room: &Room) -> bool {
        let Some(root) = self.root.as_mut().filter(|root| root.holds(id)) else { return false };
        root.keep_ways(room.area, room);
        root.set_edge(id, side, at, room.area, room.area, room)
    }

    /// Takes `id` from where it is and has it share the area of `other`, on that side of it. Does nothing unless both are here.
    pub fn put_beside(&mut self, id: Id, other: Id, side: Dir) {
        if id == other || !self.contains(id) || !self.contains(other) {
            return;
        }
        self.remove(id);
        if let Some(root) = &mut self.root {
            root.split(other, id, Some(side), Way::Kept(Axis::toward(side)));
        }
    }

    /// Turns the split `id` is in, and keeps it that way whatever its shape.
    pub fn turn(&mut self, id: Id, room: &Room) {
        if let Some(root) = self.root.as_mut() {
            root.turn(id, room.area, room);
        }
    }
}

/// The first part's share of `free` pixels, by `ratio` as far as both parts get what they need. When there is too little for that, both
/// lack as much for their size, so that windows overlap as little as can be.
pub(crate) fn share(free: i32, ratio: f32, needs: (i32, i32)) -> i32 {
    let most = (free - 1).max(1);
    let all = needs.0 + needs.1;
    if all > free {
        return ((f64::from(free) * f64::from(needs.0) / f64::from(all)).round() as i32).clamp(1, most);
    }
    ((free as f32 * ratio).round() as i32).clamp(1, most).clamp(needs.0, free - needs.1)
}

/// `ratio` as far as windows can get smaller, so that the way back starts at once.
fn possible(ratio: f32, free: i32, needs: (i32, i32)) -> f32 {
    let asked = ratio.clamp(*RATIO.start(), *RATIO.end());
    let gets = share(free, asked, needs) as f32 / free as f32;
    if (gets - asked).abs() * free as f32 > 1.0 { gets } else { asked }
}

/// Along `axis`: how long the first half is, the whole, and what each half needs.
fn lengths(axis: Axis, first: Rect, whole: Rect, needs: [(i32, i32); 2]) -> (i32, i32, (i32, i32)) {
    match axis {
        Axis::Across => (first.width, whole.width, (needs[0].0, needs[1].0)),
        Axis::Down => (first.height, whole.height, (needs[0].1, needs[1].1)),
    }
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

    /// `id` comes first at the left or above.
    fn split(&mut self, beside: Id, id: Id, side: Option<Dir>, way: Way) {
        match self {
            Self::Window(own) if *own == beside => {
                let mut halves = Box::new([Self::Window(beside), Self::Window(id)]);
                if matches!(side, Some(Dir::Left | Dir::Up)) {
                    halves.swap(0, 1);
                }
                *self = Self::Split { way, ratio: 0.5, halves };
            }
            Self::Window(_) => {}
            Self::Split { halves, .. } => halves.iter_mut().for_each(|half| half.split(beside, id, side, way)),
        }
    }

    /// Has one tight split, after so many others, go by its shape. False when there are no more.
    fn loosen(&mut self, skip: &mut usize) -> bool {
        let Self::Split { way, halves, .. } = self else { return false };
        if matches!(way, Way::Tight(_)) {
            if *skip == 0 {
                *way = Way::Shape;
                return true;
            }
            *skip -= 1;
        }
        halves.iter_mut().any(|half| half.loosen(skip))
    }

    fn without(self, id: Id) -> Option<Self> {
        match self {
            Self::Window(own) => (own != id).then_some(self),
            Self::Split { way, ratio, halves } => {
                let [first, second] = *halves;
                match (first.without(id), second.without(id)) {
                    (Some(first), Some(second)) => Some(Self::Split { way, ratio, halves: Box::new([first, second]) }),
                    (left, right) => left.or(right),
                }
            }
        }
    }

    /// The smallest width and height it can have, its splits going the way they do in `even`.
    fn needs(&self, even: Rect, room: &Room) -> (i32, i32) {
        match self {
            Self::Window(id) => room.least(*id),
            Self::Split { way, ratio, halves: nodes } => {
                let along = way.along(even);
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
            Self::Split { way, ratio, halves: nodes } => {
                let halves = divide(nodes, even, area, way.along(even), *ratio, room);
                for (at, node) in nodes.iter().enumerate() {
                    node.place(halves.even[at], halves.areas[at], room, out);
                }
            }
        }
    }

    fn keep_ways(&mut self, even: Rect, room: &Room) {
        let Self::Split { way, ratio, halves: nodes } = self else { return };
        let along = way.along(even);
        *way = Way::Kept(along);
        let halves = halves(even, along, *ratio, room.gap, [(0, 0); 2]);
        nodes.iter_mut().zip(halves).for_each(|(node, even)| node.keep_ways(even, room));
    }

    /// Whether anything moved; None when no split goes that way.
    fn resize(&mut self, id: Id, wanted: Axis, by: f32, even: Rect, area: Rect, room: &Room) -> Option<bool> {
        let Self::Split { way, ratio, halves: nodes } = self else { return None };
        let along = way.along(even);
        let Divided { needs, even, areas } = divide(nodes, even, area, along, *ratio, room);
        let half = usize::from(!nodes[0].holds(id));
        let inside = nodes[half].resize(id, wanted, by, even[half], areas[half], room);
        // Where the nearest neighbour cannot get smaller, one further out may. A window that cannot get smaller itself would only
        // have others do so.
        if along != wanted || inside == Some(true) || (inside.is_some() && by < 0.0) {
            return inside;
        }
        let by = if half == 0 { by } else { -by };
        let (first, whole, needs) = lengths(along, areas[0], area, needs);
        // From what it is, not from what was asked for: where a window cannot get smaller, the way back starts at once.
        let free = free(whole, room.gap);
        let is = |first: i32| first as f32 / free as f32;
        let from = if (is(first) - *ratio).abs() * free as f32 > 1.0 { is(first) } else { *ratio };
        let new = possible(from + by, free, needs);
        let moves = share(free, new, needs) != first;
        if moves {
            *ratio = new;
        }
        Some(moves)
    }

    fn set_edge(&mut self, id: Id, side: Dir, at: i32, even: Rect, area: Rect, room: &Room) -> bool {
        let Self::Split { way, ratio, halves: nodes } = self else { return false };
        let along = way.along(even);
        let Divided { needs, even, areas } = divide(nodes, even, area, along, *ratio, room);
        let half = usize::from(!nodes[0].holds(id));
        if nodes[half].set_edge(id, side, at, even[half], areas[half], room) {
            return true;
        }
        let first_ends_there = matches!(side, Dir::Right | Dir::Down);
        if along != Axis::toward(side) || first_ends_there != (half == 0) {
            return false;
        }
        let start = if along == Axis::Across { area.x } else { area.y };
        let (_, whole, needs) = lengths(along, areas[0], area, needs);
        let free = free(whole, room.gap);
        let first = at - start - if half == 0 { 0 } else { whole - free };
        *ratio = possible(first as f32 / free as f32, free, needs);
        true
    }

    fn turn(&mut self, id: Id, even: Rect, room: &Room) {
        let Self::Split { way, ratio, halves: nodes } = self else { return };
        let along = way.along(even);
        if nodes.contains(&Self::Window(id)) {
            *way = Way::Kept(along.other());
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
        Room { area: AREA, alone: None, tabs: 0, gap: 10, floor: (0, 0), smallest }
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
    fn an_edge_goes_where_it_is_put() {
        let (mut tree, none) = (tree(3), Smallest::new());
        let room = room(&none);
        assert!(tree.set_edge(3, Dir::Left, 300, &room) && tree.set_edge(3, Dir::Up, 400, &room));
        assert_eq!(at(&tree, 3), Rect::new(300, 400, 710, 200));
        assert_eq!((at(&tree, 1).right(), at(&tree, 2).bottom()), (290, 390));
        assert!(tree.set_edge(2, Dir::Down, 200, &room) && tree.set_edge(1, Dir::Right, 600, &room));
        assert_eq!((at(&tree, 2).bottom(), at(&tree, 3).x), (200, 610));
        for (id, side) in [(1, Dir::Left), (1, Dir::Up), (2, Dir::Right), (2, Dir::Up), (3, Dir::Down), (9, Dir::Left)]
        {
            assert!(!tree.set_edge(id, side, 300, &room), "{id} {side:?} is at the edge of the screen");
        }
        tree.set_edge(1, Dir::Right, 5000, &room);
        assert_eq!(at(&tree, 1).width, 900, "a window never shrinks away");
    }

    #[test]
    fn a_window_goes_to_the_side_of_another_it_is_put_on() {
        for (side, first) in [(Dir::Left, true), (Dir::Up, true), (Dir::Right, false), (Dir::Down, false)] {
            let mut tree = tree(3);
            tree.put_beside(3, 1, side);
            let order = if first { [3, 1, 2] } else { [1, 3, 2] };
            assert_eq!(tree.windows(), order, "{side:?}");
            let (one, three) = (at(&tree, 1), at(&tree, 3));
            assert_eq!(one.y == three.y, matches!(side, Dir::Left | Dir::Right), "{side:?}");
        }
        let mut tree = tree(2);
        tree.put_beside(1, 1, Dir::Left);
        tree.put_beside(1, 9, Dir::Left);
        assert_eq!(tree.windows(), [1, 2]);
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
            (197, 393),
            "600 are too few for both, so both lack a little"
        );
        tree.remove(3);
        for _ in 0..9 {
            tree.resize(1, Axis::Across, 0.05, &room(&smallest));
        }
        assert_eq!(at(&tree, 1).width, 300, "the other cannot get smaller");
        tree.resize(1, Axis::Across, -0.05, &room(&smallest));
        assert_eq!(at(&tree, 1).width, 250, "and one step back is one step");
    }

    #[test]
    fn growing_goes_on_with_a_neighbour_further_out() {
        // 1 | (2 over (3 | 4)), and 4 is as narrow as it gets.
        let tree_of_4 = || tree(4);
        let smallest = Smallest::from([(4, (245, 0))]);
        let width =
            |tree: &Tree, id: Id| tree.places(&room(&smallest)).into_iter().find(|(o, _)| *o == id).unwrap().1.width;
        let mut tree = tree_of_4();
        let (first, last) = (width(&tree, 1), width(&tree, 4));
        assert_eq!(last, 245);
        assert!(tree.resize(3, Axis::Across, 0.05, &room(&smallest)));
        assert!(width(&tree, 1) < first && width(&tree, 3) > 245, "1 gives way, as 4 cannot");
        let mut tree = tree_of_4();
        assert!(tree.resize(4, Axis::Across, -0.05, &room(&smallest)));
        assert_eq!((width(&tree, 1), width(&tree, 4)), (first, last), "4 stays, and nobody else moves for it");
    }
}
