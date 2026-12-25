//! A workspace: the windows on it, how they are laid out, and which was used last.

use mochi_core::geometry::Rect;
use mochi_core::snap::Dir;

use crate::Id;
use crate::layout::{Layout, beside};
use crate::tree::{Axis, RATIO, Tree};

#[derive(Clone, Debug, PartialEq)]
pub struct Workspace {
    pub name: String,
    pub layout: Layout,
    /// The first window's share in the master layout.
    pub master: f32,
    tiled: Tree,
    /// Windows that keep the place their user gave them, above the tiled ones.
    floating: Vec<(Id, Rect)>,
    /// Minimised windows, with their place if they float when they come back.
    minimised: Vec<(Id, Option<Rect>)>,
    /// The window that has the whole screen; its tile is kept for it.
    fullscreen: Option<Id>,
    /// Every window in sight by last use, the one in use first.
    recent: Vec<Id>,
}

impl Workspace {
    pub fn new(name: impl Into<String>, layout: Layout, master: f32) -> Self {
        Self {
            name: name.into(),
            layout,
            master,
            tiled: Tree::default(),
            floating: Vec::new(),
            minimised: Vec::new(),
            fullscreen: None,
            recent: Vec::new(),
        }
    }

    /// The window in use, if any.
    pub fn focused(&self) -> Option<Id> {
        self.recent.first().copied()
    }

    pub fn fullscreen(&self) -> Option<Id> {
        self.fullscreen
    }

    /// The windows in sight by last use, the one in use first.
    pub fn recent(&self) -> &[Id] {
        &self.recent
    }

    /// Whether the window is here, in sight or minimised.
    pub fn holds(&self, id: Id) -> bool {
        self.recent.contains(&id) || self.minimised.iter().any(|(other, _)| *other == id)
    }

    /// Where the window floats; None for tiled ones and those not in sight.
    pub fn floats(&self, id: Id) -> Option<Rect> {
        self.floating.iter().find(|(other, _)| *other == id).map(|(_, place)| *place)
    }

    /// Adds a window and makes it the one in use. It floats at `float`, or is tiled beside the tiled window used last.
    /// One that is here already comes back as it was.
    pub fn open(&mut self, id: Id, float: Option<Rect>) {
        if let Some(at) = self.minimised.iter().position(|(other, _)| *other == id) {
            let (_, float) = self.minimised.remove(at);
            return self.open(id, float);
        }
        if !self.recent.contains(&id) {
            match float {
                Some(place) => self.floating.push((id, place)),
                None => self.tiled.insert(id, self.last_tiled()),
            }
            self.recent.push(id);
        }
        self.focus(id);
    }

    /// Forgets a window that closed or went elsewhere, and says where it floats if it does; the one used before it is
    /// in use then.
    pub fn close(&mut self, id: Id) -> Option<Rect> {
        let float = self.floats(id).or_else(|| self.minimised.iter().find(|(other, _)| *other == id)?.1);
        self.tiled.remove(id);
        self.floating.retain(|(other, _)| *other != id);
        self.minimised.retain(|(other, _)| *other != id);
        self.recent.retain(|other| *other != id);
        self.fullscreen = self.fullscreen.filter(|other| *other != id);
        self.keep_in_sight();
        float
    }

    /// Takes a window that was minimised out of the layout, but remembers it for `open`.
    pub fn minimise(&mut self, id: Id) {
        if self.recent.contains(&id) {
            let float = self.close(id);
            self.minimised.push((id, float));
        }
    }

    /// Notes that `id` is in use. Windows that are not in sight here change nothing.
    pub fn focus(&mut self, id: Id) {
        if let Some(at) = self.recent.iter().position(|other| *other == id) {
            self.recent[..=at].rotate_right(1);
            self.keep_in_sight();
        }
    }

    /// A tiled window in use would be behind another one that has the whole screen, so that one gives it up.
    fn keep_in_sight(&mut self) {
        let hidden = |other: &Id| self.focused().is_some_and(|own| own != *other && self.tiled.contains(own));
        self.fullscreen = self.fullscreen.filter(|other| !hidden(other));
    }

    /// Lets a tiled window float where it is, or tiles a floating one.
    pub fn toggle_floating(&mut self, id: Id, area: Rect, gap: i32) {
        if let Some((_, place)) = self.places(area, gap).into_iter().find(|(other, _)| *other == id) {
            self.tiled.remove(id);
            self.floating.push((id, place));
        } else if self.floats(id).is_some() {
            self.floating.retain(|(other, _)| *other != id);
            self.tiled.insert(id, self.last_tiled());
            self.keep_in_sight();
        }
    }

    /// Gives a window in sight the whole screen, or takes it back. One that would hide the tiled window in use does not get
    /// it.
    pub fn toggle_fullscreen(&mut self, id: Id) {
        if self.recent.contains(&id) {
            self.fullscreen = (self.fullscreen != Some(id)).then_some(id);
            self.keep_in_sight();
        }
    }

    /// Has a window in sight float at `place`, whatever it did before.
    pub fn float(&mut self, id: Id, place: Rect) {
        if self.tiled.contains(id) {
            self.tiled.remove(id);
            self.floating.push((id, place));
        }
        self.moved(id, place);
    }

    /// Notes where a floating window is now. False for others, whose place is not theirs to choose.
    pub fn moved(&mut self, id: Id, place: Rect) -> bool {
        let Some((_, old)) = self.floating.iter_mut().find(|(other, _)| *other == id) else { return false };
        *old = place;
        true
    }

    /// Where the tiled windows go in `area`, pixels.
    pub fn places(&self, area: Rect, gap: i32) -> Vec<(Id, Rect)> {
        self.layout.places(&self.tiled, area, gap, self.master)
    }

    /// Where every window in sight goes: the tiled ones in `area`, the one with the whole screen in `whole`, and the
    /// floating ones last, since they are above the others.
    pub fn all_places(&self, whole: Rect, area: Rect, gap: i32) -> Vec<(Id, Rect)> {
        let mut places = self.places(area, gap);
        places.extend(&self.floating);
        if let Some((_, place)) = places.iter_mut().find(|(id, _)| Some(*id) == self.fullscreen) {
            *place = whole;
        }
        places
    }

    /// The window to go to from the one in use; None at the edge, where the next screen's turn comes. In the monocle
    /// layout left and up go to the one before, right and down to the one after. From a floating window any direction
    /// leads back to the tiled one used last.
    pub fn toward(&self, dir: Dir, area: Rect, gap: i32) -> Option<Id> {
        let own = self.focused()?;
        if !self.tiled.contains(own) {
            return self.last_tiled();
        }
        if self.layout != Layout::Monocle {
            return beside(&self.places(area, gap), own, dir, &self.recent);
        }
        let order = self.tiled.windows();
        let at = order.iter().position(|id| *id == own)?;
        let next = if matches!(dir, Dir::Left | Dir::Up) { at.checked_sub(1)? } else { at + 1 };
        order.get(next).copied()
    }

    /// Has the window in use change places with the one in direction `dir`. False at the edge, and when it floats.
    pub fn shift(&mut self, dir: Dir, area: Rect, gap: i32) -> bool {
        let own = self.focused().filter(|own| self.tiled.contains(*own));
        let (Some(own), Some(other)) = (own, self.toward(dir, area, gap)) else { return false };
        self.tiled.swap(own, other);
        true
    }

    /// Gives the window in use a larger share along `axis` (with a negative `by` a smaller one). False when the layout
    /// has nothing to share that way.
    pub fn grow(&mut self, axis: Axis, by: f32, area: Rect, gap: i32) -> bool {
        let Some(own) = self.focused().filter(|own| self.tiled.contains(*own)) else { return false };
        match self.layout {
            Layout::Dwindle => self.tiled.resize(own, axis, by, area, gap),
            Layout::Master => {
                let order = self.tiled.windows();
                if axis == Axis::Down || order.len() < 2 {
                    return false;
                }
                let by = if order[0] == own { by } else { -by };
                self.master = (self.master + by).clamp(*RATIO.start(), *RATIO.end());
                true
            }
            Layout::Monocle => false,
        }
    }

    /// Turns the split the window in use is in. Only the dwindle layout has any.
    pub fn turn(&mut self, area: Rect, gap: i32) {
        if let Some(own) = self.focused().filter(|_| self.layout == Layout::Dwindle) {
            self.tiled.turn(own, area, gap);
        }
    }

    /// Takes in every window of `other`, whose screen is gone. The window in use here stays so.
    pub fn absorb(&mut self, other: Self, carry: impl Fn(Rect) -> Rect) {
        let (own, fullscreen) = (self.focused(), self.fullscreen);
        for id in other.recent.iter().rev() {
            self.open(*id, other.floats(*id).map(&carry));
        }
        self.minimised.extend(other.minimised.iter().map(|(id, float)| (*id, float.map(&carry))));
        if let Some(own) = own {
            self.focus(own);
            self.fullscreen = fullscreen;
        }
    }

    /// Changes the place of every floating window, minimised ones too.
    pub fn carry(&mut self, carry: impl Fn(Rect) -> Rect) {
        let minimised = self.minimised.iter_mut().filter_map(|(_, float)| float.as_mut());
        self.floating.iter_mut().map(|(_, place)| place).chain(minimised).for_each(|place| *place = carry(*place));
    }

    fn last_tiled(&self) -> Option<Id> {
        self.recent.iter().copied().find(|id| self.tiled.contains(*id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect::new(0, 0, 1600, 900);

    fn with(count: Id) -> Workspace {
        let mut workspace = Workspace::new("1", Layout::Dwindle, 0.55);
        (1..=count).for_each(|id| workspace.open(id, None));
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
        w.open(5, Some(Rect::new(9, 9, 300, 200)));
        assert_eq!(w.places(AREA, 8).len(), 2);
        assert_eq!(w.all_places(AREA, AREA, 8).last(), Some(&(5, Rect::new(9, 9, 300, 200))));
        assert_eq!(w.toward(Dir::Left, AREA, 8), Some(2), "back to the tiled ones");
        assert!(!w.shift(Dir::Left, AREA, 8));
        w.toggle_floating(5, AREA, 8);
        assert_eq!((w.places(AREA, 8).len(), w.floats(5)), (3, None));
        let tile = w.places(AREA, 8)[2].1;
        w.toggle_floating(5, AREA, 8);
        assert_eq!((w.places(AREA, 8).len(), w.focused(), w.floats(5)), (2, Some(5), Some(tile)));
    }

    #[test]
    fn a_shifted_window_stays_in_use_at_its_new_place() {
        let mut w = with(2);
        let right = w.places(AREA, 8)[1].1;
        assert!(w.shift(Dir::Left, AREA, 8) && !w.shift(Dir::Left, AREA, 8));
        assert_eq!(w.focused(), Some(2));
        assert_eq!(w.places(AREA, 8)[1], (1, right));
    }

    #[test]
    fn a_minimised_window_comes_back_as_it_was() {
        let place = Rect::new(9, 9, 300, 200);
        let mut w = with(2);
        w.open(3, Some(place));
        w.minimise(3);
        w.minimise(2);
        assert_eq!((w.places(AREA, 8), w.focused(), w.holds(3)), (vec![(1, AREA)], Some(1), true));
        w.open(3, None);
        w.open(2, None);
        assert_eq!((w.floats(3), w.floats(2), w.focused()), (Some(place), None, Some(2)));
        w.minimise(3);
        assert_eq!((w.close(3), w.holds(3)), (Some(place), false));
    }

    #[test]
    fn the_window_in_use_is_never_behind_the_one_with_the_whole_screen() {
        let (whole, mut w) = (Rect::new(-8, -8, 1616, 916), with(3));
        let place = |w: &Workspace, id| w.all_places(whole, AREA, 8).into_iter().find(|(other, _)| *other == id);
        let tile = place(&w, 3);
        w.toggle_fullscreen(3);
        assert_eq!(place(&w, 3), Some((3, whole)));
        w.open(4, Some(Rect::new(0, 0, 10, 10)));
        assert_eq!(w.fullscreen(), Some(3), "one that floats is above it");
        w.focus(1);
        assert_eq!((w.fullscreen(), place(&w, 3)), (None, tile));
        w.toggle_fullscreen(1);
        w.close(1);
        assert_eq!(w.fullscreen(), None);

        w.focus(2);
        w.toggle_fullscreen(2);
        w.focus(4);
        w.absorb(with(1), |place| place);
        assert_eq!((w.focused(), w.fullscreen()), (Some(4), Some(2)), "windows from a screen that is gone wait behind");
        w.close(4);
        assert_eq!((w.focused(), w.fullscreen()), (Some(1), None));
    }

    #[test]
    fn monocle_goes_through_its_windows_and_master_shares_the_width() {
        let mut w = with(3);
        w.layout = Layout::Monocle;
        assert_eq!((w.toward(Dir::Right, AREA, 8), w.toward(Dir::Left, AREA, 8)), (None, Some(2)));
        assert!(!w.grow(Axis::Across, 0.1, AREA, 8));
        w.layout = Layout::Master;
        assert!(w.grow(Axis::Across, 0.1, AREA, 8) && !w.grow(Axis::Down, 0.1, AREA, 8));
        assert!((w.master - 0.45).abs() < 0.001, "the stack got wider: {}", w.master);
    }
}
