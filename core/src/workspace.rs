//! A workspace: the windows on it, how they are laid out, and which was used last.

use mochi_core::geometry::Rect;
use mochi_core::snap::Dir;

use crate::Id;
use crate::layout::{Layout, MASTERS, Master, Room, Strip, beside, centred};
use crate::tree::{Axis, RATIO, Tree};

/// How much of the screen a window gets at most, each way, when it is taken out of its tile.
const LOOSE: f32 = 0.6;

#[derive(Clone, Debug, PartialEq)]
pub struct Workspace {
    pub name: String,
    pub layout: Layout,
    pub master: Master,
    pub strip: Strip,
    /// It is there also without a window.
    pub kept: bool,
    /// The screen its settings want was not there yet; it goes there as soon as it is.
    pub waits: bool,
    /// It drops in over the one shown, and is smaller than the screen for that.
    pub scratch: bool,
    /// Has one window of each group, the one whose tab is shown.
    pub(crate) tiled: Tree,
    /// Windows that share a tile, in the order of their tabs. A window alone can be one: what opens beside it joins it.
    pub(crate) groups: Vec<Vec<Id>>,
    /// Windows that keep the place their user gave them, above the tiled ones.
    pub(crate) floating: Vec<(Id, Rect)>,
    /// Minimised windows, with their place if they float when they come back.
    pub(crate) minimised: Vec<(Id, Option<Rect>)>,
    /// The window that has the whole screen; its tile is kept for it.
    pub(crate) fullscreen: Option<Id>,
    /// Every window in sight by last use, the one in use first.
    pub(crate) recent: Vec<Id>,
    /// Set while its own screen is not there.
    pub(crate) away: Option<Away>,
}

/// What a workspace needs to go back to its own screen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Away {
    /// That screen's key.
    pub(crate) screen: String,
    /// Its floating windows: where each was there, and where it was put on the other screen.
    pub(crate) floats: Vec<(Id, Rect, Rect)>,
}

impl Workspace {
    pub fn new(name: impl Into<String>, layout: Layout, master: Master, strip: Strip) -> Self {
        Self {
            name: name.into(),
            layout,
            master,
            strip,
            kept: false,
            waits: false,
            scratch: false,
            tiled: Tree::default(),
            groups: Vec::new(),
            floating: Vec::new(),
            minimised: Vec::new(),
            fullscreen: None,
            recent: Vec::new(),
            away: None,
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

    /// Every window known here, the minimised ones last.
    pub fn all(&self) -> impl Iterator<Item = Id> + '_ {
        self.recent.iter().copied().chain(self.minimised.iter().map(|(id, _)| *id))
    }

    /// Whether the window floats, or will once it is no longer minimised.
    pub fn is_floating(&self, id: Id) -> bool {
        self.floats(id).is_some() || self.minimised.iter().any(|(other, float)| *other == id && float.is_some())
    }

    /// Whether it has no window, minimised ones counted.
    pub fn is_empty(&self) -> bool {
        self.recent.is_empty() && self.minimised.is_empty()
    }

    /// Whether it is gone as soon as nobody looks at it.
    pub fn is_spare(&self) -> bool {
        self.is_empty() && !self.kept
    }

    pub fn is_minimised(&self, id: Id) -> bool {
        self.minimised.iter().any(|(other, _)| *other == id)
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
        self.untile(id);
        self.floating.retain(|(other, _)| *other != id);
        self.minimised.retain(|(other, _)| *other != id);
        self.recent.retain(|other| *other != id);
        self.fullscreen = self.fullscreen.filter(|other| *other != id);
        self.keep_in_sight();
        float
    }

    /// Takes a window out of its tile. The next one of its group has that then, or the one before.
    fn untile(&mut self, id: Id) {
        let mut heir = None;
        if let Some(nth) = self.groups.iter().position(|group| group.contains(&id)) {
            let group = &mut self.groups[nth];
            let at = group.iter().position(|other| *other == id).unwrap_or_default();
            group.remove(at);
            heir = group.get(at).or(group.last()).copied();
            if group.len() < 2 {
                // The last one left needs no tabs.
                self.groups.remove(nth);
            }
        }
        match heir {
            Some(heir) if self.tiled.contains(id) => self.replace(id, heir),
            Some(_) => {}
            None => {
                if self.tiled.windows().iter().take(self.strip.start).any(|other| *other == id) {
                    // The columns in view stay there.
                    self.strip.start -= 1;
                }
                self.tiled.remove(id);
                self.strip.widths.retain(|(other, _)| *other != id);
            }
        }
    }

    fn replace(&mut self, old: Id, new: Id) {
        self.tiled.replace(old, new);
        self.strip.replace(old, new);
    }

    /// The windows that share the tile of this one, in the order of their tabs, itself among them.
    pub fn group_of(&self, id: Id) -> Option<&[Id]> {
        self.groups.iter().find(|group| group.contains(&id)).map(Vec::as_slice)
    }

    /// Makes the tiled window in use a group, which what opens next joins. Of a group already, its windows get tiles of their own beside
    /// each other: returns those others.
    pub fn toggle_group(&mut self) -> Vec<Id> {
        let Some(own) = self.focused().filter(|own| self.tiled.contains(*own)) else { return Vec::new() };
        let Some(at) = self.groups.iter().position(|group| group.contains(&own)) else {
            self.groups.push(vec![own]);
            return Vec::new();
        };
        let group = self.groups.remove(at);
        let mut last = own;
        let others: Vec<Id> = group.into_iter().filter(|id| *id != own).collect();
        for id in &others {
            self.tiled.insert(*id, Some(last));
            last = *id;
        }
        self.keep_in_sight();
        others
    }

    /// Has a tiled window share the tile of another one, after the tab shown there.
    pub fn join(&mut self, id: Id, other: Id) {
        if id == other || !self.tiled.contains(id) || !self.tiled.contains(other) {
            return;
        }
        self.untile(id);
        if self.group_of(other).is_none() {
            self.groups.push(vec![other]);
        }
        if let Some(group) = self.groups.iter_mut().find(|group| group.contains(&other)) {
            let at = group.iter().position(|one| *one == other).unwrap_or_default();
            group.insert(at + 1, id);
        }
        self.keep_in_sight();
    }

    /// Has a window leave its group for a tile beside it. False when it shares with none.
    pub fn leave_group(&mut self, id: Id) -> bool {
        let Some(group) = self.group_of(id).filter(|group| group.len() > 1).map(<[Id]>::to_vec) else { return false };
        self.untile(id);
        let heir = group.into_iter().find(|other| self.tiled.contains(*other));
        self.tiled.insert(id, heir);
        self.keep_in_sight();
        true
    }

    /// Shows the next tab of the group in use, or the one before, round and round. False when there is no other.
    pub fn next_tab(&mut self, forward: bool) -> bool {
        let Some(own) = self.focused() else { return false };
        let Some(group) = self.group_of(own).filter(|group| group.len() > 1) else { return false };
        let at = group.iter().position(|id| *id == own).unwrap_or_default();
        let next = group[(at + if forward { 1 } else { group.len() - 1 }) % group.len()];
        self.focus(next);
        true
    }

    /// Takes a window that was minimised out of the layout, but remembers it for `open`.
    pub fn minimise(&mut self, id: Id) {
        if self.recent.contains(&id) {
            let float = self.close(id);
            self.minimised.push((id, float));
        }
    }

    /// Has the window in use, and the one with the whole screen, be those of before another one opened.
    pub(crate) fn go_on_with(&mut self, (used, fullscreen): (Option<Id>, Option<Id>)) {
        if let Some(used) = used {
            self.focus(used);
            self.fullscreen = fullscreen;
            self.keep_in_sight();
        }
    }

    /// Notes that `id` is in use. Windows that are not in sight here change nothing.
    pub fn focus(&mut self, id: Id) {
        if let Some(at) = self.recent.iter().position(|other| *other == id) {
            self.recent[..=at].rotate_right(1);
            self.keep_in_sight();
        }
    }

    /// Has the scrolling layout come to the tiled window used last. And a tiled window in use would be behind another one that has the whole
    /// screen, so that one gives it up.
    pub(crate) fn keep_in_sight(&mut self) {
        let behind =
            self.focused().filter(|own| !self.tiled.contains(*own)).and_then(|own| Some((self.group_of(own)?, own)));
        let shown = behind.and_then(|(group, own)| Some((*group.iter().find(|id| self.tiled.contains(**id))?, own)));
        if let Some((shown, own)) = shown {
            self.replace(shown, own);
        }
        let hidden = |other: &Id| self.focused().is_some_and(|own| own != *other && self.tiled.contains(own));
        self.fullscreen = self.fullscreen.filter(|other| !hidden(other));
        self.strip.follow(&self.tiled.windows(), self.last_tiled());
    }

    /// Whether every tiled window gets the size it needs.
    pub fn fits(&self, room: &Room) -> bool {
        are_large_enough(&self.tiles(room), room)
    }

    /// Has the splits of the dwindle layout that went against their shape for want of room go by it again, now that there may be more.
    pub fn loosen(&mut self, room: &Room) {
        self.tiled.loosen(|tree| are_large_enough(&tree.places(room), room));
    }

    /// Puts a tiled window beside another one, the one with the largest tile first, so that all fit. Where no split fits that goes by its
    /// shape, one goes the other way, beside the tile in use if it can be. False, and as it was, when there is no such place.
    pub fn find_room(&mut self, id: Id, room: &Room) -> bool {
        let before = self.tiled.clone();
        self.tiled.remove(id);
        let mut others = self.tiles(room);
        others.sort_by_key(|(_, place)| -i64::from(place.width) * i64::from(place.height));
        for (other, _) in &others {
            self.tiled.insert(id, Some(*other));
            if self.fits(room) {
                return true;
            }
            self.tiled.remove(id);
        }
        // Only that layout goes by the tree's splits.
        if self.layout == Layout::Dwindle {
            let used = self.last_tiled();
            others.sort_by_key(|(other, _)| Some(*other) != used);
            for (other, place) in others {
                let shape = if place.width >= place.height { Axis::Across } else { Axis::Down };
                for axis in [shape.other(), shape] {
                    self.tiled.insert_tight(id, other, axis);
                    if self.fits(room) {
                        return true;
                    }
                    self.tiled.remove(id);
                }
            }
        }
        self.tiled = before;
        false
    }

    /// Takes a window out of its tile, or puts it back into one. It floats in the middle, no larger than `LOOSE` of the screen: where its
    /// tile was, nobody could tell that anything happened.
    pub fn toggle_floating(&mut self, id: Id, room: &Room) {
        if let Some((_, tile)) = self.places(room).into_iter().find(|(other, _)| *other == id) {
            let least = room.least(id);
            let most = |space: i32| (space as f32 * LOOSE) as i32;
            let size = (
                tile.width.min(most(room.area.width)).max(least.0),
                tile.height.min(most(room.area.height)).max(least.1),
            );
            self.untile(id);
            self.floating.push((id, centred(size, room.area, room.area)));
        } else if self.floats(id).is_some() {
            self.floating.retain(|(other, _)| *other != id);
            self.tiled.insert(id, self.last_tiled());
        }
        self.keep_in_sight();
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
        if self.tiled.contains(id) || self.group_of(id).is_some() {
            self.untile(id);
            self.floating.push((id, place));
            self.keep_in_sight();
        }
        self.moved(id, place);
    }

    /// Notes where a floating window is now. False for others, whose place is not theirs to choose.
    pub fn moved(&mut self, id: Id, place: Rect) -> bool {
        let Some((_, old)) = self.floating.iter_mut().find(|(other, _)| *other == id) else { return false };
        *old = place;
        true
    }

    /// Where the tiled windows go, pixels: those of a group under its tabs.
    pub fn places(&self, room: &Room) -> Vec<(Id, Rect)> {
        let mut places = self.tiles(room);
        for (_, place) in places.iter_mut().filter(|(id, _)| self.group_of(*id).is_some()) {
            let tabs = room.tabs.min(place.height - 1);
            *place = Rect { y: place.y + tabs, height: place.height - tabs, ..*place };
        }
        places
    }

    /// The tiles, with the tabs of groups.
    pub fn tiles(&self, room: &Room) -> Vec<(Id, Rect)> {
        self.layout.places(&self.tiled, room, &self.master, &self.strip)
    }

    /// Where every window in sight goes: the tiled ones in `room`, the one with the whole screen in `whole`, and the
    /// floating ones last, since they are above the others.
    pub fn all_places(&self, whole: Rect, room: &Room) -> Vec<(Id, Rect)> {
        let mut places = self.places(room);
        places.extend(&self.floating);
        if let Some((_, place)) = places.iter_mut().find(|(id, _)| Some(*id) == self.fullscreen) {
            *place = whole;
        }
        places
    }

    /// The window to go to from the one in use; None at the edge, where the next screen's turn comes. In the monocle
    /// layout left and up go to the one before, right and down to the one after. From a floating window any direction
    /// leads back to the tiled one used last.
    pub fn toward(&self, dir: Dir, room: &Room) -> Option<Id> {
        let own = self.focused()?;
        if !self.tiled.contains(own) {
            return self.last_tiled();
        }
        match self.layout {
            Layout::Monocle => {}
            // The next column may be out of view. There is nothing above or below.
            Layout::Scrolling if matches!(dir, Dir::Left | Dir::Right) => {}
            _ => return beside(&self.tiles(room), own, dir, &self.recent),
        }
        let order = self.tiled.windows();
        let at = order.iter().position(|id| *id == own)?;
        let next = if matches!(dir, Dir::Left | Dir::Up) { at.checked_sub(1)? } else { at + 1 };
        order.get(next).copied()
    }

    /// The next floating window from the one in use, the one that floated last first, and after them the tiled one used last. None
    /// when there is no other.
    pub fn next_floating(&self) -> Option<Id> {
        let own = self.focused()?;
        let at = self.floating.iter().position(|(id, _)| *id == own).unwrap_or(self.floating.len());
        let last = self.floating.last().map(|(id, _)| *id);
        let next = if at > 0 { Some(self.floating[at - 1].0) } else { self.last_tiled().or(last) };
        next.filter(|next| *next != own)
    }

    /// Has the window in use change places with the one in direction `dir`. False at the edge, and when it floats.
    pub fn shift(&mut self, dir: Dir, room: &Room) -> bool {
        let own = self.focused().filter(|own| self.tiled.contains(*own));
        let (Some(own), Some(other)) = (own, self.toward(dir, room)) else { return false };
        self.tiled.swap(own, other);
        self.keep_in_sight();
        true
    }

    /// Gives the window in use a larger share along `axis` (with a negative `by` a smaller one). False when the layout
    /// has nothing to share that way.
    pub fn grow(&mut self, axis: Axis, by: f32, room: &Room) -> bool {
        let Some(own) = self.focused().filter(|own| self.tiled.contains(*own)) else { return false };
        match self.layout {
            Layout::Dwindle => self.tiled.resize(own, axis, by, room),
            Layout::Master => {
                let order = self.tiled.windows();
                let free = self.master.free(order.len(), room).filter(|_| axis == self.master.side.axis());
                let Some(free) = free else { return false };
                let is_large = order[..self.master.count].contains(&own);
                // From what it is, not from what was asked for, as in the tree.
                self.set_share(self.true_share(free, room) + if is_large { by } else { -by }, room);
                true
            }
            Layout::Scrolling => axis == Axis::Across && self.strip.grow(own, by, &self.tiled.windows(), room),
            Layout::Monocle => false,
        }
    }

    /// The share of the large windows as it is: the others may need more room than was left to them.
    fn true_share(&self, free: f32, room: &Room) -> f32 {
        let Master { share, side, .. } = self.master;
        let place = self.tiles(room)[0].1;
        let size = if side.axis() == Axis::Across { place.width } else { place.height };
        if (size as f32 - share * free).abs() > 1.0 { size as f32 / free } else { share }
    }

    fn set_share(&mut self, share: f32, room: &Room) {
        self.master.share = share.clamp(*RATIO.start(), *RATIO.end());
        if let Some(free) = self.master.free(self.tiled.windows().len(), room) {
            self.master.share = self.true_share(free, room);
        }
    }

    /// Has one more window be a large one, or one less. False when nothing would change.
    pub fn change_masters(&mut self, more: bool) -> bool {
        let count = self.tiled.windows().len();
        // More than there are would have to be taken back one by one, to no effect.
        let is = self.master.count.min(count.max(1));
        let new = if more { is + 1 } else { is - 1 };
        let may = self.layout == Layout::Master && (1..=count.min(MASTERS)).contains(&new);
        if may {
            self.master.count = new;
        }
        may
    }

    /// Shows one more column of the scrolling layout, or one less. False when nothing would change.
    pub fn change_columns(&mut self, more: bool) -> bool {
        let count = self.tiled.windows().len();
        let is = self.strip.columns.min(count.max(1));
        let new = if more { is + 1 } else { is - 1 };
        let may = self.layout == Layout::Scrolling && (1..=count.min(MASTERS)).contains(&new);
        if may {
            self.strip.columns = new;
            self.keep_in_sight();
        }
        may
    }

    /// The tiled windows that the scrolling layout has no place for now, and those behind another tab.
    pub fn out_of_view(&self, room: &Room) -> Vec<Id> {
        let seen = if self.layout == Layout::Scrolling { self.tiles(room) } else { Vec::new() };
        let mut tiled = self.tiled.windows();
        let behind = self.groups.iter().flatten().copied().filter(|id| !tiled.contains(id)).collect::<Vec<_>>();
        tiled.retain(|id| self.layout == Layout::Scrolling && !seen.iter().any(|(other, _)| other == id));
        tiled.extend(behind);
        tiled
    }

    /// Has the edge of a tiled window on that side be at `at`, pixels, as far as the others can get smaller. False when nothing
    /// is beyond that edge to share with.
    pub fn set_edge(&mut self, id: Id, side: Dir, at: i32, room: &Room) -> bool {
        // The tabs above it go along.
        let at = if side == Dir::Up && self.group_of(id).is_some() { at - room.tabs } else { at };
        match self.layout {
            Layout::Dwindle => self.tiled.set_edge(id, side, at, room),
            Layout::Master => {
                let order = self.tiled.windows();
                let nth = order.iter().position(|other| *other == id);
                let share = nth.and_then(|nth| self.master.share_at(nth, order.len(), side, at, room));
                share.inspect(|share| self.set_share(*share, room)).is_some()
            }
            Layout::Scrolling => self.strip.set_edge(id, side, at, &self.tiled.windows(), room),
            Layout::Monocle => false,
        }
    }

    /// Puts a tiled window on a place that another one has: in its middle they change places, and at one of its sides, which only
    /// the dwindle layout has, it gets that half. On the tabs of a group it joins that. False when there is no other, or no room.
    pub fn drop_at(&mut self, id: Id, (x, y): (i32, i32), room: &Room) -> bool {
        let places = self.tiles(room);
        let under = |place: &Rect| place.overlaps(&Rect::new(x, y, 1, 1));
        // In the monocle layout all are there.
        let other = places.iter().find(|(other, place)| *other != id && under(place));
        let on_own = places.iter().any(|(own, place)| *own == id && under(place));
        let Some((other, place)) = other.filter(|_| self.tiled.contains(id) && !on_own) else { return false };
        if y < place.y + room.tabs && self.group_of(*other).is_some() {
            self.join(id, *other);
            return true;
        }
        if self.layout != Layout::Dwindle || side_of(*place, (x, y)).is_none() {
            self.tiled.swap(id, *other);
            self.keep_in_sight();
            return true;
        }
        self.put_beside(id, *other, *place, (x, y), room)
    }

    /// Gives a tiled window the half of another one's tile, which is at `place`, that the point is in. False when there is no room for
    /// both, or the layout has no halves.
    pub fn put_beside(&mut self, id: Id, other: Id, place: Rect, at: (i32, i32), room: &Room) -> bool {
        let side = side_of(place, at).filter(|_| self.layout == Layout::Dwindle);
        side.is_some_and(|side| self.put_at(id, other, side, room))
    }

    /// Puts a tiled window at that side of another one. False when there is no room for both, or the layout has no such place.
    pub fn put_at(&mut self, id: Id, other: Id, side: Dir, room: &Room) -> bool {
        if !self.layout.sides().contains(&side) {
            return false;
        }
        let before = self.tiled.clone();
        self.tiled.put_beside(id, other, side);
        let fits = self.fits(room);
        if !fits {
            self.tiled = before;
        }
        self.keep_in_sight();
        fits
    }

    /// Turns the split the window in use is in. False when it is in none: only the dwindle layout has any.
    pub fn turn(&mut self, room: &Room) -> bool {
        let own = self.focused().filter(|own| self.layout == Layout::Dwindle && self.tiled.contains(*own));
        let Some(own) = own.filter(|_| self.tiled.windows().len() > 1) else { return false };
        self.tiled.turn(own, room);
        true
    }

    /// Changes the place of every floating window, minimised ones too.
    pub fn carry(&mut self, carry: impl Fn(Rect) -> Rect) {
        for (id, place) in floating(&mut self.floating, &mut self.minimised) {
            let old = std::mem::replace(place, carry(*place));
            let new = *place;
            let put = self.away.iter_mut().flat_map(|away| &mut away.floats);
            put.filter(|(other, _, put)| *other == id && *put == old).for_each(|(.., put)| *put = new);
        }
    }

    /// The screen it is to go back to, by its key.
    pub fn home(&self) -> Option<&str> {
        self.away.as_ref().map(|away| away.screen.as_str())
    }

    /// Its screen `key` is gone: goes to another one, and remembers what it was like.
    pub fn leave(&mut self, key: &str, carry: impl Fn(Rect) -> Rect) {
        if self.away.is_none() {
            let floats =
                floating(&mut self.floating, &mut self.minimised).map(|(id, place)| (id, *place, *place)).collect();
            self.away = Some(Away { screen: key.into(), floats });
        }
        self.carry(carry);
    }

    /// Goes back to its screen. Floating windows that nobody moved meanwhile are where they were there.
    pub fn go_home(&mut self, carry: impl Fn(Rect) -> Rect) {
        let floats = self.away.take().map(|away| away.floats).unwrap_or_default();
        for (id, place) in floating(&mut self.floating, &mut self.minimised) {
            let was = floats.iter().find(|(other, _, put)| *other == id && put == place);
            *place = was.map_or_else(|| carry(*place), |(_, was, _)| *was);
        }
    }

    /// The user wants it where it is now.
    pub fn stay(&mut self) {
        self.away = None;
        self.waits = false;
    }

    pub(crate) fn last_tiled(&self) -> Option<Id> {
        self.recent.iter().copied().find(|id| self.tiled.contains(*id))
    }
}

fn are_large_enough(tiles: &[(Id, Rect)], room: &Room) -> bool {
    tiles.iter().all(|(id, place)| {
        let (width, height) = room.least(*id);
        place.width >= width && place.height >= height
    })
}

/// The side of `place` that a point in it is at; None in its middle.
fn side_of(place: Rect, (x, y): (i32, i32)) -> Option<Dir> {
    const NEAR: f32 = 0.25;
    let (across, down) =
        ((x - place.x) as f32 / place.width.max(1) as f32, (y - place.y) as f32 / place.height.max(1) as f32);
    let sides = [(across, Dir::Left), (1.0 - across, Dir::Right), (down, Dir::Up), (1.0 - down, Dir::Down)];
    let nearest = sides.into_iter().min_by(|a, b| a.0.total_cmp(&b.0));
    nearest.filter(|(away, _)| *away < NEAR).map(|(_, side)| side)
}

/// Every window that floats, or will when it is not minimised any more, and its place.
fn floating<'a>(
    floating: &'a mut [(Id, Rect)],
    minimised: &'a mut [(Id, Option<Rect>)],
) -> impl Iterator<Item = (Id, &'a mut Rect)> {
    let minimised = minimised.iter_mut().filter_map(|(id, float)| Some((*id, float.as_mut()?)));
    floating.iter_mut().map(|(id, place)| (*id, place)).chain(minimised)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{Side, Smallest};

    const AREA: Rect = Rect::new(0, 0, 1600, 900);

    fn room(smallest: &Smallest) -> Room<'_> {
        Room { area: AREA, alone: None, tabs: 30, gap: 8, floor: (0, 0), smallest }
    }

    fn with(count: Id) -> Workspace {
        let mut workspace = Workspace::new("1", Layout::Dwindle, Master::default(), Strip::default());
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
        assert_eq!((w.focused(), w.places(&room(&Smallest::new()))), (None, vec![]));
    }

    #[test]
    fn a_floating_window_takes_no_room_and_comes_back() {
        let mut w = with(2);
        w.open(5, Some(Rect::new(9, 9, 300, 200)));
        assert_eq!(w.places(&room(&Smallest::new())).len(), 2);
        assert_eq!(w.all_places(AREA, &room(&Smallest::new())).last(), Some(&(5, Rect::new(9, 9, 300, 200))));
        assert_eq!(w.toward(Dir::Left, &room(&Smallest::new())), Some(2), "back to the tiled ones");
        assert!(!w.shift(Dir::Left, &room(&Smallest::new())));
        w.toggle_floating(5, &room(&Smallest::new()));
        assert_eq!((w.places(&room(&Smallest::new())).len(), w.floats(5)), (3, None));
        w.toggle_floating(5, &room(&Smallest::new()));
        assert_eq!((w.places(&room(&Smallest::new())).len(), w.focused()), (2, Some(5)));
    }

    #[test]
    fn a_window_that_starts_to_float_is_seen_to() {
        let floats = |count: Id, smallest: Smallest| {
            let mut w = with(count);
            w.toggle_floating(count, &room(&smallest));
            w.floats(count).unwrap()
        };
        assert_eq!(floats(1, Smallest::new()), Rect::new(320, 180, 960, 540), "smaller than the whole screen");
        // Its tile was 796 by 446, at the lower right.
        assert_eq!(floats(3, Smallest::new()), Rect::new(402, 227, 796, 446), "a small one keeps its size");
        assert_eq!(floats(1, Smallest::from([(1, (1200, 300))])), Rect::new(200, 180, 1200, 540), "what it needs");
    }

    #[test]
    fn a_shifted_window_stays_in_use_at_its_new_place() {
        let mut w = with(2);
        let right = w.places(&room(&Smallest::new()))[1].1;
        assert!(w.shift(Dir::Left, &room(&Smallest::new())) && !w.shift(Dir::Left, &room(&Smallest::new())));
        assert_eq!(w.focused(), Some(2));
        assert_eq!(w.places(&room(&Smallest::new()))[1], (1, right));
    }

    #[test]
    fn a_minimised_window_comes_back_as_it_was() {
        let place = Rect::new(9, 9, 300, 200);
        let mut w = with(2);
        w.open(3, Some(place));
        w.minimise(3);
        w.minimise(2);
        assert_eq!((w.places(&room(&Smallest::new())), w.focused(), w.holds(3)), (vec![(1, AREA)], Some(1), true));
        w.open(3, None);
        w.open(2, None);
        assert_eq!((w.floats(3), w.floats(2), w.focused()), (Some(place), None, Some(2)));
        w.minimise(3);
        assert_eq!((w.close(3), w.holds(3)), (Some(place), false));
    }

    #[test]
    fn the_window_in_use_is_never_behind_the_one_with_the_whole_screen() {
        let (whole, mut w) = (Rect::new(-8, -8, 1616, 916), with(3));
        let place = |w: &Workspace, id| {
            w.all_places(whole, &room(&Smallest::new())).into_iter().find(|(other, _)| *other == id)
        };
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
        w.close(4);
        assert_eq!((w.focused(), w.fullscreen()), (Some(2), Some(2)));
    }

    #[test]
    fn monocle_goes_through_its_windows_and_master_shares_the_width() {
        let mut w = with(3);
        w.layout = Layout::Monocle;
        assert_eq!(
            (w.toward(Dir::Right, &room(&Smallest::new())), w.toward(Dir::Left, &room(&Smallest::new()))),
            (None, Some(2))
        );
        assert!(!w.grow(Axis::Across, 0.1, &room(&Smallest::new())));
        w.layout = Layout::Master;
        assert!(
            w.grow(Axis::Across, 0.1, &room(&Smallest::new())) && !w.grow(Axis::Down, 0.1, &room(&Smallest::new()))
        );
        assert!((w.master.share - 0.45).abs() < 0.001, "the stack got wider: {:?}", w.master);
        w.master.side = Side::Top;
        assert!(
            w.grow(Axis::Down, 0.1, &room(&Smallest::new())) && !w.grow(Axis::Across, 0.1, &room(&Smallest::new()))
        );
        assert!((w.master.share - 0.35).abs() < 0.001, "the stack got taller: {:?}", w.master);
        assert!(w.change_masters(true) && w.change_masters(true) && !w.change_masters(true), "there are three");
        assert!(!w.grow(Axis::Down, 0.1, &room(&Smallest::new())), "all are large");
        w.close(3);
        assert!(w.change_masters(false) && !w.change_masters(false), "of two windows only one can be less");
        w.layout = Layout::Dwindle;
        assert!(!w.change_masters(true));
    }

    #[test]
    fn a_group_shares_one_tile() {
        let none = Smallest::new();
        let room = room(&none);
        let mut w = with(3);
        let place =
            |w: &Workspace, id| w.places(&room).into_iter().find(|(other, _)| *other == id).map(|(_, place)| place);
        let two = place(&w, 2).unwrap();
        w.focus(2);
        assert!(w.toggle_group().is_empty());
        let under = Rect { y: two.y + 30, height: two.height - 30, ..two };
        assert_eq!((place(&w, 2), place(&w, 3)), (Some(under), place(&with(3), 3)), "only its own is lower");
        w.focus(3);
        w.join(3, 2);
        let shared = place(&w, 3).unwrap();
        assert_eq!((w.group_of(3), place(&w, 2), w.out_of_view(&room)), (Some(&[2, 3][..]), None, vec![2]));
        assert!(shared.height > under.height, "the tile it had is gone");
        assert!(w.next_tab(true) && w.focused() == Some(2) && place(&w, 2) == Some(shared) && place(&w, 3).is_none());
        assert_eq!(w.toward(Dir::Left, &room), Some(1));
        assert!(w.shift(Dir::Left, &room) && place(&w, 2).unwrap().x == 0, "it moves as one");

        w.open(4, None);
        w.join(4, 2);
        assert_eq!((w.group_of(4), w.focused()), (Some(&[2, 4, 3][..]), Some(4)));
        w.close(4);
        assert_eq!((w.focused(), w.group_of(2)), (Some(2), Some(&[2, 3][..])), "back to the one used before");
        w.toggle_floating(2, &room);
        assert_eq!(
            (w.group_of(3), place(&w, 3).map(|r| (r.x, r.y))),
            (None, Some((0, 0))),
            "one that is left needs no tabs"
        );
        w.toggle_floating(2, &room);
        w.focus(3);
        w.toggle_group();
        w.focus(2);
        w.join(2, 1);
        assert!(w.leave_group(2) && w.group_of(3) == Some(&[3]), "the group of another one stays");
        w.focus(3);
        w.toggle_group();
        w.focus(2);
        w.join(2, 1);
        assert!(w.leave_group(2) && !w.leave_group(2) && w.places(&room).len() == 3);
        w.join(2, 1);
        assert_eq!((w.toggle_group(), w.places(&room).len(), w.groups.len()), (vec![1], 3, 0));
    }

    #[test]
    fn scrolling_goes_through_columns_that_are_out_of_view() {
        let none = Smallest::new();
        let room = room(&none);
        let mut w = with(5);
        w.layout = Layout::Scrolling;
        let seen = |w: &Workspace| w.places(&room).iter().map(|(id, _)| *id).collect::<Vec<_>>();
        assert_eq!((seen(&w), w.out_of_view(&room)), (vec![4, 5], vec![1, 2, 3]));
        assert_eq!((w.toward(Dir::Right, &room), w.toward(Dir::Up, &room)), (None, None), "the next screen's turn");
        for id in [4, 3, 2] {
            assert_eq!(w.toward(Dir::Left, &room), Some(id));
            w.focus(id);
        }
        assert_eq!(seen(&w), [2, 3]);
        assert!(w.shift(Dir::Left, &room) && seen(&w) == [2, 1], "it goes along with its window");
        assert!(w.change_columns(true) && seen(&w) == [2, 1, 3]);
        w.focus(5);
        assert_eq!(seen(&w), [3, 4, 5]);
        w.close(1);
        assert_eq!(seen(&w), [3, 4, 5], "one that closes out of view moves nothing");
        w.open(6, Some(Rect::new(0, 0, 300, 200)));
        w.toggle_floating(6, &room);
        assert_eq!(seen(&w), [4, 5, 6], "it opens beside the one used last");
        w.minimise(6);
        assert_eq!((seen(&w), w.focused()), (vec![3, 4, 5], Some(5)));
        assert!(w.fits(&room) && w.change_columns(false) && w.change_columns(false) && !w.change_columns(false));
        assert_eq!(w.places(&room), [(5, AREA)]);
    }

    #[test]
    fn a_window_without_room_goes_where_there_is_some() {
        let mut w = with(4);
        let smallest: Smallest = (1..=9).map(|id| (id, (390, 440))).collect();
        assert!(w.fits(&room(&smallest)), "{:?}", w.places(&room(&smallest)));
        w.open(5, None);
        assert!(!w.fits(&room(&smallest)) && w.find_room(5, &room(&smallest)));
        assert_eq!(w.places(&room(&smallest)).iter().map(|(id, _)| *id).collect::<Vec<_>>(), [1, 5, 2, 3, 4]);
        for id in 6..=8 {
            w.open(id, None);
            assert!(w.fits(&room(&smallest)) || w.find_room(id, &room(&smallest)), "four beside four fit, not {id}");
        }
        w.open(9, None);
        let before = w.clone();
        assert!(!w.find_room(9, &room(&smallest)));
        assert_eq!(w, before, "with no room anywhere it stays as it was");
    }
}
