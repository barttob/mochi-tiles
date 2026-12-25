//! The Mover: brings windows to the places the world wants, on a thread of its own. It moves only what is not there yet,
//! looks whether a move worked, asks a few times, and then accepts what the program made of it.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use mochi_core::geometry::Rect;
use mochi_windows::placement;
use mochi_windows::toplevel::WindowId;
use mochi_windows::window::Waker;
use tiles_core::Id;
use tiles_windows::state;

use crate::way_back::WayBack;

/// How long a window gets to be in its place. One that comes to a screen with another scale resizes itself afterwards.
const SETTLE: Duration = Duration::from_millis(120);
/// How often a window is asked for one place.
const TRIES: u8 = 3;

/// Every window in sight with its place.
pub type Places = Vec<(Id, Rect)>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MoverNews {
    /// The window was asked for `asked` and is at `got` for good: the same, unless its program wants otherwise.
    Settled { id: Id, asked: Rect, got: Rect },
    /// Windows does not let us move it: its program runs as administrator.
    Refused(Id),
}

pub struct Mover {
    places: Option<Sender<Places>>,
    thread: Option<JoinHandle<()>>,
}

impl Mover {
    /// Starts the thread once the keeper watches; fails when it does not. News wake `waker`.
    pub fn start(state: PathBuf, waker: Waker) -> Result<(Self, Receiver<MoverNews>), String> {
        let (places, wanted) = mpsc::channel();
        let (tell, news) = mpsc::channel();
        let (ready, started) = mpsc::channel();
        let run = move || {
            let way_back = match WayBack::start(state) {
                Ok(way_back) => way_back,
                Err(error) => return drop(ready.send(Err(error))),
            };
            let _ = ready.send(Ok(()));
            // Dropping the way back at the end puts every window back.
            Run { way_back, asked: HashMap::new(), news: tell, waker }.run(&wanted);
        };
        let thread = thread::Builder::new().name("tiles-mover".into()).spawn(run).map_err(|error| error.to_string())?;
        started.recv().map_err(|_| "the mover did not start")??;
        Ok((Self { places: Some(places), thread: Some(thread) }, news))
    }

    /// Has the windows go to these places; windows that are not among them are left alone. Never waits.
    pub fn place(&self, places: Places) {
        if let Some(to) = &self.places {
            let _ = to.send(places);
        }
    }
}

impl Drop for Mover {
    /// Waits until every window is back.
    fn drop(&mut self) {
        self.places = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// What a window was asked for last.
struct Asked {
    place: Rect,
    tries: u8,
    /// When to look whether it is there; None once it has settled at `got`.
    due: Option<Instant>,
    got: Rect,
}

struct Run {
    way_back: WayBack,
    asked: HashMap<Id, Asked>,
    news: Sender<MoverNews>,
    waker: Waker,
}

impl Run {
    fn run(mut self, wanted: &Receiver<Places>) {
        loop {
            let due = self.asked.values().filter_map(|asked| asked.due).min();
            let next = match due {
                Some(due) => wanted.recv_timeout(due.saturating_duration_since(Instant::now())),
                None => wanted.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match next {
                // Only the newest counts.
                Ok(places) => self.bring(wanted.try_iter().last().unwrap_or(places)),
                Err(RecvTimeoutError::Timeout) => self.look(),
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn bring(&mut self, places: Places) {
        self.asked.retain(|id, _| places.iter().any(|(other, _)| other == id));
        let mut wrong: Vec<(WindowId, Rect, Rect)> = Vec::new();
        for (id, place) in places {
            let Some(now) = placement::frame(WindowId::from_raw(id)) else { continue };
            let known = match self.asked.get(&id).filter(|asked| asked.place == place) {
                Some(asked) => asked.due.is_some() || state::near(&asked.got, &now),
                None => false,
            };
            if known {
                continue;
            }
            if state::near(&now, &place) {
                self.settled(id, place, now);
            } else {
                wrong.push((WindowId::from_raw(id), place, now));
            }
        }
        if wrong.is_empty() {
            return;
        }
        let ids: Vec<WindowId> = wrong.iter().map(|(id, ..)| *id).collect();
        // Nothing is moved that is not written down first.
        let taken = match self.way_back.take(&ids) {
            Ok(taken) => taken,
            Err(error) => return eprintln!("mochi-tiles: no window is moved: {error}"),
        };
        wrong.retain(|(id, ..)| taken.contains(id));
        // Those that get smaller first, so that they do not cover each other on the way.
        let size = |rect: &Rect| i64::from(rect.width) * i64::from(rect.height);
        wrong.sort_by_key(|(_, place, now)| size(place) - size(now));
        for (id, place, _) in wrong {
            self.ask(id, place, 1);
        }
    }

    fn ask(&mut self, id: WindowId, place: Rect, tries: u8) {
        if state::look(id).is_ok_and(|now| now.maximised) {
            state::unmaximise(id, place);
        } else if placement::place(id, place).is_err() {
            self.asked.remove(&id.raw());
            // One that is gone is heard of anyway.
            if state::look(id).is_ok() {
                self.tell(MoverNews::Refused(id.raw()));
            }
            return;
        }
        self.asked.insert(id.raw(), Asked { place, tries, due: Some(Instant::now() + SETTLE), got: place });
    }

    /// Looks at the windows whose time is up, and asks again or accepts what is.
    fn look(&mut self) {
        let now = Instant::now();
        let due = self.asked.iter().filter(|(_, asked)| asked.due.is_some_and(|due| due <= now));
        let due: Vec<(Id, Rect, u8)> = due.map(|(id, asked)| (*id, asked.place, asked.tries)).collect();
        for (id, place, tries) in due {
            let window = WindowId::from_raw(id);
            match placement::frame(window) {
                None => drop(self.asked.remove(&id)),
                Some(got) if state::near(&got, &place) || tries == TRIES => self.settled(id, place, got),
                Some(_) => self.ask(window, place, tries + 1),
            }
        }
    }

    fn settled(&mut self, id: Id, place: Rect, got: Rect) {
        self.asked.insert(id, Asked { place, tries: 0, due: None, got });
        self.tell(MoverNews::Settled { id, asked: place, got });
    }

    fn tell(&self, news: MoverNews) {
        let _ = self.news.send(news);
        self.waker.wake();
    }
}
