//! The virtual desktops of Windows: which there are, which one is shown, and which one a window is on.

use mochi_windows::desktops;
use mochi_windows::tasks::VirtualDesktops;
use mochi_windows::toplevel::WindowId;

/// What Windows says of a window, and of a program, that it shows on every desktop.
const EVERYWHERE: [&str; 2] = ["C2DDEA68-66F2-4CF9-8264-1BFD00FBBBAC", "BB64D5B7-4DE3-4AB2-A87C-DB7601AEA7DC"];

/// Where a window is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum On {
    /// On the desktop shown, or on none, as those that are not ready yet.
    Shown,
    /// On another one, with this id.
    Other(String),
    /// Its user has it shown on all of them.
    All,
}

/// The desktops as they were at the last `refresh`. Belongs to its thread, and asks Explorer about windows.
pub struct Desktops {
    windows: VirtualDesktops,
    /// Their ids; a single empty one while there has never been a second desktop.
    ids: Vec<String>,
    shown: usize,
}

impl Desktops {
    pub fn new() -> Self {
        let mut desktops = Self { windows: VirtualDesktops::new(), ids: Vec::new(), shown: 0 };
        desktops.refresh();
        desktops
    }

    /// Looks again. False when nothing is different. Explorer covers and uncovers windows up to a few milliseconds before
    /// it says here that it shows another desktop.
    pub fn refresh(&mut self) -> bool {
        let now = desktops::read();
        let ids: Vec<String> = now.list.into_iter().map(|desktop| desktop.id).collect();
        let is_new = self.shown != now.current || self.ids != ids;
        (self.ids, self.shown) = (ids, now.current);
        is_new
    }

    /// The id of the desktop shown.
    pub fn shown(&self) -> &str {
        &self.ids[self.shown]
    }

    /// `id`, or the one that the desktop without an id has by now: new ones are added after it.
    pub fn known_as<'a>(&'a self, id: &'a str) -> &'a str {
        if id.is_empty() { &self.ids[0] } else { id }
    }

    pub fn has(&self, id: &str) -> bool {
        self.ids.iter().any(|other| other == id)
    }

    pub fn of(&self, window: WindowId) -> On {
        match self.windows.desktop_of(window) {
            Some(id) if EVERYWHERE.contains(&id.as_str()) => On::All,
            // Without a second desktop there is nothing else to be on.
            Some(id) if id != self.shown() && !self.shown().is_empty() => On::Other(id),
            _ => On::Shown,
        }
    }
}

impl Default for Desktops {
    fn default() -> Self {
        Self::new()
    }
}
