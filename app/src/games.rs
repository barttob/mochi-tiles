//! Whether the window that has a whole screen to itself is a game. Found out on a thread of its own, for that reads the registry.

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use mochi_windows::toplevel::{self, WindowId};
use mochi_windows::window::Waker;
use mochi_windows::{notifications, tasks};
use tiles_core::Id;
use tiles_windows::games;

/// How long after the first look there is another one: a game that starts for the first time is not on Windows' list yet.
const AGAIN: Duration = Duration::from_secs(5);

pub struct Games {
    /// The window that is looked at, and whether it is one.
    window: Option<(Id, bool)>,
    tell: Sender<Id>,
    news: Receiver<Id>,
    waker: Waker,
}

impl Games {
    pub fn new(waker: Waker) -> Self {
        let (tell, news) = mpsc::channel();
        Self { window: None, tell, news, waker }
    }

    /// Whether `window`, which covers a whole screen, is a game, as far as is known now; `waker` is woken when it turns out to be one.
    pub fn is_one(&mut self, window: Option<Id>) -> bool {
        for id in self.news.try_iter() {
            self.window = self.window.map(|(own, is)| (own, is || own == id));
        }
        if self.window.map(|(own, _)| own) != window {
            self.window = window.map(|id| (id, false));
            if let Some(id) = window {
                self.look(id);
            }
        }
        self.window.is_some_and(|(_, is)| is)
    }

    fn look(&self, id: Id) {
        let (tell, waker) = (self.tell.clone(), self.waker);
        let look = move || {
            let window = WindowId::from_raw(id);
            let exe = tasks::identity(window).map(|identity| identity.exe).unwrap_or_default();
            let is_front = || toplevel::foreground().map(toplevel::root_owner) == Some(window);
            let is_game = || games::is_known(&exe) || is_front() && notifications::exclusive_fullscreen();
            let found = is_game() || {
                thread::sleep(AGAIN);
                is_front() && is_game()
            };
            if found && tell.send(id).is_ok() {
                waker.wake();
            }
        };
        // Without it the shortcuts stay, as with any other window.
        let _ = thread::Builder::new().name("tiles-game".into()).spawn(look);
    }
}
