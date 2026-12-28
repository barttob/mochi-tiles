//! The world: every screen, its workspaces, and every window once. Commands and news change it; where the windows go
//! follows from it, and nothing else decides that.

use std::collections::HashMap;

use mochi_core::geometry::Rect;
use mochi_core::snap::Dir;

use crate::Id;
use crate::config::{Anchor, Config, Gaps, LayoutConfig, Opening, Workspaces};
use crate::layout::{Layout, Master, Room, Side, Smallest, Strip, beside};
use crate::tree::Axis;
use crate::workspace::Workspace;

/// No tile gets smaller than this while there is room, DIPs: what is in it could hardly be used.
const FLOOR: (f32, f32) = (320.0, 200.0);
/// How much of the screen stays free on each side of a scratchpad.
/// The height of the tabs above a group, and what is free under them, DIPs.
const TABS: f32 = 28.0;
const UNDER_TABS: f32 = 4.0;
const AROUND: f32 = 0.1;

/// A screen as Windows describes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    /// Its device name, which is another screen's when they are plugged in again.
    pub name: String,
    /// What it is known by when it comes back.
    pub key: String,
    /// Where windows may be: without the taskbar and Mochi's Bar, pixels.
    pub work: Rect,
    /// 1.0 is 100%.
    pub scale: f32,
}

impl Screen {
    fn pixels(&self, dips: f32) -> i32 {
        (dips * self.scale).round() as i32
    }

    /// What there is for the tiled windows of a workspace.
    fn room<'a>(&self, of: &Workspace, gaps: Spaces, smallest: &'a Smallest) -> Room<'a> {
        let Rect { x, y, width, height } = self.work;
        let edge = |side: i32| self.pixels(gaps.outer).max(if of.scratch { (side as f32 * AROUND) as i32 } else { 0 });
        let (across, down) = (edge(width), edge(height));
        Room {
            area: Rect::new(x + across, y + down, width - 2 * across, height - 2 * down),
            // A scratchpad is smaller than the screen, and lies on others.
            alone: (!gaps.alone && !of.scratch).then_some(self.work),
            tabs: self.pixels(TABS + UNDER_TABS),
            gap: self.pixels(gaps.inner),
            floor: (self.pixels(FLOOR.0), self.pixels(FLOOR.1)),
            smallest,
        }
    }
}

/// A screen and its workspaces. Each has a name of its own in the whole world.
#[derive(Clone, Debug, PartialEq)]
pub struct Desk {
    pub screen: Screen,
    /// The one it shows, which may be empty.
    pub workspace: Workspace,
    /// The one that can be seen under that, while it shows a scratchpad.
    pub under: Option<Workspace>,
    /// The others. Only those that are kept can be empty.
    pub hidden: Vec<Workspace>,
}

impl Desk {
    fn all(&self) -> impl Iterator<Item = &Workspace> {
        self.in_sight().chain(&self.hidden)
    }

    fn all_mut(&mut self) -> impl Iterator<Item = &mut Workspace> {
        std::iter::once(&mut self.workspace).chain(&mut self.under).chain(&mut self.hidden)
    }

    /// The one it shows, and the one under it.
    pub fn in_sight(&self) -> impl Iterator<Item = &Workspace> {
        std::iter::once(&self.workspace).chain(&self.under)
    }

    /// Whether the window is on a workspace that is shown here, minimised or not.
    pub fn shows(&self, id: Id) -> bool {
        self.in_sight().any(|workspace| workspace.holds(id))
    }

    /// Hides the scratchpad again, if one is shown.
    fn uncover(&mut self) {
        if let Some(under) = self.under.take() {
            self.turn_to(under);
        }
    }

    /// Shows `next` instead of the one shown, which is gone when it is empty.
    fn turn_to(&mut self, next: Workspace) {
        let old = std::mem::replace(&mut self.workspace, next);
        if !old.is_spare() {
            self.hidden.push(old);
        }
    }
}

/// The tabs of a group that can be seen.
#[derive(Clone, Debug, PartialEq)]
pub struct Tabs {
    /// Above the window shown, pixels.
    pub place: Rect,
    /// Its screen's.
    pub scale: f32,
    pub windows: Vec<Id>,
    pub shown: Id,
}

/// A workspace as it would be seen, whether it is shown or not.
#[derive(Clone, Debug, PartialEq)]
pub struct Sight {
    /// As a command takes it, wherever its user is.
    pub name: String,
    /// The same as it is called on its screen.
    pub label: String,
    /// The number of its screen, from 1, and where windows may be there.
    pub screen: usize,
    pub work: Rect,
    pub in_use: bool,
    /// One of its windows asks for attention.
    pub urgent: bool,
    /// The windows that can be seen there, those in front last.
    pub windows: Vec<(Id, Rect)>,
}

/// Where a workspace is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spot {
    desk: usize,
    /// Its place among the one under it and the hidden ones; None for the one shown.
    hidden: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct World {
    /// Never empty. In the order of the screens' numbers: the main one, which is 1, first.
    pub(crate) desks: Vec<Desk>,
    /// The one in use.
    pub(crate) current: usize,
    /// The workspace shown before the last change.
    pub(crate) last: Option<String>,
    /// What each screen showed when one of them went away last, by its key.
    pub(crate) shown: HashMap<String, String>,
    pub(crate) layout: LayoutConfig,
    gaps: Gaps,
    /// What is different about some workspaces.
    pub(crate) own: Workspaces,
    smallest: Smallest,
    /// The names of those that are scratchpads from the start.
    scratchpads: Vec<String>,
    /// The windows whose programs ask for attention, the last one to ask last.
    urgent: Vec<Id>,
    /// Those that are on every workspace that is shown, as long as they float.
    pub(crate) pinned: Vec<Id>,
    /// Those that float only until there is room for them.
    waiting: Vec<Id>,
    /// The tile, and its side, where the next window opens.
    next: Option<(Id, Dir)>,
    /// Whether each screen is to have numbers of its own.
    separate: bool,
    /// Whether the names are for that already: `3` is of screen 1 then, and `2:3` of screen 2. `numbered` reads them.
    pub(crate) split: bool,
    /// The numbers of the screens by their keys, those that are there first and in their order. One that is gone keeps its number
    /// while a workspace waits for it.
    pub(crate) numbers: Vec<(String, usize)>,
}

impl World {
    /// The world on these screens, the main one first; None without any.
    pub fn new(screens: Vec<Screen>, config: &Config) -> Option<Self> {
        let mut world = Self::empty(config);
        world.set_screens(screens);
        (!world.desks.is_empty()).then_some(world)
    }

    /// Without any screen, which it has to be given before anything else.
    pub(crate) fn empty(config: &Config) -> Self {
        Self {
            desks: Vec::new(),
            current: 0,
            last: None,
            shown: HashMap::new(),
            layout: config.layout.clone(),
            gaps: config.gaps.clone(),
            own: config.workspaces.clone(),
            smallest: Smallest::new(),
            scratchpads: config.scratchpads(),
            urgent: Vec::new(),
            pinned: Vec::new(),
            waiting: Vec::new(),
            next: None,
            separate: config.numbers.separate,
            split: false,
            numbers: Vec::new(),
        }
    }

    /// Has the world, which is of an earlier start, know what became of its windows: None is gone, else whether it is
    /// minimised.
    pub fn keep(&mut self, now: impl Fn(Id) -> Option<bool>) {
        for id in self.all().collect::<Vec<_>>() {
            let Some(at) = self.spot_of(id) else { continue };
            match now(id) {
                None => self.close(id),
                Some(true) => self.minimise(id),
                Some(false) if self.is_minimised(id) => {
                    // The one in use stays in use.
                    let workspace = self.space(at).0;
                    let used = (workspace.focused(), workspace.fullscreen);
                    workspace.open(id, None);
                    workspace.go_on_with(used);
                }
                Some(false) => {}
            }
        }
    }

    /// Goes by other settings from now on. What differs from those before is for every workspace; a layout that the user
    /// chose for one stays while the settings' is the same.
    pub fn follow(&mut self, config: &Config) {
        let old = std::mem::replace(&mut self.layout, config.layout.clone());
        let own = std::mem::replace(&mut self.own, config.workspaces.clone());
        self.gaps = config.gaps.clone();
        self.scratchpads = config.scratchpads();
        self.separate = config.numbers.separate;
        for workspace in self.desks.iter_mut().flat_map(Desk::all_mut) {
            let name = workspace.name.as_str();
            let layout = first_layout(&self.own, &self.layout, name);
            if first_layout(&own, &old, name) != layout {
                workspace.layout = layout;
            }
            let screen = own_screen(&self.own, name);
            if own_screen(&own, name) != screen {
                workspace.waits = screen.is_some();
            }
            workspace.kept = is_kept(&self.own, name);
            let (was, master) = (first_master(&own, &old, name), first_master(&self.own, &self.layout, name));
            if was.share != master.share {
                workspace.master.share = master.share;
            }
            if was.count != master.count {
                workspace.master.count = master.count;
            }
            if was.side != master.side {
                workspace.master.side = master.side;
            }
            let columns = first_columns(&self.own, &self.layout, name);
            if first_columns(&own, &old, name) != columns {
                workspace.strip.columns = columns;
            }
        }
        // Those that belong to another screen now go there.
        self.set_screens(self.desks.iter().map(|desk| desk.screen.clone()).collect());
    }

    pub fn desks(&self) -> &[Desk] {
        &self.desks
    }

    /// The screen in use, also when it has no window.
    pub fn current(&self) -> &Desk {
        &self.desks[self.current]
    }

    /// The window in use; None when the screen in use is empty.
    pub fn focused(&self) -> Option<Id> {
        self.current().workspace.focused()
    }

    /// Every window known.
    pub fn all(&self) -> impl Iterator<Item = Id> + '_ {
        self.workspaces().flat_map(Workspace::all)
    }

    /// Whether the window is known: in sight, minimised, or on a hidden workspace.
    pub fn holds(&self, id: Id) -> bool {
        self.workspace_of(id).is_some()
    }

    /// Whether the window can be seen: it is on a workspace that is shown, not minimised, and not in a column out of view.
    pub fn in_sight(&self, id: Id) -> bool {
        self.desks.iter().flat_map(Desk::in_sight).any(|workspace| workspace.recent().contains(&id))
            && !self.is_out_of_view(id)
    }

    /// Whether the window is in a column of a shown workspace that is out of view.
    pub fn is_out_of_view(&self, id: Id) -> bool {
        self.out_of_view().any(|(other, _)| other == id)
    }

    fn out_of_view(&self) -> impl Iterator<Item = (Id, &str)> {
        let shown = self.desks.iter().flat_map(|desk| desk.in_sight().map(move |workspace| (&desk.screen, workspace)));
        shown.flat_map(|(screen, workspace)| {
            let gaps = gaps_of(&self.own, &self.gaps, &workspace.name);
            let out = workspace.out_of_view(&screen.room(workspace, gaps, &self.smallest));
            out.into_iter().map(|id| (id, workspace.name.as_str()))
        })
    }

    pub fn is_minimised(&self, id: Id) -> bool {
        self.workspaces().any(|workspace| workspace.is_minimised(id))
    }

    pub fn is_floating(&self, id: Id) -> bool {
        self.workspaces().any(|workspace| workspace.floats(id).is_some())
    }

    pub fn is_fullscreen(&self, id: Id) -> bool {
        self.workspaces().any(|workspace| workspace.fullscreen() == Some(id))
    }

    /// The workspace that has the window, shown or not.
    pub fn workspace_of(&self, id: Id) -> Option<&Workspace> {
        self.workspaces().find(|workspace| workspace.holds(id))
    }

    /// The windows to be hidden, with their workspace or in a column out of view, and the name of their workspace. Not the minimised ones, which
    /// are out of sight already.
    pub fn hidden(&self) -> impl Iterator<Item = (Id, &str)> {
        let hidden = self.desks.iter().flat_map(|desk| &desk.hidden);
        let hidden = hidden.flat_map(|workspace| workspace.recent().iter().map(|id| (*id, workspace.name.as_str())));
        hidden.chain(self.out_of_view())
    }

    pub(crate) fn workspaces(&self) -> impl Iterator<Item = &Workspace> {
        self.desks.iter().flat_map(Desk::all)
    }

    /// Shows workspace `name` on the screen it belongs to, and goes there. One that there is not is made there, or
    /// on the screen in use. False when it was in use already.
    pub fn show(&mut self, name: &str) -> bool {
        if self.current().workspace.name == name {
            return false;
        }
        self.desks.iter_mut().for_each(Desk::uncover);
        let before = self.current().workspace.name.clone();
        if before == name {
            self.gather_pinned();
            return true;
        }
        let mut was_scratch = false;
        match self.spot_named(name) {
            Some(Spot { desk, hidden: None }) => self.current = desk,
            Some(Spot { desk, hidden: Some(at) }) => {
                let mut next = self.desks[desk].hidden.remove(at);
                was_scratch = std::mem::take(&mut next.scratch);
                self.desks[desk].turn_to(next);
                self.current = desk;
            }
            None => {
                self.current = self.place_for(name);
                let mut next = self.new_workspace(name.into(), self.desks.len());
                next.scratch = false;
                self.desks[self.current].turn_to(next);
            }
        }
        self.last = Some(before);
        if was_scratch {
            // It went from screen to screen, and belongs to this one now.
            self.settle(None);
            self.make_kept();
        }
        self.gather_pinned();
        true
    }

    /// Has a workspace drop in over the one in use, as a scratchpad, or go again. One that there is not is made. It also goes when
    /// another window gets the keyboard. False when a screen shows it as any other; then that is in use.
    pub fn toggle(&mut self, name: &str) -> bool {
        let here = self.current();
        let is_over = here.under.is_some() && here.workspace.name == name;
        self.desks.iter_mut().for_each(Desk::uncover);
        self.gather_pinned();
        if is_over {
            return true;
        }
        let mut next = match self.spot_named(name) {
            Some(Spot { desk, hidden: None }) => {
                self.current = desk;
                return false;
            }
            Some(Spot { desk, hidden: Some(at) }) => {
                let mut next = self.desks[desk].hidden.remove(at);
                let (from, to) = (self.desks[desk].screen.work, self.current().screen.work);
                next.carry(|place| carried(place, from, to));
                next
            }
            None => self.new_workspace(name.into(), self.desks.len()),
        };
        next.scratch = true;
        let desk = &mut self.desks[self.current];
        desk.under = Some(std::mem::replace(&mut desk.workspace, next));
        true
    }

    /// Whether the screen in use shows a scratchpad.
    pub fn is_covered(&self) -> bool {
        self.current().under.is_some()
    }

    /// Shows a workspace as it was shown last: a scratchpad over the one in use.
    fn bring(&mut self, name: &str) {
        let is_scratch = self.spot_named(name).is_some_and(|at| at.hidden.is_some() && self.workspace_at(at).scratch);
        if is_scratch {
            self.toggle(name)
        } else {
            self.show(name)
        };
    }

    /// Another screen may be in use now: only there can a scratchpad be.
    fn uncover_others(&mut self) {
        let current = self.current;
        self.desks.iter_mut().enumerate().filter(|(at, _)| *at != current).for_each(|(_, desk)| desk.uncover());
        self.gather_pinned();
    }

    /// Shows a window that is on a hidden workspace or in a column out of view, and goes there. False when it is neither.
    pub fn show_window(&mut self, id: Id) -> bool {
        if self.is_out_of_view(id) {
            self.go_to(id);
            return true;
        }
        let hidden = |workspace: &&Workspace| workspace.recent().contains(&id);
        let name = self.desks.iter().flat_map(|desk| &desk.hidden).find(hidden).map(|workspace| workspace.name.clone());
        let Some(name) = name else { return false };
        self.bring(&name);
        self.go_to(id);
        true
    }

    /// Shows the next workspace of the screen in use, or the one before, by name and round and round. False when it is the
    /// only one.
    pub fn show_next(&mut self, forward: bool) -> bool {
        let was_covered = self.is_covered();
        self.desks.iter_mut().for_each(Desk::uncover);
        self.gather_pinned();
        let desk = self.current();
        let all = desk.all().filter(|workspace| !workspace.scratch);
        let mut names: Vec<&str> = all.map(|workspace| workspace.name.as_str()).collect();
        names.sort_by_key(|name| order(name));
        let at = names.iter().position(|name| *name == desk.workspace.name).unwrap_or(0);
        let next = names[(at + if forward { 1 } else { names.len() - 1 }) % names.len()].to_string();
        // With the scratchpad gone something else is shown in any case.
        self.show(&next) || was_covered
    }

    /// Shows the workspace that was in use before the last change. False when there was none.
    pub fn show_last(&mut self) -> bool {
        self.last.clone().is_some_and(|name| self.show(&name))
    }

    /// Sends the window in use to workspace `name`, which is made as in `show` when there is none. What is shown stays.
    /// False when it is there already.
    pub fn send_to(&mut self, name: &str) -> bool {
        let Some(id) = self.focused().filter(|_| self.current().workspace.name != name) else { return false };
        let to = self.spot_named(name).unwrap_or_else(|| {
            let made = self.new_workspace(name.into(), self.desks.len());
            self.add_hidden(self.place_for(name), made)
        });
        // Wanted there, and not everywhere any more.
        self.pinned.retain(|other| *other != id);
        self.send(id, self.current, to, None);
        true
    }

    /// Moves the workspace in use to the next screen in direction `dir`, and goes along. False when there is no such screen.
    pub fn move_workspace(&mut self, dir: Dir) -> bool {
        let Some(to) = self.next_screen(dir) else { return false };
        self.desks.iter_mut().for_each(Desk::uncover);
        let first = |hidden: &[Workspace]| {
            let all = (0..hidden.len()).filter(|at| !hidden[*at].scratch);
            all.min_by_key(|at| order(&hidden[*at].name))
        };
        let next = match first(&self.desks[self.current].hidden) {
            Some(at) => self.desks[self.current].hidden.remove(at),
            None => {
                let mut taken: Vec<String> = self.workspaces().map(|workspace| workspace.name.clone()).collect();
                // The one that goes gets a number of the other screen.
                let own = &self.current().workspace.name;
                taken.retain(|name| !self.split || numbered(name).is_none() || name != own);
                let name = self.fresh_name(&taken, self.current);
                Workspace { scratch: false, ..self.new_workspace(name, self.desks.len()) }
            }
        };
        let (from, area) = (self.desks[self.current].screen.work, self.desks[to].screen.work);
        let mut moved = std::mem::replace(&mut self.desks[self.current].workspace, next);
        moved.carry(|place| carried(place, from, area));
        moved.stay();
        self.desks[to].turn_to(moved);
        self.current = to;
        self.settle(None);
        self.make_kept();
        self.gather_pinned();
        true
    }

    /// A workspace as its settings want it, when there are so many screens.
    pub(crate) fn new_workspace(&self, name: String, screens: usize) -> Workspace {
        let layout = first_layout(&self.own, &self.layout, &name);
        let master = first_master(&self.own, &self.layout, &name);
        let strip = Strip::new(first_columns(&self.own, &self.layout, &name));
        let mut made = Workspace::new(name, layout, master, strip);
        made.kept = is_kept(&self.own, &made.name);
        made.scratch = self.scratchpads.contains(&made.name);
        made.waits = self.belongs(&made.name).is_some_and(|at| at >= screens);
        made
    }

    /// The place among the screens of the one that a workspace belongs to; one past them all when that is not there.
    fn belongs(&self, name: &str) -> Option<usize> {
        match numbered(name).filter(|_| self.split) {
            Some((number, _)) => {
                Some(self.numbers.iter().position(|(_, other)| *other == number).unwrap_or(usize::MAX - 1))
            }
            None => own_screen(&self.own, name),
        }
    }

    /// The workspace that its user means by `name`: with separate numbers, `2` is that of the screen in use and `1:2` that of screen
    /// 1. Commands need it, all else here goes by the names as they are.
    pub fn named(&self, name: &str) -> String {
        if !self.split {
            return name.into();
        }
        match numbered(name) {
            Some((_, number)) if !name.contains(':') => name_of(self.numbers[self.current].1, number),
            _ => plain(name),
        }
    }

    /// The name of a workspace that says the same wherever it is said, and that a command takes.
    pub fn full(&self, name: &str) -> String {
        match numbered(name).filter(|_| self.split) {
            Some((screen, number)) => format!("{screen}:{number}"),
            None => name.into(),
        }
    }

    /// The name of a workspace on screen `at`, counted from 0, where its own numbers need no more.
    pub fn label(&self, at: usize, name: &str) -> String {
        match numbered(name).filter(|(screen, _)| self.split && self.numbers[at].1 == *screen) {
            Some((_, number)) => number.to_string(),
            None => self.full(name),
        }
    }

    /// The workspace in use, as it is called on its screen.
    pub fn used(&self) -> String {
        self.label(self.current, &self.current().workspace.name)
    }

    /// Numbers the screens as they are now. Only once no workspace waits for one that is gone can another have its number.
    fn number_screens(&mut self, screens: &[Screen]) {
        let is_there = |key: &str| screens.iter().any(|screen| screen.key == key);
        let used = self.desks.get(self.current).map(|desk| &desk.workspace.name);
        let mut gone: Vec<String> = Vec::new();
        for desk in &self.desks {
            for workspace in desk.all().filter(|workspace| !workspace.is_spare() || Some(&workspace.name) == used) {
                let key = workspace.home().unwrap_or(&desk.screen.key);
                if !is_there(key) && !gone.iter().any(|other| other == key) {
                    gone.push(key.into());
                }
            }
        }
        let old = if gone.is_empty() { Vec::new() } else { std::mem::take(&mut self.numbers) };
        let known = |key: &str| old.iter().find(|(other, _)| other == key).map(|(_, number)| *number);
        let keys = screens.iter().map(|screen| screen.key.clone()).chain(gone);
        let mut numbers: Vec<(String, usize)> = Vec::new();
        for (at, key) in keys.enumerate() {
            let is_free = |number: &usize| {
                !old.iter().any(|(_, other)| other == number) && !numbers.iter().any(|(_, other)| other == number)
            };
            let number = known(&key).or(Some(at + 1).filter(is_free)).or_else(|| (1..).find(is_free));
            numbers.push((key, number.unwrap_or(at + 1)));
        }
        self.numbers = numbers;
    }

    /// Gives every workspace with a number one of its screen's, the same if that is free. Without separate numbers they all
    /// share one row again. None gets the name `reserved`. Returns the names before and after of those that changed.
    fn settle(&mut self, reserved: Option<&String>) -> Vec<(String, String)> {
        if !self.separate && !self.split {
            return Vec::new();
        }
        // `1:3` can be there from when it was a name as any other.
        let numbered = |name: &str| numbered(&plain(name));
        let used = self.current().workspace.name.clone();
        let (separate, numbers) = (self.separate, &self.numbers);
        let of = |key: &str| numbers.iter().find(|(other, _)| other == key).map(|(_, number)| *number);
        for (key, name) in &mut self.shown {
            if let (Some(screen), Some((_, number))) = (if separate { of(key) } else { Some(1) }, numbered(name)) {
                *name = name_of(screen, number);
            }
        }
        // Each with the number its screen has now, and whether it is about to go with its screen.
        let mut all: Vec<(&mut Workspace, Option<usize>, bool)> = Vec::new();
        for desk in &mut self.desks {
            let key = desk.screen.key.clone();
            for workspace in desk.all_mut() {
                let screen = of(workspace.home().unwrap_or(&key));
                let goes = separate && screen.is_none() && workspace.is_spare() && workspace.name != used;
                let screen = if separate { screen } else { Some(1) };
                all.push((workspace, screen, goes));
            }
        }
        let is_right = |(workspace, screen, goes): &(&mut Workspace, Option<usize>, bool)| {
            let number = numbered(&workspace.name);
            // Scratchpads go with their user, and what waits for a screen has its number.
            let is_exempt = separate && (workspace.scratch || workspace.waits);
            let is_plain = plain(&workspace.name) == workspace.name;
            !goes && (is_exempt || is_plain && number.is_none_or(|(own, _)| screen.is_none_or(|screen| screen == own)))
        };
        let mut taken: Vec<String> = reserved.into_iter().cloned().collect();
        for one in all.iter().filter(|one| is_right(one)) {
            taken.push(one.0.name.clone());
        }
        all.retain(|one| !is_right(one));
        all.sort_by_key(|(workspace, _, goes)| (*goes, order(&workspace.name)));
        let mut renamed = Vec::new();
        // First those that can keep their number, so that no other takes it.
        let mut wanted: Vec<Option<String>> = Vec::new();
        for (workspace, screen, _) in &all {
            let name = numbered(&workspace.name).map(|(own, number)| name_of(screen.unwrap_or(own), number));
            let name = name.filter(|name| !taken.contains(name));
            taken.extend(name.clone());
            wanted.push(name);
        }
        for ((workspace, screen, _), name) in all.into_iter().zip(wanted) {
            let Some((own, _)) = numbered(&workspace.name) else { continue };
            let name = name.unwrap_or_else(|| {
                let mut names = (1..).map(|number| name_of(screen.unwrap_or(own), number));
                let name = names.find(|name| !taken.contains(name)).unwrap_or_default();
                taken.push(name.clone());
                name
            });
            workspace.kept = is_kept(&self.own, &name);
            renamed.push((std::mem::replace(&mut workspace.name, name.clone()), name));
        }
        if let Some((_, name)) = renamed.iter().find(|(old, _)| self.last.as_ref() == Some(old)) {
            self.last = Some(name.clone());
        }
        self.split = separate;
        renamed
    }

    /// A workspace for screen `at` that has none: the first that belongs there, else the lowest number that belongs nowhere else.
    fn fresh_name(&self, taken: &[String], at: usize) -> String {
        let is_free = |name: &str| !taken.iter().any(|other| other == name);
        let names = self.own.keys().map(|name| name.get_ref().as_str());
        let here = names.filter(|name| own_screen(&self.own, name) == Some(at) && is_free(name));
        let number = || {
            let screen = if self.split { self.numbers[at].1 } else { 1 };
            let mut numbers = (1..).map(|number| name_of(screen, number));
            numbers.find(|name| is_free(name) && own_screen(&self.own, name).is_none_or(|own| own == at))
        };
        here.min_by_key(|name| order(name)).map(str::to_string).or_else(number).unwrap_or_default()
    }

    /// Makes those to be kept that are not there.
    fn make_kept(&mut self) {
        let kept: Vec<String> =
            self.own.iter().filter(|(_, own)| own.keep).map(|(name, _)| name.get_ref().clone()).collect();
        for name in kept {
            if self.spot_named(&name).is_none() {
                let at = self.belongs(&name).filter(|at| *at < self.desks.len()).unwrap_or(0);
                let made = self.new_workspace(name, self.desks.len());
                self.add_hidden(at, made);
            }
        }
    }

    fn add_hidden(&mut self, desk: usize, workspace: Workspace) -> Spot {
        let Desk { under, hidden, .. } = &mut self.desks[desk];
        hidden.push(workspace);
        Spot { desk, hidden: Some(hidden.len() - 1 + usize::from(under.is_some())) }
    }

    /// The screen where a workspace that is not there yet is made.
    fn place_for(&self, name: &str) -> usize {
        self.belongs(name).filter(|at| *at < self.desks.len()).unwrap_or(self.current)
    }

    fn spot_named(&self, name: &str) -> Option<Spot> {
        self.spot(|workspace| workspace.name == name)
    }

    fn spot(&self, is: impl Fn(&Workspace) -> bool) -> Option<Spot> {
        self.desks.iter().enumerate().find_map(|(desk, on)| {
            let at = on.all().position(&is)?;
            Some(Spot { desk, hidden: at.checked_sub(1) })
        })
    }

    /// Workspaces that lost their last window while hidden are gone.
    fn tidy(&mut self) {
        self.desks.iter_mut().for_each(|desk| desk.hidden.retain(|workspace| !workspace.is_spare()));
    }

    /// Where every window in sight goes, pixels, on each screen the floating ones last.
    pub fn places(&self) -> Vec<(Id, Rect)> {
        let mut out = Vec::new();
        for desk in &self.desks {
            // The scratchpad last, for it is above the other.
            for workspace in desk.under.iter().chain([&desk.workspace]) {
                let gaps = gaps_of(&self.own, &self.gaps, &workspace.name);
                let room = desk.screen.room(workspace, gaps, &self.smallest);
                out.extend(workspace.all_places(desk.screen.work, &room));
            }
        }
        out
    }

    /// Every workspace as it would be seen: numbers first, then names.
    pub fn sights(&self) -> Vec<Sight> {
        let all =
            self.desks.iter().enumerate().flat_map(|(at, desk)| desk.all().map(move |workspace| (at, desk, workspace)));
        let of = |(at, desk, workspace): (usize, &Desk, &Workspace)| {
            let room = desk.screen.room(workspace, gaps_of(&self.own, &self.gaps, &workspace.name), &self.smallest);
            let mut windows = workspace.all_places(desk.screen.work, &room);
            // Those of the monocle layout lie on each other, as may floating ones.
            windows.sort_by_key(|(id, _)| {
                let last = workspace.recent().iter().rev().position(|other| other == id);
                (workspace.floats(*id).is_some(), last)
            });
            Sight {
                name: self.full(&workspace.name),
                label: self.label(at, &workspace.name),
                screen: at + 1,
                work: desk.screen.work,
                in_use: workspace.name == self.current().workspace.name,
                urgent: workspace.all().any(|id| self.is_urgent(id)),
                windows,
            }
        };
        let mut all: Vec<_> = all.collect();
        all.sort_by_key(|(.., workspace)| order(&workspace.name));
        all.into_iter().map(of).collect()
    }

    /// The tabs of every group in sight. None are where a window has the whole screen.
    pub fn tabs(&self) -> Vec<Tabs> {
        let shown = self.desks.iter().flat_map(|desk| desk.in_sight().map(move |workspace| (&desk.screen, workspace)));
        let shown = shown.filter(|(_, workspace)| !workspace.groups.is_empty() && workspace.fullscreen().is_none());
        let of = |(screen, workspace): (&Screen, &Workspace)| {
            let room = screen.room(workspace, gaps_of(&self.own, &self.gaps, &workspace.name), &self.smallest);
            let tabs = |(id, tile): (Id, Rect)| {
                let place = Rect { height: screen.pixels(TABS).min(tile.height), ..tile };
                let windows = workspace.group_of(id)?.to_vec();
                Some(Tabs { place, scale: screen.scale, windows, shown: id })
            };
            workspace.tiles(&room).into_iter().filter_map(tabs).collect::<Vec<_>>()
        };
        shown.flat_map(of).collect()
    }

    /// Whether there is any group, in sight or not.
    pub fn has_groups(&self) -> bool {
        self.workspaces().any(|workspace| !workspace.groups.is_empty())
    }

    /// The windows that share a tile with this one, itself among them.
    pub fn group_of(&self, id: Id) -> Option<&[Id]> {
        self.workspace_of(id)?.group_of(id)
    }

    /// Makes the window in use a group, or gives those of its group tiles of their own. One without room floats.
    pub fn toggle_group(&mut self) -> bool {
        let Some(own) = self.focused().filter(|id| !self.is_floating(*id)) else { return false };
        let at = self.shown(self.current);
        let place = self.places().into_iter().find(|(id, _)| *id == own).map(|(_, place)| place).unwrap_or_default();
        for id in self.here().0.toggle_group() {
            self.find_room(at, id, place);
        }
        self.here().0.focus(own);
        true
    }

    /// Has the window in use share the tile that way. False when there is none.
    pub fn join(&mut self, dir: Dir) -> bool {
        let Some(own) = self.focused().filter(|id| !self.is_floating(*id)) else { return false };
        let (here, room) = self.here();
        let Some(other) = here.toward(dir, &room) else { return false };
        here.join(own, other);
        true
    }

    /// Has the window in use leave its group for a tile of its own, or float when there is no room. False when it is in none.
    pub fn leave_group(&mut self) -> bool {
        let Some(own) = self.focused() else { return false };
        let place = self.places().into_iter().find(|(id, _)| *id == own).map(|(_, place)| place).unwrap_or_default();
        let left = self.here().0.leave_group(own);
        if left {
            self.find_room(self.shown(self.current), own, place);
        }
        left
    }

    pub fn next_tab(&mut self, forward: bool) -> bool {
        self.here().0.next_tab(forward)
    }

    /// The tiled windows in sight that have neither gaps nor a border, since nothing beside them has to be told apart.
    pub fn bare(&self) -> Vec<Id> {
        let of = |(screen, workspace): (&Screen, &Workspace)| {
            let room = screen.room(workspace, gaps_of(&self.own, &self.gaps, &workspace.name), &self.smallest);
            let places = workspace.places(&room);
            let bare = room.alone.is_some() && workspace.layout.shows_one(&places);
            places.into_iter().filter(|_| bare).map(|(id, _)| id).collect::<Vec<_>>()
        };
        let shown = self.desks.iter().flat_map(|desk| desk.in_sight().map(move |workspace| (&desk.screen, workspace)));
        shown.flat_map(of).collect()
    }

    /// The screens Windows has now, in the order of their numbers. The workspaces of one that is gone go to the main one and come back
    /// with it, each screen showing what it showed. The one in use stays in sight wherever it goes. Without any screen, as
    /// for a moment while they are being found, everything stays as it is.
    pub fn set_screens(&mut self, screens: Vec<Screen>) {
        if screens.is_empty() {
            return;
        }
        let scratch = self.desks.get(self.current).filter(|desk| desk.under.is_some());
        let mut scratch = scratch.map(|desk| desk.workspace.name.clone());
        self.desks.iter_mut().for_each(Desk::uncover);
        let is_there = |key: &str| screens.iter().any(|screen| screen.key == key);
        if self.desks.iter().any(|desk| !is_there(&desk.screen.key)) {
            // Not those that show another screen's workspace already: what they showed before that counts.
            for desk in self.desks.iter().filter(|desk| desk.workspace.home().is_none()) {
                self.shown.insert(desk.screen.key.clone(), desk.workspace.name.clone());
            }
        }
        self.number_screens(&screens);
        if self.separate {
            // Empty ones that only wait for a screen are made again below, and must not have the number of one in use.
            self.desks.iter_mut().for_each(|desk| desk.hidden.retain(|own| !own.waits || !own.is_empty()));
        }
        if self.desks.is_empty() {
            self.split = self.separate;
        } else {
            // An empty scratchpad is not there while it is covered up.
            let renamed = self.settle(scratch.as_ref());
            scratch =
                scratch.map(|name| renamed.into_iter().find(|(old, _)| *old == name).map_or(name, |(_, new)| new));
        }
        let old = std::mem::take(&mut self.desks);
        let in_use = old.get(self.current).map(|desk| (desk.workspace.name.clone(), desk.screen.key.clone()));
        let mut taken: Vec<String> = old.iter().flat_map(Desk::all).map(|workspace| workspace.name.clone()).collect();
        let used = |workspace: &Workspace| in_use.as_ref().is_some_and(|(name, _)| workspace.name == *name);
        // Every workspace with the screen it goes to, and whether that showed it already.
        let mut all: Vec<(usize, bool, Workspace)> = Vec::new();
        for Desk { screen: from, workspace, hidden, .. } in old {
            let same = screens.iter().position(|screen| screen.key == from.key);
            for (nth, mut workspace) in std::iter::once(workspace).chain(hidden).enumerate() {
                let home = workspace.home().and_then(|key| screens.iter().position(|screen| screen.key == key));
                let wanted = self.belongs(&workspace.name);
                let wanted = wanted.filter(|at| workspace.waits && *at < screens.len());
                let to = wanted.or(home).or(same).unwrap_or(0);
                let carry = |place| carried(place, from.work, screens[to].work);
                if wanted.is_some() {
                    workspace.carry(carry);
                    workspace.stay();
                } else if home.is_some() {
                    workspace.go_home(carry);
                } else if same.is_some() {
                    workspace.carry(carry);
                } else {
                    workspace.leave(&from.key, carry);
                }
                let shown = nth == 0 && same == Some(to);
                if shown || used(&workspace) || !workspace.is_spare() {
                    all.push((to, shown, workspace));
                }
            }
        }
        let count = screens.len();
        for (at, screen) in screens.into_iter().enumerate() {
            let (mut here, others): (Vec<_>, Vec<_>) = all.into_iter().partition(|(to, ..)| *to == at);
            all = others;
            let before = self.shown.get(&screen.key);
            // The one in use, else the one it shows, else the one it showed when it was there last.
            here.sort_by_key(|(_, shown, workspace)| {
                let ranks = [used(workspace), *shown, before == Some(&workspace.name)];
                (ranks.iter().position(|is| *is).unwrap_or(ranks.len()), order(&workspace.name))
            });
            // An empty one it showed was gone, and is there again.
            let showing = here.first().is_some_and(|(_, shown, workspace)| *shown || used(workspace));
            let empty = before.filter(|name| !showing && !taken.contains(name)).cloned();
            let here = here.into_iter().map(|(_, _, workspace)| workspace);
            let (scratch, here): (Vec<_>, Vec<_>) = here.partition(|workspace| workspace.scratch);
            let mut here = here.into_iter();
            let shown = if empty.is_none() { here.next() } else { None };
            let workspace = shown.unwrap_or_else(|| {
                let name = empty.unwrap_or_else(|| self.fresh_name(&taken, at));
                taken.push(name.clone());
                Workspace { scratch: false, ..self.new_workspace(name, count) }
            });
            let hidden = here.chain(scratch).filter(|workspace| !workspace.is_spare()).collect();
            self.desks.push(Desk { screen, workspace, under: None, hidden });
        }
        let same = |desk: &Desk| in_use.as_ref().is_some_and(|(_, key)| desk.screen.key == *key);
        self.current =
            self.desks.iter().position(|desk| used(&desk.workspace)).or(self.desks.iter().position(same)).unwrap_or(0);
        if self.shown.keys().all(|key| self.desks.iter().any(|desk| desk.screen.key == *key)) {
            self.shown.clear();
        }
        // Those to be kept are there from the start.
        self.make_kept();
        self.gather_pinned();
        if let Some(name) = scratch {
            self.toggle(&name);
        }
    }

    /// The screen that the window's workspace is on, shown or not.
    pub fn screen_of(&self, id: Id) -> Option<&Screen> {
        self.spot_of(id).map(|at| &self.desks[at.desk].screen)
    }

    /// Whether the window is on a workspace whose own screen is not there.
    pub fn is_away(&self, id: Id) -> bool {
        self.workspace_of(id).is_some_and(|workspace| workspace.home().is_some())
    }

    /// A window opened at `place`, or came back after being minimised: it is in use now. It goes to the screen `on`, where
    /// it is tiled, or floats where it is when it is to or there is no room. One that is known stays on its workspace, as
    /// it was, and that is shown. True when it floats for want of room.
    pub fn open(&mut self, id: Id, on: &str, place: Rect, floats: bool) -> bool {
        self.open_as(id, on, place, floats, &Opening::default())
    }

    /// The same for a window that a rule says more of. With `quiet` nothing else is in use or shown than before.
    pub fn open_as(&mut self, id: Id, on: &str, place: Rect, floats: bool, how: &Opening) -> bool {
        // A tile that is minimised or behind another tab has no side any more.
        let has_tile = |id| self.workspace_of(id).is_some_and(|workspace| workspace.tiled.contains(id));
        self.next = self.next.filter(|(tile, _)| has_tile(*tile));
        // Where the user said, also when it opened on another screen.
        let chosen = self.next.filter(|_| !floats && how.workspace.is_none() && !self.holds(id));
        let chosen = chosen.and_then(|(tile, _)| Some(self.desks[self.shown_with(tile)?].screen.name.clone()));
        let on = chosen.as_deref().unwrap_or(on);
        let gets_tile = !self.holds(id) || self.is_minimised(id);
        if !self.holds(id) && (how.quiet || how.workspace.is_some()) {
            let screen = self.desks.iter().position(|desk| desk.screen.name == on).unwrap_or(self.current);
            let to = match &how.workspace {
                None => self.shown(screen),
                Some(name) => self.spot_named(name).unwrap_or_else(|| {
                    let made = self.new_workspace(name.clone(), self.desks.len());
                    self.add_hidden(self.place_for(name), made)
                }),
            };
            let place = if how.workspace.is_some() {
                carried(place, self.desks[screen].screen.work, self.desks[to.desk].screen.work)
            } else {
                place
            };
            let place = self.placed(id, to, place, how);
            let workspace = self.space(to).0;
            let used = (workspace.focused(), workspace.fullscreen);
            workspace.open(id, floats.then_some(place));
            self.put_next(id, to);
            let has_room = self.find_room(to, id, place);
            if how.quiet {
                self.space(to).0.go_on_with(used);
            }
            self.note_pinned(id, how.pinned);
            if !how.quiet && !self.show_window(id) {
                self.focus(id);
            }
            return !has_room;
        }
        let (known, was_here) = (self.in_sight(id), self.current);
        if let Some(name) = self.workspace_of(id).map(|workspace| workspace.name.clone()) {
            self.bring(&name);
        } else {
            let at = self.desks.iter().position(|desk| desk.screen.name == on);
            self.current = at.unwrap_or(self.current);
            self.uncover_others();
        }
        let place = self.placed(id, self.shown(self.current), place, how);
        // What opens while a group is in use joins it.
        let group = self.focused().filter(|id| was_here == self.current && self.group_of(*id).is_some());
        self.here().0.open(id, floats.then_some(place));
        if gets_tile
            && !self.put_next(id, self.shown(self.current))
            && let Some(group) = group
            && !floats
        {
            self.here().0.join(id, group);
        }
        let has_room = known || self.find_room(self.shown(self.current), id, place);
        self.note_pinned(id, how.pinned);
        self.gather_pinned();
        // It may have gone from a scratchpad to the one under it.
        self.focus(id);
        !has_room
    }

    /// Puts a window that has just opened where the user chose, if that is on its workspace. The choice is for one window. False without
    /// one.
    fn put_next(&mut self, id: Id, at: Spot) -> bool {
        let next = self.next.filter(|(tile, _)| self.spot_of(*tile) == Some(at));
        let Some((tile, side)) = next else { return false };
        let (workspace, room) = self.space(at);
        if workspace.floats(id).is_none() {
            workspace.put_at(id, tile, side, &room);
            self.next = None;
            return true;
        }
        false
    }

    /// Chooses the side of the tile used last where the next window opens. The same side again takes it back, and without one it is
    /// the next that has room, until there is none and it is taken back. False when there is no such place.
    pub fn choose_next(&mut self, side: Option<Dir>) -> bool {
        let before = self.next.take();
        let here = &self.current().workspace;
        let Some(tile) = here.last_tiled() else { return false };
        let sides = here.layout.sides();
        let was = before.filter(|(of, _)| *of == tile).map(|(_, side)| side);
        let left = match side {
            Some(side) if was == Some(side) => return true,
            Some(side) => vec![side],
            None => {
                let at = was.and_then(|was| sides.iter().position(|side| *side == was));
                sides[at.map_or(0, |at| at + 1)..].to_vec()
            }
        };
        for side in left {
            self.next = Some((tile, side));
            if self.next_place().is_some() {
                return true;
            }
        }
        self.next = None;
        side.is_none() && was.is_some()
    }

    pub fn forget_next(&mut self) {
        self.next = None;
    }

    /// The place chosen for the next window. None when none is, or it cannot be seen.
    pub fn next_place(&self) -> Option<Rect> {
        /// The number of no window.
        const NEW: Id = Id::MIN;
        let (tile, side) = self.next.filter(|(tile, _)| self.in_sight(*tile))?;
        let mut then = self.clone();
        let (workspace, room) = then.space(self.shown(self.shown_with(tile)?));
        workspace.open(NEW, None);
        if !workspace.put_at(NEW, tile, side, &room) {
            return None;
        }
        workspace.places(&room).into_iter().find(|(id, _)| *id == NEW).map(|(_, place)| place)
    }

    /// Where a window floats that opened at `place`, when a rule wants it larger or elsewhere.
    fn placed(&self, id: Id, on: Spot, place: Rect, how: &Opening) -> Rect {
        if how.size.is_none() && how.place.is_none() {
            return place;
        }
        let screen = &self.desks[on.desk].screen;
        let outer = screen.pixels(gaps_of(&self.own, &self.gaps, &self.workspace_at(on).name).outer);
        let Rect { x, y, width, height } = screen.work;
        let area = Rect::new(x + outer, y + outer, width - 2 * outer, height - 2 * outer);
        let least = self.smallest(id);
        let size = how.size.map_or((place.width, place.height), |(width, height)| {
            (screen.pixels(width).max(least.0), screen.pixels(height).max(least.1))
        });
        let along = |side: i32, start: i32, space: i32, size: i32| start + (space - size) * (side + 1) / 2;
        let (width, height) = (size.0.min(area.width), size.1.min(area.height));
        let at = how.place.map(Anchor::sides);
        let x = at.map_or(place.x, |(across, _)| along(across, area.x, area.width, width));
        let y = at.map_or(place.y, |(_, down)| along(down, area.y, area.height, height));
        let inside = |at: i32, start: i32, space: i32, size: i32| at.min(start + space - size).max(start);
        Rect::new(inside(x, area.x, area.width, width), inside(y, area.y, area.height, height), width, height)
    }

    fn note_pinned(&mut self, id: Id, pinned: bool) {
        if pinned && !self.pinned.contains(&id) {
            self.pinned.push(id);
        }
    }

    /// The pinned windows that float and are not minimised.
    pub fn pinned_floating(&self) -> impl Iterator<Item = Id> + '_ {
        self.pinned.iter().copied().filter(|id| self.is_floating(*id))
    }

    pub fn is_pinned(&self, id: Id) -> bool {
        self.pinned.contains(&id)
    }

    /// Has the window in use be on every workspace, where it floats, or only on the one shown again.
    pub fn toggle_pinned(&mut self) {
        let Some(id) = self.focused() else { return };
        if self.is_pinned(id) {
            self.pinned.retain(|other| *other != id);
            return;
        }
        if !self.is_floating(id) {
            self.toggle_floating();
        }
        self.stay_floating(id);
        self.pinned.push(id);
        self.gather_pinned();
    }

    /// Has the pinned windows of hidden workspaces be on the one that their screen shows now, and tidies what they leave.
    fn gather_pinned(&mut self) {
        let mut moved = false;
        for id in self.pinned.clone() {
            for Desk { workspace, under, hidden, .. } in &mut self.desks {
                // On a scratchpad it would go with that.
                let (to, over) = match under {
                    Some(under) => (under, Some(workspace)),
                    None => (workspace, None),
                };
                // Also a minimised one, or it would come back to a workspace that its user has left.
                let from = hidden.iter_mut().chain(over).find(|other| other.is_floating(id));
                let minimised = from.as_ref().is_some_and(|from| from.is_minimised(id));
                if let Some(place) = from.and_then(|from| from.close(id)) {
                    if minimised {
                        to.minimised.push((id, Some(place)));
                    } else {
                        to.floating.push((id, place));
                        to.recent.push(id);
                    }
                    moved = true;
                }
            }
        }
        if moved {
            self.tidy();
        }
    }

    /// Notes the smallest size a window takes, pixels.
    pub fn set_smallest(&mut self, id: Id, size: (i32, i32)) {
        self.smallest.insert(id, size);
    }

    /// The smallest size a window is known to take; zeros when nobody said.
    pub fn smallest(&self, id: Id) -> (i32, i32) {
        self.smallest.get(&id).copied().unwrap_or_default()
    }

    /// Has a tiled window that does not fit go where there is room for it, or float at `place`. False when there was none.
    fn find_room(&mut self, at: Spot, id: Id, place: Rect) -> bool {
        let (workspace, room) = self.space(at);
        // The tile of a group may be too small for one of them.
        if workspace.floats(id).is_none() && !workspace.fits(&room) {
            workspace.leave_group(id);
        }
        // Only the dwindle layout has more than one place for it.
        if workspace.floats(id).is_none() && !workspace.fits(&room) && !workspace.find_room(id, &room) {
            workspace.float(id, place);
            self.wait(id);
            return false;
        }
        true
    }

    fn wait(&mut self, id: Id) {
        if !self.waiting.contains(&id) {
            self.waiting.push(id);
        }
    }

    /// Has a floating window get a tile as soon as there is room, as one does that found none when it opened.
    pub fn wait_for_room(&mut self, id: Id) {
        if let Some(at) = self.spot_of(id).filter(|at| self.workspace_at(*at).is_floating(id)) {
            self.wait(id);
            self.seat(at);
        }
    }

    /// The user gave a floating window its place, so it does not wait for a tile any more.
    pub fn stay_floating(&mut self, id: Id) {
        self.waiting.retain(|other| *other != id);
    }

    /// Tiles the windows of a workspace that waited for room, those that waited longest first, as far as there is some now. Nobody
    /// else's arrangement changes for one that still finds none.
    fn seat(&mut self, at: Spot) {
        for id in self.waiting.clone() {
            let (workspace, room) = self.space(at);
            // One that has the whole screen would lose it to a tile that is in use.
            if workspace.floats(id).is_none() || workspace.fullscreen().is_some() {
                continue;
            }
            let before = workspace.clone();
            workspace.toggle_floating(id, &room);
            if workspace.fits(&room) || workspace.find_room(id, &room) {
                self.stay_floating(id);
            } else {
                *workspace = before;
            }
        }
        let (workspace, room) = self.space(at);
        workspace.loosen(&room);
    }

    pub fn close(&mut self, id: Id) {
        if let Some(at) = self.spot_of(id) {
            self.space(at).0.close(id);
            self.stay_floating(id);
            self.seat(at);
            self.smallest.remove(&id);
            self.urgent.retain(|other| *other != id);
            self.pinned.retain(|other| *other != id);
            self.next = self.next.filter(|(tile, _)| *tile != id);
            if at.hidden.is_none() {
                self.uncover_left(at.desk);
            }
            self.tidy();
        }
    }

    /// A window was minimised; `open` brings it back.
    pub fn minimise(&mut self, id: Id) {
        if let Some(at) = self.spot_of(id) {
            let (workspace, room) = self.space(at);
            workspace.minimise(id);
            workspace.loosen(&room);
        }
    }

    /// Windows says that `id` has the keyboard. Unknown, minimised and hidden windows change nothing.
    pub fn focus(&mut self, id: Id) {
        if self.in_sight(id) {
            self.go_to(id);
        }
    }

    /// Goes to a window of a workspace that is shown.
    fn go_to(&mut self, id: Id) {
        if let Some(at) = self.desks.iter().position(|desk| desk.shows(id)) {
            self.current = at;
            if !self.desks[at].workspace.holds(id) {
                self.desks[at].uncover();
            }
            self.uncover_others();
            self.here().0.focus(id);
            self.urgent.retain(|other| *other != id);
        }
    }

    /// The program of a window asks for attention, which marks the window until it has the keyboard. False when it is
    /// marked already, or not known.
    pub fn call(&mut self, id: Id) -> bool {
        let is_new = self.holds(id) && !self.is_urgent(id);
        if is_new {
            self.urgent.push(id);
        }
        is_new
    }

    pub fn is_urgent(&self, id: Id) -> bool {
        self.urgent.contains(&id)
    }

    /// The windows that ask for attention, the last one to ask last. A workspace with one of them is marked by that.
    pub fn urgent(&self) -> &[Id] {
        &self.urgent
    }

    /// The user or its program moved a window. A floating one stays there, and belongs to the screen its middle is on.
    /// False for tiled ones: `places` says where they belong.
    pub fn moved(&mut self, id: Id, place: Rect) -> bool {
        let under = self.desks.iter_mut().filter_map(|desk| desk.under.as_mut()).find(|under| under.holds(id));
        if let Some(under) = under {
            return under.moved(id, place);
        }
        let Some(from) = self.shown_with(id) else { return false };
        if !self.desks[from].workspace.moved(id, place) {
            return false;
        }
        let middle = Rect::new(place.x + place.width / 2, place.y + place.height / 2, 1, 1);
        let to = self.desks.iter().position(|desk| desk.screen.work.overlaps(&middle));
        if let Some(to) = to.filter(|to| *to != from) {
            let in_use = self.focused() == Some(id);
            self.send(id, from, self.shown(to), Some(place));
            if in_use {
                self.current = to;
                self.uncover_others();
            }
        }
        true
    }

    /// Where the edge of a tiled window on that side is, pixels, if there is something beyond it to share with.
    pub fn edge(&self, id: Id, side: Dir) -> Option<i32> {
        let place = self.places().into_iter().find(|(other, _)| *other == id)?.1;
        let at = match side {
            Dir::Left => place.x,
            Dir::Right => place.right(),
            Dir::Up => place.y,
            Dir::Down => place.bottom(),
        };
        self.clone().set_edge(id, side, at).then_some(at)
    }

    /// Has that edge be at `at`, as far as the windows on both sides can get smaller. False when there is nothing beyond it.
    pub fn set_edge(&mut self, id: Id, side: Dir, at: i32) -> bool {
        let Some(desk) = self.shown_with(id).filter(|_| !self.is_fullscreen(id)) else { return false };
        let (workspace, room) = self.space(self.shown(desk));
        workspace.set_edge(id, side, at, &room)
    }

    /// The user let go of a tiled window at a point of a screen. Over another tile they change places, or it gets the half it
    /// was let go at; on another screen it is tiled there. False when it goes back to where it was.
    pub fn drop_at(&mut self, id: Id, at: (i32, i32)) -> bool {
        let point = Rect::new(at.0, at.1, 1, 1);
        let to = self.desks.iter().position(|desk| desk.screen.work.overlaps(&point));
        let (Some(from), Some(to)) = (self.shown_with(id), to) else { return false };
        if !self.in_sight(id) || self.is_floating(id) || self.is_fullscreen(id) {
            return false;
        }
        let (workspace, room) = self.space(self.shown(to));
        if from == to {
            return workspace.drop_at(id, at, &room);
        }
        // What is there now, before it takes some of the room.
        let under = workspace.places(&room).into_iter().find(|(_, place)| place.overlaps(&point));
        self.send(id, from, self.shown(to), None);
        self.current = to;
        if let Some((other, place)) = under.filter(|_| !self.is_floating(id)) {
            let (workspace, room) = self.space(self.shown(to));
            workspace.put_beside(id, other, place, at, &room);
        }
        self.uncover_others();
        true
    }

    /// Where a tiled window would be if it were let go at that point; None when it would go back.
    pub fn landing(&self, id: Id, at: (i32, i32)) -> Option<Rect> {
        let mut then = self.clone();
        let lands = then.drop_at(id, at);
        then.places().into_iter().find(|(other, _)| lands && *other == id).map(|(_, place)| place)
    }

    /// Goes to the window in direction `dir`, or at the edge to the next screen that way. False when there is neither.
    pub fn focus_toward(&mut self, dir: Dir) -> bool {
        let (here, room) = self.here();
        let area = room.area;
        if let Some(id) = here.toward(dir, &room) {
            here.focus(id);
            return true;
        }
        let Some(to) = self.next_screen(dir) else { return false };
        // The nearest window there on the same height, as if the screens were one.
        let own = self.focused().and_then(|own| self.places().into_iter().find(|(id, _)| *id == own));
        let own = own.map_or(area, |(_, place)| place);
        self.current = to;
        self.uncover_others();
        let (there, room) = self.here();
        let mut places = there.places(&room);
        if there.layout != Layout::Monocle && there.fullscreen().is_none() {
            const HERE: Id = Id::MIN;
            places.push((HERE, own));
            if let Some(id) = beside(&places, HERE, dir, there.recent()) {
                there.focus(id);
            }
        }
        true
    }

    /// Goes to the next window that floats on the workspace in use, and after the last one back to the tiles. False when there is no
    /// other.
    pub fn focus_floating(&mut self) -> bool {
        let next = self.current().workspace.next_floating();
        next.inspect(|id| self.go_to(*id)).is_some()
    }

    /// Has the window in use change places with the one in direction `dir`; at the edge, and when it floats, it goes to
    /// the next screen that way. False when there is neither.
    pub fn shift(&mut self, dir: Dir) -> bool {
        let (here, room) = self.here();
        if here.shift(dir, &room) {
            return true;
        }
        let (Some(id), Some(to)) = (self.focused(), self.next_screen(dir)) else { return false };
        self.send(id, self.current, self.shown(to), None);
        self.current = to;
        self.uncover_others();
        true
    }

    /// False when the window in use floats on, since there is no room for it.
    pub fn toggle_floating(&mut self) -> bool {
        let Some(id) = self.focused() else { return true };
        if self.is_floating(id) {
            return self.tile(id);
        }
        let (here, room) = self.here();
        here.toggle_floating(id, &room);
        here.loosen(&room);
        true
    }

    /// The user or its program took a window to another screen: it stays there, tiled or floating as it was. False when it
    /// is there already, or nobody knows the screen.
    pub fn take_to(&mut self, id: Id, on: &str) -> bool {
        let to = self.desks.iter().position(|desk| desk.screen.name == on);
        let (Some(from), Some(to)) = (self.shown_with(id), to) else { return false };
        if from == to {
            return false;
        }
        let whole = self.is_fullscreen(id);
        self.send(id, from, self.shown(to), None);
        self.current = to;
        self.uncover_others();
        self.set_fullscreen(id, whole);
        true
    }

    /// Has a floating window be tiled. False when there is no room, and it floats on.
    pub fn tile(&mut self, id: Id) -> bool {
        let Some(at) = self.spot_of(id) else { return true };
        let (workspace, room) = self.space(at);
        let Some(place) = workspace.floats(id) else { return true };
        workspace.toggle_floating(id, &room);
        let has_room = self.find_room(at, id, place);
        if has_room {
            self.pinned.retain(|other| *other != id);
            self.stay_floating(id);
        }
        has_room
    }

    pub fn toggle_fullscreen(&mut self) {
        if let Some(id) = self.focused() {
            self.here().0.toggle_fullscreen(id);
        }
    }

    /// The user gave a window the whole screen with its own button, or took it back.
    pub fn set_fullscreen(&mut self, id: Id, on: bool) {
        if let Some(at) = self.spot_of(id)
            && self.is_fullscreen(id) != on
        {
            self.space(at).0.toggle_fullscreen(id);
        }
    }

    /// Has a window float where it is, for one that does not stay in its tile.
    pub fn float(&mut self, id: Id, place: Rect) {
        self.stay_floating(id);
        if let Some(at) = self.spot_of(id) {
            let (workspace, room) = self.space(at);
            workspace.float(id, place);
            workspace.loosen(&room);
        }
    }

    /// Gives the window in use a larger share along `axis`, or with a negative `by` a smaller one. One that floats gets larger
    /// by that share of its screen, around its middle. False when nothing changes.
    pub fn grow(&mut self, axis: Axis, by: f32) -> bool {
        let Some((id, place)) = self.focused().and_then(|id| Some((id, self.current().workspace.floats(id)?))) else {
            let (here, room) = self.here();
            return here.grow(axis, by, &room);
        };
        if self.is_fullscreen(id) {
            return false;
        }
        let work = self.current().screen.work;
        let least = self.here().1.least(id);
        let new = match axis {
            Axis::Across => {
                let (x, width) = resized((place.x, place.width), by, least.0, (work.x, work.width));
                Rect { x, width, ..place }
            }
            Axis::Down => {
                let (y, height) = resized((place.y, place.height), by, least.1, (work.y, work.height));
                Rect { y, height, ..place }
            }
        };
        new != place && self.current_mut().moved(id, new)
    }

    fn current_mut(&mut self) -> &mut Workspace {
        &mut self.desks[self.current].workspace
    }

    /// Turns the split the window in use is in. False when it is in none.
    pub fn turn(&mut self) -> bool {
        let (here, room) = self.here();
        here.turn(&room)
    }

    pub fn next_layout(&mut self) {
        let layout = self.current().workspace.layout;
        let at = Layout::ALL.iter().position(|other| *other == layout).unwrap_or(0);
        self.set_layout(Layout::ALL[(at + 1) % Layout::ALL.len()]);
    }

    pub fn set_layout(&mut self, layout: Layout) {
        self.here().0.layout = layout;
    }

    /// Has one more window of the master layout be a large one, or one less. False in another layout, and when nothing would change.
    pub fn change_masters(&mut self, more: bool) -> bool {
        self.here().0.change_masters(more)
    }

    /// Shows one more column of the scrolling layout, or one less. False in another layout, and when nothing would change.
    pub fn change_columns(&mut self, more: bool) -> bool {
        self.here().0.change_columns(more)
    }

    /// Puts the large windows of the master layout there. False in another layout.
    pub fn set_side(&mut self, side: Side) -> bool {
        let here = self.here().0;
        if here.layout == Layout::Master {
            here.master.side = side;
        }
        here.layout == Layout::Master
    }

    fn here(&mut self) -> (&mut Workspace, Room<'_>) {
        self.space(self.shown(self.current))
    }

    fn space(&mut self, at: Spot) -> (&mut Workspace, Room<'_>) {
        let Desk { screen, workspace, under, hidden } = &mut self.desks[at.desk];
        let workspace = match (at.hidden, under) {
            (None, _) => workspace,
            (Some(0), Some(under)) => under,
            (Some(at), Some(_)) => &mut hidden[at - 1],
            (Some(at), None) => &mut hidden[at],
        };
        let gaps = gaps_of(&self.own, &self.gaps, &workspace.name);
        let room = screen.room(workspace, gaps, &self.smallest);
        (workspace, room)
    }

    fn workspace_at(&self, at: Spot) -> &Workspace {
        let desk = &self.desks[at.desk];
        desk.all().nth(at.hidden.map_or(0, |at| at + 1)).unwrap_or(&desk.workspace)
    }

    /// A scratchpad that has just lost its last window goes.
    fn uncover_left(&mut self, desk: usize) {
        if self.desks[desk].workspace.is_empty() {
            self.desks[desk].uncover();
            self.gather_pinned();
        }
    }

    fn shown(&self, desk: usize) -> Spot {
        Spot { desk, hidden: None }
    }

    fn spot_of(&self, id: Id) -> Option<Spot> {
        self.spot(|workspace| workspace.holds(id))
    }

    /// The screen that shows the workspace of the window.
    fn shown_with(&self, id: Id) -> Option<usize> {
        self.desks.iter().position(|desk| desk.workspace.holds(id))
    }

    fn next_screen(&self, dir: Dir) -> Option<usize> {
        let screens: Vec<(Id, Rect)> =
            self.desks.iter().enumerate().map(|(at, desk)| (at as Id, desk.screen.work)).collect();
        beside(&screens, self.current as Id, dir, &[]).map(|at| at as usize)
    }

    /// Moves a window from the workspace that screen `from` shows to another one: tiled as it was, or floating at `place`,
    /// which is as far from the screen's corner as it was when nobody says.
    fn send(&mut self, id: Id, from: usize, to: Spot, place: Option<Rect>) {
        let (old, new) = (self.desks[from].screen.work, self.desks[to.desk].screen.work);
        let seen = self.places().into_iter().find(|(other, _)| *other == id).map(|(_, place)| place);
        let float = self.desks[from].workspace.close(id);
        // With the whole screen it is seen elsewhere than where it floats.
        let was = float.or(seen).unwrap_or(new);
        // Taken there by its floating place, it keeps that.
        let may_wait = place.is_none();
        let place = place.unwrap_or_else(|| carried(was, old, new));
        self.space(to).0.open(id, float.is_some().then_some(place));
        self.find_room(to, id, place);
        self.seat(self.shown(from));
        if may_wait {
            self.seat(to);
        }
        self.uncover_left(from);
        self.gather_pinned();
    }
}

/// The screen the settings want for a workspace, counted from 0.
pub(crate) fn own_screen(own: &Workspaces, name: &str) -> Option<usize> {
    Some(own.get(name)?.screen.as_ref()?.get_ref() - 1)
}

pub(crate) fn first_layout(own: &Workspaces, everywhere: &LayoutConfig, name: &str) -> Layout {
    own.get(name).and_then(|own| own.layout).unwrap_or(everywhere.default)
}

pub(crate) fn first_master(own: &Workspaces, everywhere: &LayoutConfig, name: &str) -> Master {
    let own = own.get(name);
    Master {
        share: everywhere.master.get_ref() / 100.0,
        count: *own.and_then(|own| own.masters.as_ref()).unwrap_or(&everywhere.masters).get_ref(),
        side: own.and_then(|own| own.side).unwrap_or(everywhere.side),
    }
}

pub(crate) fn first_columns(own: &Workspaces, everywhere: &LayoutConfig, name: &str) -> usize {
    *own.get(name).and_then(|own| own.columns.as_ref()).unwrap_or(&everywhere.columns).get_ref()
}

fn is_kept(own: &Workspaces, name: &str) -> bool {
    own.get(name).is_some_and(|own| own.keep)
}

/// The gaps of a workspace, DIPs.
#[derive(Clone, Copy, Debug)]
struct Spaces {
    inner: f32,
    outer: f32,
    /// Whether a window that is the only one to be seen has them too.
    alone: bool,
}

fn gaps_of(own: &Workspaces, everywhere: &Gaps, name: &str) -> Spaces {
    let gaps = own.get(name).map(|own| &own.gaps);
    let inner = gaps.and_then(|gaps| gaps.inner.as_ref()).unwrap_or(&everywhere.inner);
    let outer = gaps.and_then(|gaps| gaps.outer.as_ref()).unwrap_or(&everywhere.outer);
    let alone = gaps.and_then(|gaps| gaps.alone).unwrap_or(everywhere.alone);
    Spaces { inner: *inner.get_ref(), outer: *outer.get_ref(), alone }
}

/// The number of the screen and that of the workspace in a name such as `3`, which is of screen 1, or `2:3`; None for others.
pub(crate) fn numbered(name: &str) -> Option<(usize, u32)> {
    fn number<T: std::str::FromStr + ToString>(word: &str) -> Option<T> {
        // `02` is a name.
        word.parse().ok().filter(|number: &T| number.to_string() == word)
    }
    match name.split_once(':') {
        Some((screen, own)) => Some((number(screen).filter(|screen| *screen > 1)?, number(own)?)),
        None => Some((1, number(name)?)),
    }
}

/// The name of a workspace of a screen that has its own numbers.
fn name_of(screen: usize, number: u32) -> String {
    if screen == 1 { number.to_string() } else { format!("{screen}:{number}") }
}

/// `1:3` as it is called here: `3`.
pub(crate) fn plain(name: &str) -> String {
    let short = name.strip_prefix("1:").filter(|rest| !rest.contains(':') && numbered(rest).is_some());
    short.unwrap_or(name).into()
}

/// Numbers by their value, those of each screen together if it has its own, then names by the alphabet.
pub(crate) fn order(name: &str) -> (usize, u32, String) {
    let number = numbered(name).or_else(|| Some((1, name.parse().ok()?)));
    number.map_or_else(|| (usize::MAX, 0, name.to_lowercase()), |(screen, number)| (screen, number, String::new()))
}

/// A stretch of a floating window, its start and size, made larger by a share of `space`, or smaller down to `least`. It stays around its
/// middle, and inside if it was. What is larger or smaller than it may be already does not jump.
fn resized((start, size): (i32, i32), by: f32, least: i32, space: (i32, i32)) -> (i32, i32) {
    let step = (space.1 as f32 * by) as i32;
    let new = if step > 0 { (size + step).min(space.1.max(size)) } else { (size + step).max(least.min(size)) };
    let at = start - (new - size) / 2;
    let was_inside = start >= space.0 && start + size <= space.0 + space.1;
    (if was_inside { at.min(space.0 + space.1 - new).max(space.0) } else { at }, new)
}

/// Where a floating window goes when its screen changes from `from` to `to`: nowhere while it can still be taken
/// hold of, else as far from the corner as it was, and inside.
fn carried(place: Rect, from: Rect, to: Rect) -> Rect {
    // Without the middle of its title nobody could take hold of it.
    let title = Rect::new(place.x + place.width / 2, place.y + (place.height / 2).min(16), 1, 1);
    if from == to || title.overlaps(&to) {
        return place;
    }
    let within = |at: i32, size: i32, start: i32, space: i32| at.min(start + space - size).max(start);
    Rect {
        x: within(to.x + place.x - from.x, place.width, to.x, to.width),
        y: within(to.y + place.y - from.y, place.height, to.y, to.height),
        ..place
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn screen(name: &str, x: i32, y: i32, width: i32, height: i32, scale: f32) -> Screen {
        Screen { name: name.into(), key: name.into(), work: Rect::new(x, y, width, height), scale }
    }

    /// A wide main screen below Mochi's Bar and an upright one at its left, as on the desk this was first tried on.
    fn two() -> Vec<Screen> {
        vec![screen("A", 0, 36, 3440, 1404, 1.0), screen("B", -1440, -634, 1440, 2560, 1.5)]
    }

    fn world() -> World {
        World::new(two(), &Config::default()).unwrap()
    }

    fn at(world: &World, id: Id) -> Rect {
        world.places().into_iter().find(|(other, _)| *other == id).unwrap().1
    }

    #[test]
    fn gaps_have_the_size_of_their_screen() {
        let mut w = world();
        w.open(1, "A", Rect::default(), false);
        w.open(2, "B", Rect::default(), false);
        assert_eq!(at(&w, 1), Rect::new(8, 44, 3424, 1388));
        assert_eq!(at(&w, 2), Rect::new(-1428, -622, 1416, 2536));
        w.toggle_fullscreen();
        assert_eq!(at(&w, 2), Rect::new(-1440, -634, 1440, 2560));
        assert!(World::new(vec![], &Config::default()).is_none());
    }

    #[test]
    fn a_window_that_is_alone_has_no_gaps_if_wanted() {
        let mut w = world();
        w.follow(&Config::parse("[gaps]\nalone = false\n[workspace.2]\ngaps = { alone = true }").unwrap());
        let float = Rect::new(100, 100, 400, 300);
        w.open(1, "A", Rect::default(), false);
        w.open(2, "A", float, true);
        assert_eq!(
            (at(&w, 1), at(&w, 2), w.bare()),
            (two()[0].work, float, vec![1]),
            "a floating one is not beside it"
        );
        w.open(3, "A", Rect::default(), false);
        assert_eq!((at(&w, 1).x, at(&w, 1).right() + 8, w.bare()), (8, at(&w, 3).x, vec![]));
        w.set_layout(Layout::Monocle);
        assert_eq!((at(&w, 1), at(&w, 3), w.bare().len()), (two()[0].work, two()[0].work, 2), "one hides the other");
        w.set_layout(Layout::Dwindle);
        w.close(1);
        assert_eq!((at(&w, 3), w.bare()), (two()[0].work, vec![3]));
        w.open(4, "B", Rect::default(), false);
        assert_eq!((at(&w, 4).x, w.bare()), (-1428, vec![3]), "workspace 2 has gaps of its own");
        w.focus(3);
        w.toggle("scratchpad");
        w.open(5, "A", Rect::default(), false);
        assert!(at(&w, 5).x > 300 && w.bare() == [3], "a scratchpad lies on others");
    }

    #[test]
    fn the_next_window_opens_where_it_was_chosen_to() {
        let mut w = world();
        assert!(!w.choose_next(None), "no tile yet");
        for id in 1..=2 {
            w.open(id, "A", Rect::default(), false);
        }
        w.focus(1);
        let one = at(&w, 1);
        assert!(w.choose_next(Some(Dir::Up)));
        let place = w.next_place().unwrap();
        assert!(place.y == one.y && place.width == one.width && place.height < one.height);
        assert_eq!(at(&w, 1), one, "nothing moves before");
        // It opens on another screen, and something that floats comes first.
        w.open(3, "B", Rect::new(-900, 0, 300, 200), true);
        assert!(w.next_place().is_some());
        w.open(4, "B", Rect::default(), false);
        assert_eq!((at(&w, 4), w.next_place(), w.focused()), (place, None, Some(4)));
        w.open(5, "A", Rect::default(), false);
        assert!(at(&w, 5).x > at(&w, 4).x || at(&w, 5).y > at(&w, 4).y, "only one window");

        let mut places = Vec::new();
        while w.choose_next(None) && w.next_place().is_some() {
            places.push(w.next_place().unwrap());
        }
        assert_eq!((places.len(), w.next), (4, None), "round all sides, and off");
        assert!(w.choose_next(Some(Dir::Left)) && w.choose_next(Some(Dir::Left)) && w.next.is_none(), "twice is off");
        w.choose_next(Some(Dir::Left));
        w.close(5);
        assert_eq!(w.next, None, "its tile is gone");
        w.set_layout(Layout::Master);
        assert!(!w.choose_next(None) && !w.choose_next(Some(Dir::Left)));
        w.set_layout(Layout::Scrolling);
        assert!(!w.choose_next(Some(Dir::Up)) && w.choose_next(Some(Dir::Left)));
        let (place, tile) = (w.next_place().unwrap(), w.focused().unwrap());
        w.open(6, "A", Rect::default(), false);
        assert!(at(&w, 6) == place && place.x < at(&w, tile).x);
    }

    #[test]
    fn every_workspace_has_a_picture_as_it_would_be_seen() {
        let mut w = world();
        w.open(1, "A", Rect::default(), false);
        w.open(2, "A", Rect::new(50, 60, 300, 200), true);
        w.open(3, "A", Rect::default(), false);
        w.focus(1);
        let shown = w.places();
        w.show("mail");
        w.open(4, "A", Rect::default(), false);
        w.call(3);
        let sights = w.sights();
        let told: Vec<_> = sights.iter().map(|s| (s.name.as_str(), s.screen, s.in_use, s.urgent)).collect();
        assert_eq!(told, [("1", 1, false, true), ("2", 2, false, false), ("mail", 1, true, false)]);
        let ids: Vec<Id> = sights[0].windows.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, [3, 1, 2], "the one used last is in front, and floating ones above that");
        assert!(sights[0].windows.iter().all(|window| shown.contains(window)), "as when it was shown");
    }

    #[test]
    fn what_opens_while_a_group_is_in_use_joins_it() {
        let mut w = world();
        w.open(1, "A", Rect::default(), false);
        w.open(2, "A", Rect::default(), false);
        assert!(w.tabs().is_empty() && w.toggle_group());
        w.open(3, "A", Rect::default(), false);
        w.open(4, "A", Rect::new(100, 100, 400, 300), true);
        let tabs = w.tabs().remove(0);
        assert_eq!((tabs.windows, tabs.shown, w.is_floating(4)), (vec![2, 3], 3, true));
        assert_eq!((tabs.place.height, at(&w, 3).y), (28, tabs.place.y + 32));
        w.open(5, "A", Rect::default(), false);
        assert_eq!(w.group_of(5), None, "a floating window was in use");
        assert!(w.show_window(2) && w.focused() == Some(2) && !w.in_sight(3), "the taskbar goes to its tab");
        w.toggle_fullscreen();
        assert!(w.tabs().is_empty());
        w.toggle_fullscreen();
        w.open(6, "B", Rect::default(), false);
        assert_eq!(w.group_of(6), None, "it opened on another screen");
        w.focus(2);
        w.set_smallest(7, (3000, 100));
        w.open(7, "A", Rect::new(0, 0, 3000, 100), false);
        assert_eq!((w.group_of(7), w.group_of(2)), (None, Some(&[2, 3][..])), "too large for it");
        w.close(7);
        w.focus(2);
        assert!(w.send_to("mail") && w.group_of(3).is_none() && w.in_sight(3), "it goes alone");
    }

    #[test]
    fn a_floating_window_whose_title_is_out_of_reach_comes_along() {
        let mut w = world();
        w.open(1, "B", Rect::new(-820, 100, 840, 500), true);
        w.set_screens(vec![two().remove(0)]);
        assert_eq!(at(&w, 1), Rect::new(620, 770, 840, 500), "twenty pixels of it are not enough");
        w.set_screens(two());
        assert_eq!(at(&w, 1), Rect::new(-820, 100, 840, 500));
    }

    #[test]
    fn what_opens_quietly_leaves_the_whole_screen_to_who_has_it() {
        let mut w = world();
        w.open(1, "A", Rect::default(), false);
        w.toggle_fullscreen();
        w.open_as(2, "A", Rect::default(), false, &Opening { quiet: true, ..Opening::default() });
        assert_eq!((w.focused(), at(&w, 1), w.is_fullscreen(1)), (Some(1), two()[0].work, true));
    }

    #[test]
    fn a_pinned_window_comes_back_to_where_its_user_is() {
        let mut w = world();
        let place = Rect::new(100, 100, 400, 300);
        w.open(1, "A", place, true);
        w.toggle_pinned();
        w.minimise(1);
        w.show("mail");
        w.open(1, "", Rect::default(), false);
        assert_eq!((w.current().workspace.name.as_str(), at(&w, 1), w.is_pinned(1)), ("mail", place, true));
    }

    #[test]
    fn a_floating_window_with_the_whole_screen_keeps_its_size_when_sent() {
        let mut w = world();
        let place = Rect::new(300, 200, 640, 480);
        w.open(1, "A", place, true);
        w.toggle_fullscreen();
        w.send_to("mail");
        w.show("mail");
        assert_eq!(at(&w, 1), place);
    }

    #[test]
    fn an_empty_scratchpad_stays_when_another_window_closes() {
        let mut w = world();
        w.open(1, "A", Rect::default(), false);
        w.open(2, "A", Rect::default(), false);
        w.toggle("scratchpad");
        w.close(1);
        assert!(w.is_covered());
        w.open(3, "A", Rect::default(), false);
        assert_eq!(w.workspace_of(3).unwrap().name, "scratchpad");
        w.close(3);
        assert!(!w.is_covered(), "it goes with its own last one");
    }

    #[test]
    fn a_chosen_place_goes_with_its_tile() {
        let mut w = world();
        w.open(1, "B", Rect::default(), false);
        w.choose_next(None);
        w.minimise(1);
        w.open(2, "A", Rect::default(), false);
        assert!(at(&w, 2).x > 0, "where it opened");
    }

    #[test]
    fn a_place_without_room_cannot_be_chosen() {
        let mut w = World::new(vec![screen("A", 0, 0, 1000, 400, 1.0)], &Config::default()).unwrap();
        w.open(1, "A", Rect::default(), false);
        assert!(!w.choose_next(Some(Dir::Up)) && w.choose_next(Some(Dir::Left)));
        w.choose_next(None);
        assert_eq!(w.next, None, "above and below are left out");
        w.choose_next(Some(Dir::Left));
        w.set_smallest(2, (800, 100));
        assert!(
            w.open(2, "A", Rect::new(10, 10, 800, 100), false) && w.next.is_none(),
            "it floats, having no room at all"
        );
    }

    #[test]
    fn focus_goes_on_to_the_next_screen_and_back() {
        let mut w = world();
        w.open(1, "B", Rect::default(), false);
        w.open(2, "B", Rect::default(), false);
        w.open(3, "A", Rect::default(), false);
        assert!(at(&w, 1).bottom() < at(&w, 2).y, "the upright screen splits downwards");
        w.focus(2);
        w.focus(3);
        assert!(w.focus_toward(Dir::Left));
        assert_eq!(w.focused(), Some(2), "both are beside it, and this one was used last");
        assert!(!w.focus_toward(Dir::Left), "nothing is further left");
        assert!(w.focus_toward(Dir::Right));
        assert_eq!(w.focused(), Some(3));
        w.close(3);
        assert!(w.focus_toward(Dir::Left) && w.focus_toward(Dir::Right));
        assert_eq!((w.current().screen.name.as_str(), w.focused()), ("A", None), "an empty screen can be gone to");
    }

    #[test]
    fn a_window_shifted_over_the_edge_goes_to_the_next_screen() {
        let mut w = world();
        w.open(1, "A", Rect::default(), false);
        w.open(2, "A", Rect::default(), false);
        assert!(w.shift(Dir::Left) && at(&w, 2).x < at(&w, 1).x);
        assert!(w.shift(Dir::Left) && w.focused() == Some(2));
        assert!(at(&w, 2).right() < 0 && !w.shift(Dir::Left));
        w.toggle_floating();
        let place = at(&w, 2);
        assert!(w.shift(Dir::Right), "one that floats goes over at once");
        assert!(at(&w, 2).x >= 0 && (at(&w, 2).width, at(&w, 2).height) == (place.width, place.height));
        assert_eq!(w.focused(), Some(2));
    }

    #[test]
    fn a_floating_window_gets_larger_around_its_middle() {
        let mut w = world();
        w.open(1, "A", Rect::default(), false);
        let tile = at(&w, 1);
        w.open(2, "A", Rect::new(1000, 400, 800, 600), true);
        w.set_smallest(2, (700, 0));
        // 5% of 3440 and of 1404.
        assert!(w.grow(Axis::Across, 0.05) && at(&w, 2) == Rect::new(914, 400, 972, 600));
        assert!(w.grow(Axis::Down, 0.05) && at(&w, 2) == Rect::new(914, 365, 972, 670));
        assert!(w.grow(Axis::Across, -0.05) && w.grow(Axis::Down, -0.05));
        assert_eq!(at(&w, 2), Rect::new(1000, 400, 800, 600), "and back again");
        assert!(w.grow(Axis::Across, -0.05) && at(&w, 2).width == 700, "its program takes no less");
        assert!(!w.grow(Axis::Across, -0.05) && w.is_floating(2));
        assert_eq!(at(&w, 1), tile, "the tiles stay");

        w.moved(2, Rect::new(2700, 400, 700, 600));
        assert!(w.grow(Axis::Across, 0.05) && at(&w, 2).right() == 3440, "it stays on its screen");
        while w.grow(Axis::Across, 0.05) {}
        assert_eq!((at(&w, 2).x, at(&w, 2).width), (0, 3440));
        // Partly outside, where its user put it, it is not pulled in; nor made larger when it is to be smaller.
        w.moved(2, Rect::new(-300, 400, 800, 100));
        assert!(w.grow(Axis::Across, 0.05) && at(&w, 2).x == -386);
        assert!(!w.grow(Axis::Down, -0.05) && at(&w, 2).height == 100);
        w.toggle_fullscreen();
        assert!(!w.grow(Axis::Across, 0.05), "with the whole screen there is nothing to give");
    }

    #[test]
    fn dragging_moves_only_windows_that_float() {
        let mut w = world();
        w.open(1, "A", Rect::default(), false);
        w.open(2, "A", Rect::new(100, 100, 400, 300), true);
        let tile = at(&w, 1);
        assert!(!w.moved(1, Rect::new(5, 5, 50, 50)) && !w.moved(9, tile));
        assert_eq!(at(&w, 1), tile);
        assert!(w.moved(2, Rect::new(-900, 100, 400, 300)));
        assert_eq!((w.current().screen.name.as_str(), at(&w, 2)), ("B", Rect::new(-900, 100, 400, 300)));
    }

    #[test]
    fn workspaces_of_a_screen_that_goes_away_go_to_the_main_one() {
        let mut w = world();
        w.open(1, "A", Rect::default(), false);
        w.open(2, "B", Rect::default(), false);
        w.open(3, "B", Rect::new(-1000, 1800, 400, 300), true);
        w.open(4, "B", Rect::default(), false);
        w.minimise(4);
        w.focus(2);
        w.set_screens(vec![]);
        assert_eq!(w.desks().len(), 2, "Windows has not found its screens yet");
        w.set_screens(vec![two().remove(0)]);
        assert_eq!((w.focused(), w.places().len()), (Some(2), 2), "the one in use is shown");
        assert_eq!(w.hidden().collect::<Vec<_>>(), [(1, "1")]);
        assert_eq!(at(&w, 3), Rect::new(440, 1140, 400, 300), "inside, as far from the corner as there is room");
        w.open(4, "gone", Rect::default(), false);
        assert_eq!((w.focused(), w.places().len()), (Some(4), 3));
        w.show("1");

        let lower = vec![screen("A", 0, 80, 3440, 1360, 1.0)];
        w.show("2");
        w.moved(3, Rect::new(500, 500, 400, 300));
        w.set_screens(lower);
        w.show("1");
        assert_eq!(at(&w, 1).y, 88, "hidden ones have the new screen too");
        w.show("2");
        assert_eq!(at(&w, 3), Rect::new(500, 500, 400, 300), "still seen, so it stays");
    }

    /// Numbers that are the same in every run (xorshift).
    struct Random(u64);

    impl Random {
        fn below(&mut self, limit: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % limit as u64) as usize
        }
    }

    /// What must hold whatever happened before.
    fn check(w: &World, open: &BTreeSet<Id>, minimised: &BTreeSet<Id>, told: &str) {
        assert_eq!(w.split, w.separate, "{told}");
        for (at, desk) in w.desks.iter().enumerate().filter(|_| w.split) {
            assert_eq!(w.numbers[at].0, desk.screen.key, "{told}");
            for workspace in desk.all().filter(|own| own.home().is_none() && !own.scratch && !own.waits) {
                let number = numbered(&workspace.name).map(|(screen, _)| screen);
                assert!(number.is_none_or(|own| own == w.numbers[at].1), "{} on {at}: {told}", workspace.name);
            }
        }
        assert!(w.urgent().iter().all(|id| open.contains(id)), "{told}");
        for id in open {
            assert_eq!(w.workspaces().filter(|workspace| workspace.holds(*id)).count(), 1, "{id} is once: {told}");
            assert_eq!(w.is_minimised(*id), minimised.contains(id), "{told}");
        }
        for id in &w.pinned {
            assert!(w.in_sight(*id) || w.is_minimised(*id) || !w.is_floating(*id), "{id}: {told}");
        }
        let places = w.places();
        let seen: BTreeSet<Id> = places.iter().map(|(id, _)| *id).collect();
        assert_eq!(seen.len(), places.len(), "one place for each: {told}");
        let hidden: BTreeSet<Id> = w.hidden().map(|(id, _)| id).collect();
        assert!(seen.iter().all(|id| w.in_sight(*id) && !hidden.contains(id)), "{told}");
        assert_eq!(&seen | &hidden, open - minimised, "every other window has a place or is hidden: {told}");
        let names: BTreeSet<&str> = w.workspaces().map(|workspace| workspace.name.as_str()).collect();
        assert_eq!(names.len(), w.workspaces().count(), "a name of its own for each: {told}");
        assert!(w.desks.iter().flat_map(|desk| &desk.hidden).all(|workspace| !workspace.is_spare()), "{told}");
        assert!(
            w.own.keys().all(|name| !is_kept(&w.own, name.get_ref()) || names.contains(name.get_ref().as_str())),
            "{told}"
        );
        for workspace in w.workspaces() {
            let mut all: Vec<Id> = workspace.groups.concat();
            assert!(all.iter().all(|id| workspace.recent().contains(id) && workspace.floats(*id).is_none()), "{told}");
            let one = |group: &Vec<Id>| group.iter().filter(|id| workspace.tiled.contains(**id)).count() == 1;
            assert!(workspace.groups.iter().all(one), "one of each has the tile: {told}");
            all.sort_unstable();
            let count = all.len();
            all.dedup();
            assert_eq!(all.len(), count, "each is in one group: {told}");
        }
        assert!(w.current < w.desks.len());
        let floats = |id: &Id| w.workspace_of(*id).is_some_and(|workspace| workspace.is_floating(*id));
        assert!(w.waiting.iter().all(floats), "{:?} wait: {told}", w.waiting);
        let here = &w.current().workspace;
        assert!(w.focused().map_or(here.recent().is_empty(), |id| seen.contains(&id)), "{told}");
        assert!(w.desks.iter().enumerate().all(|(at, desk)| desk.under.is_none() || at == w.current), "{told}");
        for (desk, workspace) in w.desks.iter().flat_map(|desk| desk.in_sight().map(move |workspace| (desk, workspace)))
        {
            let room = desk.screen.room(workspace, gaps_of(&w.own, &w.gaps, &workspace.name), &w.smallest);
            let (area, tiles) = (room.alone.unwrap_or(room.area), workspace.places(&room));
            for (i, (id, a)) in tiles.iter().enumerate() {
                assert!(workspace.floats(*id).is_none());
                let inside = a.x >= area.x && a.y >= area.y && a.right() <= area.right() && a.bottom() <= area.bottom();
                assert!(inside && a.width > 0 && a.height > 0, "{a:?} in {area:?}: {told}");
                let apart = tiles[i + 1..].iter().all(|(_, b)| !a.overlaps(b));
                assert!(apart || workspace.layout == Layout::Monocle, "{told}");
            }
            if let Some(id) = desk.workspace.fullscreen() {
                let focused = desk.workspace.focused().unwrap();
                assert!(focused == id || desk.workspace.floats(focused).is_some(), "{told}");
            }
        }
    }

    #[test]
    fn whatever_happens_no_window_is_lost_doubled_or_out_of_place() {
        const DIRS: [Dir; 4] = [Dir::Left, Dir::Right, Dir::Up, Dir::Down];
        let third = screen("C", 3440, 200, 1920, 1040, 1.25);
        let settings = [
            "",
            "[workspace.mail]\nscreen = 2\nkeep = true\nlayout = 'master'\n[workspace.1]\nscreen = 3\n[workspace.7]\nkeep = true",
            "[workspace.mail]\nscreen = 1\ngaps = { outer = 0 }\n[workspace.2]\nscreen = 3\nkeep = true",
            "[workspaces]\nseparate = true\n[workspace.mail]\nscreen = 2\nkeep = true\n[workspace.'3:2']\nkeep = true",
            "[workspaces]\nseparate = true\n[workspace.1]\nlayout = 'master'\nkeep = true",
        ]
        .map(|text| Config::parse(text).unwrap());
        for seed in 1..=300 {
            let mut random = Random(seed);
            let mut w = World::new(two(), &settings[seed as usize % 5]).unwrap();
            let (mut open, mut minimised, mut told) = (BTreeSet::new(), BTreeSet::new(), format!("seed {seed}"));
            for next in 1..=150 {
                let some = open.iter().copied().nth(random.below(open.len().max(1))).unwrap_or(next);
                let dir = DIRS[random.below(4)];
                let what = random.below(48);
                let name = &w.named(["1", "2", "3", "7", "mail", "2:1", "1:2"][random.below(7)]);
                match what {
                    // Few enough for each to keep some pixels, even when all are on one screen.
                    0..=2 if open.len() < 9 => {
                        let on = ["A", "B", "C"][random.below(3)];
                        let place = Rect::new(-700 + 90 * (next % 60) as i32, 250, 640, 400);
                        if random.below(2) == 0 {
                            w.set_smallest(next, (random.below(900) as i32, random.below(700) as i32));
                        }
                        let how = Opening {
                            workspace: (random.below(4) == 0).then(|| name.clone()),
                            quiet: random.below(4) == 0,
                            place: (random.below(3) == 0).then_some(Anchor::BottomRight),
                            pinned: false,
                            size: None,
                        };
                        let used = (w.focused(), w.current().workspace.name.clone());
                        w.open_as(next, on, place, random.below(4) == 0, &how);
                        if !how.quiet {
                            assert_eq!(w.focused(), Some(next), "{told}");
                        } else if used.0.is_some() {
                            assert_eq!((w.focused(), w.current().workspace.name.clone()), used, "{told}");
                        }
                        open.insert(next);
                    }
                    0..=3 => {
                        w.close(some);
                        open.remove(&some);
                        minimised.remove(&some);
                    }
                    4 if open.contains(&some) => {
                        w.minimise(some);
                        minimised.insert(some);
                    }
                    5 if minimised.contains(&some) => {
                        w.open(some, "A", Rect::default(), false);
                        minimised.remove(&some);
                        assert_eq!(w.focused(), Some(some));
                    }
                    6 => w.focus(some),
                    7 | 8 => drop(w.focus_toward(dir)),
                    9 | 10 => drop(w.shift(dir)),
                    11 => drop(w.toggle_floating()),
                    12 => w.toggle_fullscreen(),
                    13 => drop(w.grow([Axis::Across, Axis::Down][random.below(2)], 0.05)),
                    14 => drop(w.turn()),
                    15 => w.set_layout(Layout::ALL[random.below(4)]),
                    16 => drop(w.moved(some, Rect::new(random.below(5000) as i32 - 1400, 300, 500, 400))),
                    18 => w.set_fullscreen(some, random.below(2) == 0),
                    19 => w.float(some, Rect::new(300, 300, 500, 400)),
                    17 => {
                        let mut screens = two();
                        screens.push(third.clone());
                        screens.rotate_left(random.below(3));
                        if !w.is_covered()
                            && w.pinned.is_empty()
                            && w.workspaces().all(|workspace| workspace.home().is_none())
                            // One that waits goes to the first other screen that gets its number, and a scratchpad may
                            // have the number that another would get.
                            && !(w.split
                                && w.workspaces().any(|own| own.waits || own.scratch && numbered(&own.name).is_some()))
                        {
                            let now: Vec<Screen> = w.desks.iter().map(|desk| desk.screen.clone()).collect();
                            let mut back = w.clone();
                            // Since the last change a screen may have become free to have another number.
                            back.set_screens(now.clone());
                            let of = |w: &World| (picture(w), w.places(), w.current, w.focused());
                            let before = of(&back);
                            assert!(w.split || before == of(&w), "nothing changed: {told}");
                            back.set_screens(vec![screens[0].clone()]);
                            back.set_screens(now);
                            assert_eq!(of(&back), before, "unplugged and plugged in: {told}");
                        }
                        screens.truncate(random.below(4));
                        w.set_screens(screens);
                    }
                    20 => drop(w.show(name)),
                    21 => drop(w.send_to(name)),
                    22 => drop(w.show_next(random.below(2) == 0)),
                    23 => drop(w.show_last()),
                    24 => drop(w.move_workspace(dir)),
                    25 => {
                        w.show_window(some);
                        assert!(w.in_sight(some) || !open.contains(&some) || minimised.contains(&some));
                    }
                    26 => {
                        let used = w.focused();
                        w.follow(&settings[random.below(5)]);
                        // An empty one that goes to another screen has the pinned windows there on it.
                        assert!(w.focused() == used || used.is_none() && !w.pinned.is_empty(), "{told}");
                    }
                    27 => {
                        w.call(some);
                        assert_eq!(w.is_urgent(some), open.contains(&some), "{told}");
                    }
                    28 | 29 => {
                        w.drop_at(some, (random.below(7000) as i32 - 1500, random.below(1400) as i32));
                    }
                    34 | 35 => w.toggle_pinned(),
                    31 | 32 => {
                        let (was, used) = (w.is_covered(), w.focused());
                        w.toggle(name);
                        assert!(
                            !w.is_covered() || w.current().workspace.scratch && w.current().workspace.name == *name
                        );
                        if !was && w.is_covered() && next % 2 == 0 {
                            w.toggle(name);
                            assert_eq!((w.is_covered(), w.focused()), (false, used), "{told}");
                        }
                    }
                    37 => {
                        const SIDES: [Side; 5] = [Side::Left, Side::Right, Side::Top, Side::Bottom, Side::Centre];
                        w.set_layout(Layout::Master);
                        assert!(w.set_side(SIDES[random.below(5)]));
                    }
                    38 => drop(w.change_masters(random.below(3) > 0)),
                    39 => {
                        w.set_layout(Layout::Scrolling);
                        w.change_columns(random.below(3) > 0);
                    }
                    42 | 43 => drop(w.toggle_group()),
                    44 => drop(w.join(dir)),
                    45 => drop(w.leave_group()),
                    46 => drop(w.next_tab(random.below(2) == 0)),
                    47 => {
                        let used = w.focused();
                        assert_eq!(w.focus_floating(), w.focused() != used, "{told}");
                    }
                    41 => {
                        let side = (random.below(2) == 0).then_some(dir);
                        assert!(w.choose_next(side) || w.next.is_none(), "{told}");
                        assert_eq!(w.next.is_some(), w.next_place().is_some(), "{told}");
                    }
                    40 => {
                        let hidden: Vec<Id> = w.hidden().map(|(id, _)| id).collect();
                        assert_eq!(w.show_window(some), hidden.contains(&some), "{told}");
                        assert!(!hidden.contains(&some) || w.in_sight(some) && w.focused() == Some(some), "{told}");
                    }
                    30 => {
                        let there = w.edge(some, dir);
                        assert_eq!(w.set_edge(some, dir, random.below(5000) as i32 - 1500), there.is_some(), "{told}");
                    }
                    _ => {}
                }
                if next % 10 == 0 {
                    let text = crate::arrangement::write(&[("", &w)], &[]);
                    for settings in [&settings[0], &settings[3]] {
                        let mut again = crate::arrangement::read(&text, settings).expect(&text).0.remove(0).1;
                        again.set_screens(w.desks.iter().map(|desk| desk.screen.clone()).collect());
                        check(&again, &open, &minimised, &told);
                    }
                }
                told = format!("{told}, {what} {some} {dir:?} {name}");
                check(&w, &open, &minimised, &told);
            }
        }
    }

    #[test]
    fn a_window_without_room_floats_where_it_opened() {
        let mut w = World::new(vec![screen("A", 0, 0, 1000, 700, 1.0)], &Config::default()).unwrap();
        let place = Rect::new(200, 100, 640, 480);
        for id in 1..=6 {
            w.open(id, "A", place, false);
        }
        let tiled = w.places().iter().filter(|(id, _)| !w.is_floating(*id)).count();
        assert_eq!((tiled, at(&w, 6), w.focused()), (6, at(&w, 6), Some(6)), "{:?}", w.places());
        for id in 7..=12 {
            assert_eq!(w.open(id, "A", place, false), w.is_floating(id));
        }
        assert!(w.is_floating(12) && at(&w, 12) == place);
        for (id, tile) in w.places().into_iter().filter(|(id, _)| !w.is_floating(*id)) {
            assert!(tile.width >= 320 && tile.height >= 200, "{id} {tile:?}");
        }
        w.set_smallest(1, (600, 0));
        assert_eq!((w.smallest(1), w.smallest(2)), ((600, 0), (0, 0)));
        w.toggle_floating();
        assert!(w.is_floating(12), "there is still no room for it");
    }

    #[test]
    fn a_window_that_found_no_room_gets_a_tile_when_there_is_some() {
        let full = || {
            let mut w = World::new(vec![screen("A", 0, 0, 1000, 700, 1.0)], &Config::default()).unwrap();
            let mut waits = Vec::new();
            for id in 1.. {
                if w.open(id, "A", Rect::new(200, 100, 640, 480), false) {
                    waits.push(id);
                }
                if waits.len() == 2 {
                    break;
                }
            }
            (w, waits[0], waits[1])
        };
        let (mut w, first, second) = full();
        let tiles = |w: &World| w.places().into_iter().filter(|(id, _)| !w.is_floating(*id)).collect::<Vec<_>>();
        w.close(1);
        assert_eq!((w.is_floating(first), w.is_floating(second), w.focused()), (false, true, Some(second)));
        let before = tiles(&w);
        w.wait_for_room(second);
        assert_eq!((w.is_floating(second), tiles(&w)), (true, before), "nothing moves for one that finds none");
        w.focus(2);
        w.minimise(2);
        assert!(w.is_floating(second), "that one comes back");
        w.focus(3);
        assert!(w.send_to("mail") && !w.is_floating(second), "one that goes elsewhere leaves room too");

        let (mut w, first, second) = full();
        w.moved(first, Rect::new(10, 10, 640, 480));
        w.stay_floating(first);
        w.close(1);
        assert!(w.is_floating(first) && !w.is_floating(second), "its user gave it a place");
        let (mut w, first, second) = full();
        w.focus(second);
        w.send_to("mail");
        assert!(!w.is_floating(second) && w.is_floating(first), "there is room where it goes");
        w.focus(2);
        w.toggle_fullscreen();
        w.close(1);
        assert!(w.is_fullscreen(2) && w.is_floating(first));
    }

    #[test]
    fn a_split_goes_the_other_way_when_only_that_has_room() {
        let mut w = world();
        let place = Rect::new(60, 60, 1500, 600);
        for id in 1..=5 {
            w.set_smallest(id, (1500, 600));
            assert_eq!(w.open(id, "A", place, false), id == 5, "two beside two");
        }
        let (one, three) = (at(&w, 1), at(&w, 3));
        assert_eq!(
            (one.width, one.height, three.x > one.x, three.y > one.y),
            (1708, 690, true, true),
            "below the one in use"
        );
        w.close(5);
        let again = crate::arrangement::read(&crate::arrangement::write(&[("", &w)], &[]), &Config::default());
        assert_eq!(again.unwrap().0[0].1.desks[0].workspace.tiled, w.desks[0].workspace.tiled);
        w.close(1);
        w.close(4);
        let (two, three) = (at(&w, 2), at(&w, 3));
        assert_eq!((two.y, two.height), (three.y, 1388), "beside each other again: {two:?} {three:?}");
        // What its user did stays.
        w.focus(2);
        w.turn();
        w.open(6, "A", Rect::default(), false);
        w.close(6);
        assert_eq!(at(&w, 2).x, at(&w, 3).x);
    }

    #[test]
    fn the_keyboard_goes_round_the_floating_windows_and_back() {
        let mut w = world();
        let place = Rect::new(100, 100, 400, 300);
        assert!(!w.focus_floating());
        w.open(1, "A", Rect::default(), false);
        w.open(2, "A", Rect::default(), false);
        assert!(!w.focus_floating(), "none floats");
        w.open(3, "A", place, true);
        w.open(4, "A", place, true);
        w.open(5, "B", place, true);
        w.focus(1);
        let mut round = || w.focus_floating().then(|| w.focused().unwrap());
        assert_eq!([round(), round(), round(), round()], [4, 3, 1, 4].map(Some), "to the tile it came from");
        w.close(1);
        w.close(2);
        assert!(w.focus_floating() && w.focused() == Some(3) && w.focus_floating() && w.focused() == Some(4));
        w.close(3);
        assert!(!w.focus_floating() && w.focused() == Some(4));
    }

    #[test]
    fn other_settings_change_only_what_differs_in_them() {
        let mut w = World::new(vec![screen("A", 0, 0, 1000, 700, 1.0)], &Config::default()).unwrap();
        w.open(1, "A", Rect::default(), false);
        w.open(2, "A", Rect::default(), false);
        w.set_layout(Layout::Master);
        w.follow(&Config::parse("[gaps]\ninner = 20\nouter = 0").unwrap());
        assert_eq!(w.current().workspace.layout, Layout::Master, "the user chose it");
        assert_eq!(at(&w, 2).x - at(&w, 1).right(), 20);
        w.follow(&Config::parse("[gaps]\ninner = 0\nouter = 0\n[layout]\nmaster = 40").unwrap());
        assert_eq!(at(&w, 1).width, 400);
        w.follow(&Config::parse("[layout]\ndefault = 'monocle'\nmaster = 40").unwrap());
        assert_eq!(at(&w, 1), at(&w, 2));
    }

    #[test]
    fn a_window_let_go_over_another_changes_places_or_shares_its_tile() {
        let mut w = world();
        for id in 1..=2 {
            w.open(id, "A", Rect::default(), false);
        }
        let (one, two) = (at(&w, 1), at(&w, 2));
        let middle = |place: Rect| (place.x + place.width / 2, place.y + place.height / 2);
        assert!(!w.drop_at(1, middle(one)) && !w.drop_at(1, (9999, 0)), "its own tile, and no screen");
        assert_eq!((w.landing(1, middle(two)), w.landing(1, middle(one))), (Some(two), None));
        assert_eq!(at(&w, 1), one, "it is only asked");
        assert!(w.drop_at(1, middle(two)));
        assert_eq!((at(&w, 1), at(&w, 2)), (two, one));
        assert!(w.drop_at(1, (one.x + one.width / 2, one.bottom() - 5)));
        assert_eq!((at(&w, 1).x, at(&w, 1).bottom(), at(&w, 2).y), (one.x, one.bottom(), one.y), "below the other");
        assert!(at(&w, 1).width > one.width, "nothing else is there");
        w.open(3, "B", Rect::default(), false);
        let three = at(&w, 3);
        assert!(w.drop_at(1, (three.x + 5, three.y + three.height / 2)));
        assert!(w.current().screen.name == "B" && at(&w, 1).right() < at(&w, 3).x, "at its left");
        w.set_smallest(1, (3000, 0));
        assert!(!w.drop_at(3, middle(at(&w, 3))));
    }

    #[test]
    fn a_window_taken_to_another_screen_stays_there_as_it_was() {
        let mut w = world();
        w.open(1, "A", Rect::default(), false);
        w.open(2, "A", Rect::default(), false);
        w.focus(1);
        w.set_fullscreen(1, true);
        assert!(w.take_to(1, "B") && !w.take_to(1, "B") && !w.take_to(1, "gone"));
        assert!(w.is_fullscreen(1) && w.current().workspace.holds(1));
        w.set_fullscreen(1, false);
        let work = w.current().screen.work;
        let place = at(&w, 1);
        assert!(!w.is_floating(1) && place.x >= work.x && place.right() <= work.right(), "{place:?}");
    }

    #[test]
    fn workspaces_are_made_when_gone_to_and_gone_when_left_empty() {
        let mut w = world();
        let names = |w: &World| w.workspaces().map(|workspace| workspace.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&w), ["1", "2"]);
        w.open(1, "A", Rect::default(), false);
        w.open(2, "A", Rect::default(), false);
        assert!(w.show("7") && !w.show("7"));
        assert_eq!((names(&w), w.focused()), (vec!["7".into(), "1".into(), "2".into()], None));
        assert!(w.show("2") && w.current().screen.name == "B", "it belongs to the other screen");
        w.show("1");
        assert_eq!((names(&w), w.focused()), (vec!["1".into(), "2".into()], Some(2)), "7 was empty");
        assert!(w.show_last() && w.current().workspace.name == "2" && w.show_last());
        assert!(w.send_to("mail") && !w.in_sight(2) && w.focused() == Some(1));
        w.close(2);
        assert_eq!(names(&w), ["1", "2"], "its last window closed");
    }

    #[test]
    fn every_screen_can_have_its_own_numbers() {
        let separate = Config::parse("[workspaces]\nseparate = true").unwrap();
        let mut w = World::new(two(), &separate).unwrap();
        let labels = |w: &World| {
            let on =
                |(at, desk): (usize, &Desk)| desk.all().map(|own| w.label(at, &own.name)).collect::<Vec<_>>().join(" ");
            w.desks.iter().enumerate().map(on).collect::<Vec<_>>()
        };
        assert_eq!(labels(&w), ["1", "1"]);
        w.open(1, "A", Rect::default(), false);
        w.open(2, "B", Rect::default(), false);
        assert!(w.show(&w.named("2")) && w.current().screen.name == "B", "it is the second one here");
        w.open(3, "B", Rect::default(), false);
        assert!(w.show(&w.named("1")) && w.focused() == Some(2) && w.current().screen.name == "B");
        assert!(w.show(&w.named("1:1")) && w.focused() == Some(1), "with its screen it can be reached from anywhere");
        assert!(w.show(&w.named("2:2")) && w.focused() == Some(3));
        assert_eq!((w.full("1"), w.full("2:2"), w.full("mail")), ("1:1".into(), "2:2".into(), "mail".into()));

        w.set_screens(vec![two().remove(0)]);
        assert_eq!(labels(&w), ["2:2 1 2:1"], "those of the screen that is gone are told apart");
        w.show(&w.named("1"));
        assert_eq!(w.focused(), Some(1));
        w.set_screens(two());
        assert_eq!(labels(&w), ["1", "2 1"]);

        // The main one is gone: the other keeps its numbers until it is back.
        w.set_screens(vec![two().remove(1)]);
        assert!(w.show(&w.named("2")) && w.focused() == Some(3));
        w.set_screens(two());
        assert_eq!(labels(&w), ["1", "2 1"]);
    }

    #[test]
    fn a_workspace_that_changes_its_screen_gets_a_number_of_that() {
        let separate = Config::parse("[workspaces]\nseparate = true").unwrap();
        let mut w = World::new(two(), &separate).unwrap();
        w.open(2, "B", Rect::default(), false);
        w.open(1, "A", Rect::default(), false);
        assert!(w.move_workspace(Dir::Left));
        assert_eq!(w.current().workspace.name, "2:2", "1 is taken there");
        assert_eq!(w.desks[0].workspace.name, "1");
        assert!(w.show(&w.named("1")) && w.focused() == Some(2));
    }

    #[test]
    fn numbers_become_separate_and_shared_again_while_running() {
        let separate = Config::parse("[workspaces]\nseparate = true").unwrap();
        let mut w = world();
        for (id, name) in [(1, "1"), (2, "2"), (3, "3")] {
            w.show(name);
            w.open(id, &w.current().screen.name.clone(), Rect::default(), false);
        }
        let of = |w: &World, id| w.workspace_of(id).unwrap().name.clone();
        w.follow(&separate);
        assert_eq!([of(&w, 1), of(&w, 2), of(&w, 3)], ["1", "2:2", "2:3"], "3 was made on B");
        assert_eq!((w.focused(), w.last.as_deref()), (Some(3), Some("2:2")));
        w.show(&w.named("1"));
        w.open(4, "B", Rect::default(), false);
        w.follow(&Config::default());
        assert_eq!([of(&w, 1), of(&w, 2), of(&w, 3), of(&w, 4)], ["1", "2", "3", "4"], "1 is taken");
    }

    #[test]
    fn a_scratchpad_drops_in_over_the_workspace_and_goes_again() {
        let mut w = world();
        w.open(1, "A", Rect::default(), false);
        let one = at(&w, 1);
        assert!(w.toggle("notes") && w.is_covered() && w.focused().is_none() && w.in_sight(1));
        w.open(2, "A", Rect::default(), false);
        let (two, work) = (at(&w, 2), w.current().screen.work);
        assert_eq!((at(&w, 1), w.places()[1].0), (one, 2), "the one under it stays, and is under it");
        assert!(two.x > work.x + 300 && two.right() < work.right() - 300 && two.y > work.y + 100, "{two:?}");
        assert!(w.toggle("notes") && !w.is_covered());
        assert_eq!((w.focused(), w.hidden().collect::<Vec<_>>()), (Some(1), vec![(2, "notes")]));
        assert!(!w.show_next(true), "it is none of the others");
        assert!(w.toggle("notes") && w.show_next(true) && w.focused() == Some(1), "but it goes for them");
        assert!(w.show_window(2) && w.is_covered() && w.focused() == Some(2));
        w.focus(1);
        assert!(!w.is_covered() && w.focused() == Some(1), "another window was wanted");
        w.focus_toward(Dir::Left);
        assert!(w.toggle("notes") && at(&w, 2).right() < 0, "it comes to the screen in use");
        w.close(2);
        assert!(!w.is_covered(), "its last window closed");
        w.toggle("notes");
        w.open(3, "B", Rect::default(), false);
        assert!(w.show("1") && !w.is_covered() && w.show("notes") && !w.is_covered(), "it can be shown as any other");
        assert!(!w.toggle("notes") && !w.is_covered(), "and then it is not laid over itself");
    }

    #[test]
    fn a_pinned_window_is_on_every_workspace_until_it_is_tiled_or_sent_away() {
        let mut w = world();
        w.open(1, "A", Rect::default(), false);
        let how =
            Opening { pinned: true, place: Some(Anchor::TopRight), size: Some((400.0, 300.0)), ..Opening::default() };
        w.open_as(2, "A", Rect::new(0, 100, 900, 900), true, &how);
        let (two, work) = (at(&w, 2), w.current().screen.work);
        assert_eq!((two.right(), two.y, two.width, two.height), (work.right() - 8, work.y + 8, 400, 300));
        w.focus(1);
        w.show("5");
        assert!(w.in_sight(2) && !w.in_sight(1) && at(&w, 2) == two);
        w.show("1");
        assert_eq!((w.focused(), w.workspaces().any(|workspace| workspace.name == "5")), (Some(1), false));
        w.toggle("notes");
        w.toggle("notes");
        assert!(w.in_sight(2));
        w.focus(2);
        assert!(w.send_to("mail") && !w.in_sight(2) && !w.is_pinned(2));
        w.toggle_pinned();
        assert!(w.is_pinned(1) && w.is_floating(1));
        w.toggle_floating();
        assert!(!w.is_pinned(1) && !w.is_floating(1));
    }

    #[test]
    fn a_window_opens_where_its_rule_says() {
        let mut w = world();
        w.open(1, "A", Rect::default(), false);
        let mail = |quiet| Opening { workspace: Some("mail".into()), quiet, ..Opening::default() };
        w.open_as(2, "A", Rect::default(), false, &mail(true));
        assert_eq!((w.focused(), w.hidden().collect::<Vec<_>>()), (Some(1), vec![(2, "mail")]));
        w.open_as(3, "A", Rect::default(), false, &mail(false));
        assert!(w.current().workspace.name == "mail" && w.focused() == Some(3) && w.in_sight(2));
        w.open_as(4, "A", Rect::default(), false, &Opening { quiet: true, ..Opening::default() });
        assert!(w.focused() == Some(3) && w.in_sight(4));
        let notes = Opening { workspace: Some("scratchpad".into()), ..Opening::default() };
        w.open_as(6, "A", Rect::default(), false, &notes);
        assert!(w.is_covered() && w.focused() == Some(6) && w.in_sight(3), "it is one by its shortcut");
        w.toggle("scratchpad");
        let centre = Opening { place: Some(Anchor::Centre), ..Opening::default() };
        w.open_as(5, "A", Rect::new(9, 99, 600, 400), true, &centre);
        assert_eq!(at(&w, 5), Rect::new((3440 - 600) / 2, w.desks[0].screen.work.y + (1404 - 400) / 2, 600, 400));
    }

    #[test]
    fn next_goes_round_the_workspaces_of_a_screen_in_order() {
        let mut w = world();
        for (id, name) in [(1, "1"), (2, "10"), (3, "mail"), (4, "9")] {
            w.show(name);
            w.open(id, "A", Rect::default(), false);
        }
        let mut seen = Vec::new();
        for _ in 0..4 {
            w.show_next(true);
            seen.push(w.current().workspace.name.clone());
        }
        assert_eq!(seen, ["10", "mail", "1", "9"], "never 2, which the other screen shows");
        assert!(w.show_next(false) && w.current().workspace.name == "1");
    }

    #[test]
    fn a_hidden_window_that_is_wanted_shows_its_workspace() {
        let mut w = world();
        w.open(1, "A", Rect::default(), false);
        w.open(2, "A", Rect::default(), false);
        w.minimise(1);
        w.show("3");
        assert!(!w.show_window(1), "a minimised one is not hidden with it");
        assert!(w.show_window(2) && w.focused() == Some(2));
        w.show("3");
        w.open(1, "A", Rect::default(), false);
        assert_eq!((w.current().workspace.name.as_str(), w.focused()), ("1", Some(1)), "restored from the taskbar");
    }

    #[test]
    fn a_window_that_calls_is_marked_until_it_has_the_keyboard() {
        let mut w = world();
        for id in 1..=3 {
            w.open(id, "A", Rect::default(), false);
        }
        w.send_to("mail");
        w.focus(2);
        w.send_to("mail");
        assert!(w.call(3) && w.call(2) && !w.call(3) && !w.call(9), "again is no news, and 9 is unknown");
        assert_eq!(w.urgent(), [3, 2]);
        w.show("mail");
        w.focus(2);
        assert_eq!(w.urgent(), [3], "seeing its workspace is not answering it");
        w.show("1");
        w.focus(3);
        assert!(w.is_urgent(3), "a hidden one cannot have the keyboard");
        w.close(3);
        assert!(w.urgent().is_empty());
    }

    #[test]
    fn a_workspace_can_move_to_another_screen() {
        let mut w = world();
        w.open(1, "A", Rect::default(), false);
        w.open(2, "B", Rect::default(), false);
        w.focus(1);
        assert!(w.move_workspace(Dir::Left) && !w.move_workspace(Dir::Left));
        assert!(at(&w, 1).right() <= 0 && !w.in_sight(2) && w.focused() == Some(1));
        assert_eq!(w.desks[0].workspace.name, "3", "a screen always shows one");
        w.close(1);
        assert!(w.show("2") && w.in_sight(2));
    }

    #[test]
    fn a_workspace_with_settings_is_on_its_screen_and_kept() {
        let text = "[workspace.mail]\nscreen = 2\nlayout = 'monocle'\nkeep = true\ngaps = { outer = 0 }\n\
                    [workspace.1]\nscreen = 2\n[workspace.notes]\nkeep = true";
        let own = Config::parse(text).unwrap();
        let mut w = World::new(two(), &own).unwrap();
        let set = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<BTreeSet<_>>();
        let start = vec![("A".into(), "2".into(), set(&["notes"])), ("B".into(), "1".into(), set(&["mail"]))];
        assert_eq!(picture(&w), start, "1 belongs to B, so A begins with 2");
        assert!(w.show("mail") && w.current().screen.name == "B");
        w.open(1, "B", Rect::default(), false);
        w.open(2, "B", Rect::default(), false);
        assert_eq!((at(&w, 1), at(&w, 2)), (two()[1].work, two()[1].work), "one layout and no gap of its own");
        w.focus_toward(Dir::Right);
        assert!(w.show("1") && w.current().screen.name == "B", "made on its screen, also from the other one");
        w.close(1);
        w.close(2);
        w.show("2");
        w.show("1");
        assert_eq!(picture(&w), start);
    }

    #[test]
    fn a_workspace_whose_screen_is_not_there_waits_for_it() {
        let own = Config::parse("[workspace.mail]\nscreen = 2\n[workspace.9]\nscreen = 2").unwrap();
        let mut w = World::new(vec![two().remove(0)], &own).unwrap();
        w.show("mail");
        w.open(1, "A", Rect::default(), false);
        w.show("9");
        w.open(2, "A", Rect::default(), false);
        w.show("1");
        w.open(3, "A", Rect::default(), false);
        w.set_screens(two());
        let shown = |w: &World, id| w.screen_of(id).unwrap().name.clone();
        assert_eq!((shown(&w, 1), shown(&w, 2), shown(&w, 3)), ("B".into(), "B".into(), "A".into()));
        assert_eq!(w.focused(), Some(3));
        w.show("mail");
        assert!(w.move_workspace(Dir::Right));
        w.set_screens(two());
        assert_eq!(shown(&w, 1), "A", "its user moved it");
    }

    #[test]
    fn other_settings_for_a_workspace_reach_it_at_once() {
        let mut w = world();
        w.open(1, "A", Rect::default(), false);
        w.set_layout(Layout::Monocle);
        w.follow(&Config::parse("[workspace.1]\nscreen = 2\ngaps = { outer = 0 }").unwrap());
        assert_eq!((w.current().screen.name.as_str(), w.focused()), ("B", Some(1)), "what one looks at goes along");
        assert_eq!((at(&w, 1), w.current().workspace.layout), (two()[1].work, Layout::Monocle));
        assert_eq!(w.desks[0].workspace.name, "3", "2 is still on B");
        w.follow(&Config::parse("[workspace.1]\nlayout = 'master'\n[workspace.5]\nkeep = true").unwrap());
        assert_eq!((w.current().screen.name.as_str(), w.current().workspace.layout), ("B", Layout::Master));
        assert!(w.spot_named("5").is_some());
        w.follow(&Config::default());
        assert!(w.spot_named("5").is_none(), "it is not kept any more");
    }

    /// What each screen shows, and what is hidden there.
    fn picture(w: &World) -> Vec<(String, String, BTreeSet<String>)> {
        let names = |all: &[Workspace]| all.iter().map(|workspace| workspace.name.clone()).collect();
        let desks = w.desks.iter();
        desks.map(|desk| (desk.screen.key.clone(), desk.workspace.name.clone(), names(&desk.hidden))).collect()
    }

    #[test]
    fn a_screen_that_comes_back_has_everything_as_it_was() {
        let mut w = world();
        w.open(1, "A", Rect::default(), false);
        w.open(2, "B", Rect::default(), false);
        w.open(3, "B", Rect::default(), false);
        w.open(4, "B", Rect::new(-1300, 1500, 400, 300), true);
        w.show("5");
        w.open(5, "B", Rect::default(), false);
        w.open(6, "B", Rect::new(-1300, 1500, 400, 300), true);
        w.show("2");
        let (before, places) = (picture(&w), w.places());
        let one = |at: usize| vec![two().remove(at)];

        w.set_screens(one(0));
        assert_eq!(w.current().workspace.name, "2", "the one in use stays in sight");
        assert!(w.is_away(5) && !w.is_away(1) && w.in_sight(2));
        w.set_screens(two());
        assert_eq!((picture(&w), w.places()), (before.clone(), places.clone()));

        w.focus(1);
        w.set_screens(one(0));
        w.show("5");
        w.moved(6, Rect::new(700, 700, 400, 300));
        w.set_screens(two());
        assert_eq!(w.current().workspace.name, "5", "what one looks at goes along");
        assert_eq!(at(&w, 6), Rect::new(-740, 30, 400, 300), "it was moved meanwhile");
        w.show("2");
        assert_eq!((picture(&w), at(&w, 4)), (before, Rect::new(-1300, 1500, 400, 300)));
    }

    #[test]
    fn sleep_with_every_screen_gone_and_new_names_changes_nothing() {
        let mut w = world();
        w.open(1, "A", Rect::default(), false);
        w.open(2, "B", Rect::default(), false);
        w.show("mail");
        w.open(3, "B", Rect::default(), false);
        let (before, places) = (picture(&w), w.places());
        // Windows makes one up when there is none.
        w.set_screens(vec![screen("made up", 0, 0, 1024, 768, 1.0)]);
        w.set_screens(vec![screen("made up", 0, 0, 1024, 728, 1.0)]);
        // The names of the outputs can change places.
        let mut screens = two();
        (screens[0].name, screens[1].name) = ("B".into(), "A".into());
        w.set_screens(vec![screens[0].clone()]);
        w.set_screens(screens);
        assert_eq!((picture(&w), w.places(), w.focused()), (before, places, Some(3)));
    }

    #[test]
    fn a_workspace_that_was_moved_by_hand_does_not_go_back() {
        let mut w = world();
        w.open(1, "B", Rect::default(), false);
        w.set_screens(vec![two().remove(0), screen("C", 3440, 0, 1920, 1080, 1.0)]);
        assert!(w.current().workspace.name == "2" && w.is_away(1));
        assert!(w.move_workspace(Dir::Right) && !w.is_away(1));
        w.set_screens(vec![two().remove(0), two().remove(1), screen("C", 3440, 0, 1920, 1080, 1.0)]);
        assert_eq!((w.current().screen.key.as_str(), w.focused()), ("C", Some(1)));
    }
}
