//! A workspace: the windows on it, how they are laid out, and which was used last.

use mochi_core::geometry::Rect;
use mochi_core::snap::Dir;

use crate::Id;
use crate::layout::{Layout, beside};
use crate::tree::Tree;

#[derive(Clone, Debug, PartialEq)]
pub struct Workspace {
    pub name: String,
    pub layout: Layout,
    /// The first window's share in the master layout.
    pub master: f32,
    pub tiled: Tree,
    /// Windows that keep the place their user gave them, above the tiled ones.
    pub floating: Vec<Id>,
    /// Every window here by last use, the one in use first.
    recent: Vec<Id>,
}

impl Workspace {
    pub fn new(name: impl Into<String>, layout: Layout, master: f32) -> Self {
        let (tiled, floating, recent) = Default::default();
        Self { name: name.into(), layout, master, tiled, floating, recent }
    }

    /// The window in use, if any.
    pub fn focused(&self) -> Option<Id> {
        self.recent.first().copied()
    }

    /// Adds a window and makes it the one in use. A tiled one opens beside the tiled window used last.
    pub fn open(&mut self, id: Id, floating: bool) {
        if self.recent.contains(&id) {
            return self.focus(id);
        }
        if floating {
            self.floating.push(id);
        } else {
            let beside = self.recent.iter().copied().find(|&other| self.tiled.contains(other));
            self.tiled.insert(id, beside);
        }
        self.recent.insert(0, id);
    }

    /// Forgets a window that closed or went elsewhere; the one used before it is in use then.
    pub fn close(&mut self, id: Id) {
        self.tiled.remove(id);
        self.floating.retain(|other| *other != id);
        self.recent.retain(|other| *other != id);
    }

    /// Notes that `id` is in use. Windows that are not here change nothing.
    pub fn focus(&mut self, id: Id) {
        if let Some(at) = self.recent.iter().position(|other| *other == id) {
            self.recent[..=at].rotate_right(1);
        }
    }

    /// Lets a tiled window float, or tiles a floating one.
    pub fn toggle_floating(&mut self, id: Id) {
        if self.tiled.contains(id) {
            self.tiled.remove(id);
            self.floating.push(id);
        } else if self.floating.contains(&id) {
            self.floating.retain(|other| *other != id);
            let beside = self.recent.iter().copied().find(|&other| self.tiled.contains(other));
            self.tiled.insert(id, beside);
        }
    }

    /// Where the tiled windows go in `area`, pixels.
    pub fn places(&self, area: Rect, gap: i32) -> Vec<(Id, Rect)> {
        self.layout.places(&self.tiled, area, gap, self.master)
    }

    /// The window to go to from the one in use; None at the edge, where the next screen's turn comes.
    pub fn toward(&self, dir: Dir, area: Rect, gap: i32) -> Option<Id> {
        beside(&self.places(area, gap), self.focused()?, dir, &self.recent)
    }

    /// Has the window in use change places with the one in direction `dir`. False at the edge.
    pub fn shift(&mut self, dir: Dir, area: Rect, gap: i32) -> bool {
        let (Some(own), Some(other)) = (self.focused(), self.toward(dir, area, gap)) else { return false };
        self.tiled.swap(own, other);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect::new(0, 0, 1600, 900);

    fn with(count: Id) -> Workspace {
        let mut workspace = Workspace::new("1", Layout::Dwindle, 0.55);
        (1..=count).for_each(|id| workspace.open(id, false));
        workspace
    }

    #[test]
    fn closing_goes_back_to_the_window_used_before() {
        let mut w = with(3);
        w.focus(1);
        w.close(1);
        assert_eq!(w.focused(), Some(3));
        w.focus(77);
        assert_eq!(w.focused(), Some(3), "a window from elsewhere");
        w.close(3);
        w.close(2);
        assert_eq!((w.focused(), w.places(AREA, 8)), (None, vec![]));
    }

    #[test]
    fn a_floating_window_takes_no_room_and_comes_back() {
        let mut w = with(2);
        w.open(5, true);
        assert_eq!(w.places(AREA, 8).len(), 2);
        assert_eq!(w.toward(Dir::Left, AREA, 8), None, "it is beside nothing");
        w.toggle_floating(5);
        assert_eq!((w.places(AREA, 8).len(), w.floating.len()), (3, 0));
        w.toggle_floating(5);
        assert_eq!((w.places(AREA, 8).len(), w.focused()), (2, Some(5)));
    }

    #[test]
    fn a_shifted_window_stays_in_use_at_its_new_place() {
        let mut w = with(2);
        let right = w.places(AREA, 8)[1].1;
        assert!(w.shift(Dir::Left, AREA, 8) && !w.shift(Dir::Left, AREA, 8));
        assert_eq!(w.focused(), Some(2));
        assert_eq!(w.places(AREA, 8)[1], (1, right));
    }
}
