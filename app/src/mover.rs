//! The Mover: brings windows to the places the world wants, hides those of other workspaces and colours borders, on a
//! thread of its own. It moves only
//! what is not there yet, looks whether a move worked, asks a few times, and then accepts what the program made of it.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use mochi_core::geometry::Rect;
use mochi_windows::composition::wait_for_frame;
use mochi_windows::placement;
use mochi_windows::toplevel::{self, WindowId};
use mochi_windows::window::Waker;
use tiles_core::Id;
use tiles_core::layout::centred;
use tiles_core::motion::{self, GLIDE};
use tiles_windows::hiding::{Hiding, is_in_sight, is_marked};
use tiles_windows::state::{self, Border};

use crate::way_back::{Change, WayBack};

/// How long a window gets to be in its place. One that comes to a screen with another scale resizes itself afterwards.
const SETTLE: Duration = Duration::from_millis(120);
/// How often a window is asked for one place.
const TRIES: u8 = 3;
/// How often a hidden window that does not come back at once is asked again, and how long after: its program is busy, or
/// Explorer is away.
const SHOWS: u8 = 40;
const SHOW_AGAIN: Duration = Duration::from_millis(50);

/// Where a window goes. One that does not take that size gets the middle of it, but stays on the screen.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub id: Id,
    pub tile: Rect,
    /// The smallest size it is known to take.
    pub smallest: (i32, i32),
    /// Without the taskbar and Mochi's Bar.
    pub screen: Rect,
    /// It was minimised by nobody who wanted that, and is to come back.
    pub restore: bool,
    /// It may glide there from where it is.
    pub glides: bool,
}

/// How the windows are to be. Those that are not named are left alone, in sight, and get their own border back.
#[derive(Default)]
pub struct Wanted {
    pub places: Vec<Place>,
    pub borders: Vec<(Id, Border)>,
    pub hidden: Vec<Hide>,
    /// To come to the front once all that is done, for one that is hidden cannot; `Desktop` when there is no window.
    pub front: Option<Front>,
    /// The number of that, which comes back with the news of it.
    pub turn: u64,
    /// Windows that belong right behind it, the first ones nearest.
    pub above: Vec<Id>,
    /// Those that stay above all others.
    pub pinned: Vec<Id>,
}

impl Wanted {
    fn forget(&mut self, windows: &[Id]) {
        self.places.retain(|place| !windows.contains(&place.id));
        self.borders.retain(|(id, _)| !windows.contains(id));
        self.hidden.retain(|hide| !windows.contains(&hide.id));
        self.above.retain(|id| !windows.contains(id));
        self.pinned.retain(|id| !windows.contains(id));
    }
}

/// A window to be hidden.
#[derive(Clone, Debug)]
pub struct Hide {
    pub id: Id,
    /// The name of its workspace.
    pub name: String,
    /// It is on a virtual desktop that is not shown.
    pub away: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Front {
    Window(Id),
    Desktop,
}

enum Job {
    Arrange(Wanted),
    /// Windows that are nobody's to move any more go back to where they were before the first time.
    Release(Vec<Id>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MoverNews {
    /// The window was asked for `asked` and is at `got` for good: the same, unless its program wants otherwise.
    Settled { id: Id, asked: Rect, got: Rect },
    /// Windows does not let us move it: its program runs as administrator.
    Refused(Id),
    /// What was to come to the front was asked to; with its number.
    Front(u64),
}

pub struct Mover {
    jobs: Option<Sender<Job>>,
    thread: Option<JoinHandle<()>>,
}

impl Mover {
    /// Starts the thread once the keeper watches; fails when it does not. News wake `waker`.
    pub fn start(state: PathBuf, waker: Waker) -> Result<(Self, Receiver<MoverNews>), String> {
        let (tell_job, jobs) = mpsc::channel();
        let (tell, news) = mpsc::channel();
        let (ready, started) = mpsc::channel();
        let run = move || {
            let way_back = match WayBack::start(state) {
                Ok(way_back) => way_back,
                Err(error) => return drop(ready.send(Err(error))),
            };
            let _ = ready.send(Ok(()));
            // Dropping the way back at the end puts every window back.
            let (asked, coloured, showing) = (HashMap::new(), HashMap::new(), HashMap::new());
            let gliding = HashMap::new();
            // Also what a run before had hidden and could not show.
            let left = way_back.windows().filter(|id| is_marked(*id)).map(|id| (id.raw(), false));
            let (hiding, hidden) = (Hiding::new(), left.collect::<HashMap<_, _>>());
            let (stubborn, pinned) = (HashSet::new(), HashSet::new());
            Run { way_back, asked, gliding, coloured, hiding, hidden, showing, stubborn, pinned, news: tell, waker }
                .run(&jobs);
        };
        let thread = thread::Builder::new().name("tiles-mover".into()).spawn(run).map_err(|error| error.to_string())?;
        started.recv().map_err(|_| "the mover did not start")??;
        Ok((Self { jobs: Some(tell_job), thread: Some(thread) }, news))
    }

    /// Has the windows be like this. Never waits.
    pub fn arrange(&self, wanted: Wanted) {
        self.send(Job::Arrange(wanted));
    }

    /// Puts these windows back and forgets them, until they are named in `arrange` again. Never waits.
    pub fn release(&self, windows: Vec<Id>) {
        self.send(Job::Release(windows));
    }

    fn send(&self, job: Job) {
        if let Some(to) = &self.jobs {
            let _ = to.send(job);
        }
    }
}

impl Drop for Mover {
    /// Waits until every window is back.
    fn drop(&mut self) {
        self.jobs = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// A window on its way.
struct Glide {
    to: Rect,
    /// How far from there it began.
    start: (i32, i32),
    began: Instant,
}

/// What a window was asked for last.
struct Asked {
    place: Place,
    /// The size its program made of it, once that turned out to be another one.
    size: Option<(i32, i32)>,
    tries: u8,
    /// When to look whether it is there; None once it has settled at `got`.
    due: Option<Instant>,
    got: Rect,
}

struct Run {
    way_back: WayBack,
    asked: HashMap<Id, Asked>,
    gliding: HashMap<Id, Glide>,
    /// The windows whose border is as we made it.
    coloured: HashMap<Id, Border>,
    hiding: Hiding,
    /// The windows hidden here, also those that are on their way back, and whether their virtual desktop was not shown.
    hidden: HashMap<Id, bool>,
    /// Those that did not come back at once: how often they are asked still, and when next.
    showing: HashMap<Id, (u8, Instant)>,
    /// Those that cannot be hidden.
    stubborn: HashSet<Id>,
    /// Those that stay above others because of us.
    pinned: HashSet<Id>,
    news: Sender<MoverNews>,
    waker: Waker,
}

impl Run {
    fn run(mut self, jobs: &Receiver<Job>) {
        loop {
            let again = self.showing.values().map(|(_, due)| *due);
            let due = self.asked.values().filter_map(|asked| asked.due).chain(again).min();
            let next = match due {
                _ if !self.gliding.is_empty() => match jobs.try_recv() {
                    Err(TryRecvError::Empty) => {
                        self.glide();
                        Err(RecvTimeoutError::Timeout)
                    }
                    job => job.map_err(|_| RecvTimeoutError::Disconnected),
                },
                Some(due) => jobs.recv_timeout(due.saturating_duration_since(Instant::now())),
                None => jobs.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match next {
                Ok(first) => {
                    let mut newest: Option<Wanted> = None;
                    for job in std::iter::once(first).chain(jobs.try_iter()) {
                        match job {
                            Job::Arrange(mut wanted) => {
                                if let Some(before) = newest.filter(|_| wanted.front.is_none()) {
                                    (wanted.front, wanted.above, wanted.turn) =
                                        (before.front, before.above, before.turn);
                                }
                                newest = Some(wanted);
                            }
                            Job::Release(windows) => {
                                // What was wanted before that must not take them again.
                                if let Some(before) = &mut newest {
                                    before.forget(&windows);
                                }
                                self.release(&windows);
                            }
                        }
                    }
                    if let Some(Wanted { places, borders, hidden, front, turn, above, pinned }) = newest {
                        self.bring(places);
                        // Those that come, first: the desktop would show in between.
                        self.uncover(&hidden);
                        self.hide(hidden);
                        self.colour(borders);
                        self.pin(&pinned);
                        if let Some(front) = front {
                            self.to_front(front, turn, &above);
                        }
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    self.look();
                    self.show_again();
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn release(&mut self, windows: &[Id]) {
        for id in windows {
            self.gliding.remove(id);
            self.asked.remove(id);
            self.coloured.remove(id);
            self.pinned.remove(id);
            self.hidden.remove(id);
            self.showing.remove(id);
        }
        let windows: Vec<WindowId> = windows.iter().map(|id| WindowId::from_raw(*id)).collect();
        match self.way_back.release(&windows) {
            // Those that are not back at once are shown again and again until they are, like others that were hidden.
            Ok(left) => self.hidden.extend(left.into_iter().filter(|id| is_marked(*id)).map(|id| (id.raw(), false))),
            Err(error) => eprintln!("mochi-tiles: {error}"),
        }
    }

    /// Shows the windows that are hidden and not to be any more.
    fn uncover(&mut self, hidden: &[Hide]) {
        let stays = |id: &Id| hidden.iter().any(|hide| hide.id == *id);
        self.stubborn.retain(stays);
        self.showing.retain(|id, _| !stays(id));
        let back: Vec<Id> = self.hidden.keys().copied().filter(|id| !stays(id)).collect();
        back.into_iter().for_each(|id| self.show(id, SHOWS));
    }

    fn show(&mut self, id: Id, tries: u8) {
        let window = WindowId::from_raw(id);
        self.showing.remove(&id);
        if state::look(window).is_err() || self.hiding.show(window).is_ok() {
            self.hidden.remove(&id);
        } else if tries > 0 {
            self.showing.insert(id, (tries - 1, Instant::now() + SHOW_AGAIN));
        }
    }

    fn show_again(&mut self) {
        let now = Instant::now();
        let due = self.showing.iter().filter(|(_, (_, due))| *due <= now);
        let due: Vec<(Id, u8)> = due.map(|(id, (tries, _))| (*id, *tries)).collect();
        due.into_iter().for_each(|(id, tries)| self.show(id, tries));
    }

    fn hide(&mut self, mut windows: Vec<Hide>) {
        windows.retain(|Hide { id, name, away }| {
            let window = WindowId::from_raw(*id);
            let was_away = self.hidden.get_mut(id).filter(|_| !is_in_sight(window));
            if let Some(was_away) = was_away {
                // Hidden already, but its desktop came or went.
                if was_away != away && self.hiding.mark(window, name, *away).is_ok() {
                    *was_away = *away;
                }
                return false;
            }
            !self.stubborn.contains(id)
        });
        if windows.is_empty() {
            return;
        }
        let ids: Vec<WindowId> = windows.iter().map(|hide| WindowId::from_raw(hide.id)).collect();
        let taken = match self.way_back.take(&ids, Change::Any) {
            Ok(taken) => taken,
            Err(error) => return eprintln!("mochi-tiles: no window is hidden: {error}"),
        };
        for Hide { id, name, away } in windows {
            let window = WindowId::from_raw(id);
            if taken.contains(&window) && self.hiding.hide(window, &name, away).is_ok() {
                self.hidden.insert(id, away);
            } else {
                self.stubborn.insert(id);
            }
        }
    }

    fn pin(&mut self, pinned: &[Id]) {
        self.pinned.retain(|id| {
            let stays = pinned.contains(id);
            if !stays {
                state::set_topmost(WindowId::from_raw(*id), false);
            }
            stays
        });
        let new = pinned.iter().filter(|id| !self.pinned.contains(id)).map(|id| WindowId::from_raw(*id));
        let new: Vec<WindowId> = new.filter(|id| state::look(*id).is_ok_and(|now| !now.topmost)).collect();
        // As with every other change: nothing without its way back.
        if new.is_empty() {
            return;
        }
        let Ok(taken) = self.way_back.take(&new, Change::Any) else { return };
        for id in taken {
            state::set_topmost(id, true);
            self.pinned.insert(id.raw());
        }
    }

    fn to_front(&self, front: Front, turn: u64, above: &[Id]) {
        let window = match front {
            Front::Window(id) => Some(WindowId::from_raw(id)),
            // Or keys would go on to a window that is hidden.
            Front::Desktop => state::desktop(),
        };
        if let Some(window) = window {
            toplevel::force_to_front(window);
            let is_topmost = |id: WindowId| state::look(id).is_ok_and(|now| now.topmost);
            let (mut last, topmost) = (window, is_topmost(window));
            let others = above.iter().map(|id| WindowId::from_raw(*id)).filter(|id| *id != window);
            // Behind one that stays on top a window would stay there too, and the other way round it would not any more.
            for next in others.filter(|id| is_topmost(*id) == topmost) {
                state::put_behind(next, last);
                last = next;
            }
        }
        self.tell(MoverNews::Front(turn));
    }

    fn colour(&mut self, borders: Vec<(Id, Border)>) {
        self.coloured.retain(|id, _| {
            let stays = borders.iter().any(|(other, _)| other == id);
            if !stays {
                state::set_border(WindowId::from_raw(*id), Border::Windows);
            }
            stays
        });
        let mut wrong = borders;
        wrong.retain(|(id, border)| self.coloured.get(id) != Some(border));
        if wrong.is_empty() {
            return;
        }
        let ids: Vec<WindowId> = wrong.iter().map(|(id, _)| WindowId::from_raw(*id)).collect();
        // Without that it stays as it is, which `bring` has said already or will.
        let Ok(taken) = self.way_back.take(&ids, Change::Border) else { return };
        for (id, border) in wrong {
            if taken.contains(&WindowId::from_raw(id)) {
                state::set_border(WindowId::from_raw(id), border);
                self.coloured.insert(id, border);
            }
        }
    }

    fn bring(&mut self, places: Vec<Place>) {
        self.asked.retain(|id, _| places.iter().any(|place| place.id == *id));
        self.gliding.retain(|id, glide| {
            let stays = places.iter().any(|place| place.id == *id);
            if !stays {
                // Nobody looks after it from now on, so it must not stay halfway.
                let _ = placement::place(WindowId::from_raw(*id), glide.to);
            }
            stays
        });
        let mut wrong: Vec<(WindowId, Place, Rect)> = Vec::new();
        for place in places {
            let id = place.id;
            let window = WindowId::from_raw(id);
            let minimised = place.restore && state::look(window).is_ok_and(|now| now.minimised);
            let Some(now) = placement::frame(window) else { continue };
            let known = match self.asked.get(&id).filter(|asked| target(&asked.place, None) == target(&place, None)) {
                Some(asked) => asked.due.is_some() || !minimised && state::near(&asked.got, &now),
                None => false,
            };
            if known {
                continue;
            }
            // One that is still on its way elsewhere only happens to be here.
            let rests = !self.gliding.contains_key(&id) && self.asked.get(&id).is_none_or(|asked| asked.due.is_none());
            if !minimised && rests && state::near(&now, &target(&place, None)) {
                self.settled(place, now);
            } else {
                wrong.push((WindowId::from_raw(id), place, now));
            }
        }
        if wrong.is_empty() {
            return;
        }
        let ids: Vec<WindowId> = wrong.iter().map(|(id, ..)| *id).collect();
        // Nothing is moved that is not written down first.
        let taken = match self.way_back.take(&ids, Change::Any) {
            Ok(taken) => taken,
            Err(error) => return eprintln!("mochi-tiles: no window is moved: {error}"),
        };
        wrong.retain(|(id, ..)| taken.contains(id));
        // Those that get smaller first, so that they do not cover each other on the way.
        let size = |rect: &Rect| i64::from(rect.width) * i64::from(rect.height);
        wrong.sort_by_key(|(_, place, now)| size(&place.tile) - size(now));
        for (id, place, now) in wrong {
            // One that is new or was hidden is in its place at once.
            let glides = place.glides && self.asked.contains_key(&place.id) && !self.hidden.contains_key(&place.id);
            let middle = Rect::new(now.x + now.width / 2, now.y + now.height / 2, 1, 1);
            let from = (glides && is_in_sight(id) && place.screen.overlaps(&middle)).then_some(now);
            self.ask(id, place, None, 1, from);
        }
    }

    /// Asks for the place, and has the window glide there if it is told `from` where.
    fn ask(&mut self, id: WindowId, place: Place, size: Option<(i32, i32)>, tries: u8, from: Option<Rect>) {
        let target = target(&place, size);
        if state::look(id).is_ok_and(|now| now.maximised || now.snapped || now.minimised && place.restore) {
            state::unmaximise(id, target);
        }
        self.gliding.remove(&id.raw());
        let start = from.map_or((0, 0), |from| motion::start(from, target));
        let first = Rect { x: target.x + start.0, y: target.y + start.1, ..target };
        if placement::place(id, first).is_err() {
            self.asked.remove(&id.raw());
            // One that is gone is heard of anyway.
            if state::look(id).is_ok() {
                self.tell(MoverNews::Refused(id.raw()));
            }
            return;
        }
        let mut due = Instant::now() + SETTLE;
        if start != (0, 0) {
            self.gliding.insert(id.raw(), Glide { to: target, start, began: Instant::now() });
            due += GLIDE;
        }
        self.asked.insert(id.raw(), Asked { place, size, tries, due: Some(due), got: place.tile });
    }

    /// Takes the windows on their way a step on, one for each frame of the screen.
    fn glide(&mut self) {
        self.gliding.retain(|id, Glide { to, start, began }| {
            let left = motion::left(*start, began.elapsed());
            let (dx, dy) = left.unwrap_or_default();
            let step = Rect { x: to.x + dx, y: to.y + dy, ..*to };
            placement::place(WindowId::from_raw(*id), step).is_ok() && left.is_some()
        });
        if wait_for_frame().is_err() {
            thread::sleep(Duration::from_millis(8));
        }
    }

    /// Looks at the windows whose time is up, and asks again or accepts what is.
    fn look(&mut self) {
        let now = Instant::now();
        let due = self.asked.iter().filter(|(_, asked)| asked.due.is_some_and(|due| due <= now));
        let due: Vec<_> = due.map(|(id, asked)| (*id, asked.place, asked.size, asked.tries)).collect();
        for (id, place, size, tries) in due {
            let window = WindowId::from_raw(id);
            match placement::frame(window) {
                None => drop(self.asked.remove(&id)),
                Some(got) if state::near(&got, &target(&place, size)) => self.settled(place, got),
                // Its program insists on a size that it did not tell of: that one goes into the middle.
                Some(got) if tries == TRIES && size.is_none() => {
                    self.ask(window, place, Some((got.width, got.height)), TRIES, None);
                }
                Some(got) if tries == TRIES => self.settled(place, got),
                Some(_) => self.ask(window, place, size, tries + 1, None),
            }
        }
    }

    fn settled(&mut self, place: Place, got: Rect) {
        self.asked.insert(place.id, Asked { place, size: None, tries: 0, due: None, got });
        self.tell(MoverNews::Settled { id: place.id, asked: place.tile, got });
    }

    fn tell(&self, news: MoverNews) {
        let _ = self.news.send(news);
        self.waker.wake();
    }
}

/// The place to ask for: the tile, or its middle when the window takes no size as small as that, or insists on `size`.
fn target(place: &Place, size: Option<(i32, i32)>) -> Rect {
    let Place { tile, smallest, screen, .. } = *place;
    let size = size.unwrap_or((smallest.0.max(tile.width), smallest.1.max(tile.height)));
    if size == (tile.width, tile.height) { tile } else { centred(size, tile, screen) }
}
