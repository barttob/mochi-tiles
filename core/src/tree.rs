//! The dwindle layout's tree: every window is a leaf, every split shares its area between two halves. Opening a window
//! halves the one it opens beside; closing one gives its area back to its other half.

use mochi_core::geometry::Rect;

use crate::Id;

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
enum Node {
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
    root: Option<Node>,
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

    /// Where each window goes in `area`, with `gap` pixels between them.
    pub fn places(&self, area: Rect, gap: i32) -> Vec<(Id, Rect)> {
        let mut out = Vec::new();
        if let Some(root) = &self.root {
            root.place(area, gap, &mut out);
        }
        out
    }

    /// Gives `id` a larger (or with a negative `by`, smaller) share along `axis` of the nearest split that goes that
    /// way in `area`. False when there is none. Every split keeps its way from then on: without that, making a
    /// window narrower could turn the split beside it over.
    pub fn resize(&mut self, id: Id, axis: Axis, by: f32, area: Rect, gap: i32) -> bool {
        let Some(root) = self.root.as_mut().filter(|root| root.holds(id)) else { return false };
        root.keep_ways(area, gap);
        root.resize(id, axis, by, area, gap)
    }

    /// Turns the split `id` is in, and keeps it that way whatever its shape.
    pub fn turn(&mut self, id: Id, area: Rect, gap: i32) {
        if let Some(root) = self.root.as_mut() {
            root.turn(id, area, gap);
        }
    }
}

/// `area` in two with `gap` pixels between, the first with `ratio` of it.
fn halves(area: Rect, axis: Axis, ratio: f32, gap: i32) -> [Rect; 2] {
    let share = |whole: i32| {
        // An area smaller than its gap still gives both a pixel.
        let gap = gap.min((whole - 2).max(0));
        let first = (((whole - gap) as f32 * ratio).round() as i32).clamp(1, (whole - gap - 1).max(1));
        (first, first + gap, (whole - gap - first).max(1))
    };
    match axis {
        Axis::Across => {
            let (first, at, second) = share(area.width);
            [Rect { width: first, ..area }, Rect { x: area.x + at, width: second, ..area }]
        }
        Axis::Down => {
            let (first, at, second) = share(area.height);
            [Rect { height: first, ..area }, Rect { y: area.y + at, height: second, ..area }]
        }
    }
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

    fn place(&self, area: Rect, gap: i32, out: &mut Vec<(Id, Rect)>) {
        match self {
            Self::Window(id) => out.push((*id, area)),
            Self::Split { axis, ratio, halves: nodes } => {
                let areas = halves(area, axis.unwrap_or(Axis::of(area)), *ratio, gap);
                nodes.iter().zip(areas).for_each(|(node, area)| node.place(area, gap, out));
            }
        }
    }

    fn keep_ways(&mut self, area: Rect, gap: i32) {
        let Self::Split { axis, ratio, halves: nodes } = self else { return };
        let along = *axis.get_or_insert(Axis::of(area));
        nodes.iter_mut().zip(halves(area, along, *ratio, gap)).for_each(|(node, area)| node.keep_ways(area, gap));
    }

    fn resize(&mut self, id: Id, wanted: Axis, by: f32, area: Rect, gap: i32) -> bool {
        let Self::Split { axis, ratio, halves: nodes } = self else { return false };
        let along = axis.unwrap_or(Axis::of(area));
        let areas = halves(area, along, *ratio, gap);
        let half = usize::from(!nodes[0].holds(id));
        if nodes[half].resize(id, wanted, by, areas[half], gap) {
            return true;
        }
        if along != wanted {
            return false;
        }
        let by = if half == 0 { by } else { -by };
        *ratio = (*ratio + by).clamp(*RATIO.start(), *RATIO.end());
        true
    }

    fn turn(&mut self, id: Id, area: Rect, gap: i32) {
        let Self::Split { axis, ratio, halves: nodes } = self else { return };
        let along = axis.unwrap_or(Axis::of(area));
        if nodes.contains(&Self::Window(id)) {
            *axis = Some(along.other());
            return;
        }
        let areas = halves(area, along, *ratio, gap);
        for (node, area) in nodes.iter_mut().zip(areas) {
            if node.holds(id) {
                node.turn(id, area, gap);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect::new(0, 0, 1010, 600);

    fn tree(count: Id) -> Tree {
        let mut tree = Tree::default();
        (1..=count).for_each(|id| tree.insert(id, Some(id - 1)));
        tree
    }

    fn at(tree: &Tree, id: Id) -> Rect {
        tree.places(AREA, 10).into_iter().find(|(other, _)| *other == id).unwrap().1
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
        assert!(tree.resize(3, Axis::Across, 0.1, AREA, 10));
        assert_eq!(at(&tree, 1).width, 400);
        assert!(tree.resize(2, Axis::Down, 0.1, AREA, 10));
        assert_eq!(at(&tree, 2).height, 354);
        assert!(!tree.resize(1, Axis::Down, 0.1, AREA, 10), "nothing above or below it");
        assert!(!tree.resize(9, Axis::Across, 0.1, AREA, 10));
        for _ in 0..50 {
            tree.resize(1, Axis::Across, -0.1, AREA, 10);
        }
        assert_eq!(at(&tree, 1).width, 100, "a window never shrinks away");
    }

    #[test]
    fn turning_and_swapping_keep_every_window() {
        let mut tree = tree(3);
        tree.turn(2, AREA, 10);
        assert_eq!((at(&tree, 2).height, at(&tree, 3).height), (600, 600));
        tree.swap(1, 3);
        assert_eq!(tree.windows(), [3, 2, 1]);
        tree.swap(1, 9);
        assert_eq!(tree.windows(), [3, 2, 1]);
    }
}
