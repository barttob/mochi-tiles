//! The shortcuts: registering them, and telling a press from a key that is held (docs/decisions/0006-shortcuts.md).

use mochi_core::hotkey::{ALT, Hotkey};
use mochi_core::keys::vk;
use mochi_windows::window::{self, Window};
use mochi_windows::{hotkey, keyboard};
use tiles_core::command::Command;

/// Looks whether the key of a shortcut is still down. Runs only while one is.
pub const HELD: usize = 3;
const HELD_MS: u32 = 15;
/// A mode ends when none of its keys was pressed for so long: it has keys that people type with.
pub const MODE: usize = 5;
const MODE_MS: u32 = 5000;

pub struct Shortcuts {
    window: Window,
    /// The id of each is its place here; with whether it is ours now.
    all: Vec<(Hotkey, Command, bool)>,
    /// How many of them are always there. Those of a mode come after.
    base: usize,
    /// The mode ends by itself.
    ends: bool,
    /// Keys of shortcuts that are down since their first press.
    held: Vec<u16>,
    paused: bool,
    /// A game has a whole screen, and every key but those that work while paused.
    game: bool,
    /// Mochi's Pop is open, which has Alt and the digits for its rows.
    pop: bool,
}

impl Shortcuts {
    pub fn register(window: Window, shortcuts: Vec<(Hotkey, Command)>) -> Self {
        let mut all = Self {
            window,
            all: Vec::new(),
            base: 0,
            ends: false,
            held: Vec::new(),
            paused: false,
            game: false,
            pop: false,
        };
        all.replace(shortcuts);
        all
    }

    /// Has these instead of those there were.
    pub fn replace(&mut self, shortcuts: Vec<(Hotkey, Command)>) {
        self.end_mode();
        if self
            .all
            .iter()
            .map(|(key, command, _)| (key, command))
            .eq(shortcuts.iter().map(|(key, command)| (key, command)))
        {
            return;
        }
        self.let_go();
        self.all = shortcuts.into_iter().map(|(key, command)| (key, command, false)).collect();
        self.base = self.all.len();
        self.take();
    }

    /// Has these count too, and before the others, until the mode ends.
    /// With `ends` it ends by itself when none of them is pressed for a while.
    pub fn start_mode(&mut self, keys: Vec<(Hotkey, Command)>, ends: bool) {
        self.end_mode();
        self.all.extend(keys.into_iter().map(|(key, command)| (key, command, false)));
        self.take();
        self.ends = ends;
        self.wait_for_end();
    }

    fn wait_for_end(&self) {
        if self.ends && self.all.len() > self.base {
            self.window.set_timer(MODE, MODE_MS);
        }
    }

    pub fn end_mode(&mut self) {
        if self.all.len() == self.base {
            return;
        }
        self.window.kill_timer(MODE);
        for (id, _) in self.all.iter().enumerate().skip(self.base).filter(|(_, (.., ours))| *ours) {
            hotkey::unregister(&self.window, id as i32);
        }
        self.all.truncate(self.base);
        self.take();
    }

    fn let_go(&self) {
        let ours = self.all.iter().enumerate().filter(|(_, (.., ours))| *ours);
        ours.for_each(|(id, _)| hotkey::unregister(&self.window, id as i32));
    }

    /// While paused only those are ours that work then.
    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        self.take();
    }

    /// While a game has a whole screen it gets the keys. True when that changed.
    pub fn set_game(&mut self, game: bool) -> bool {
        let changed = self.game != game;
        if changed {
            self.game = game;
            self.take();
        }
        changed
    }

    /// While Pop is open its keys are free for it.
    pub fn set_pop(&mut self, open: bool) {
        if self.pop != open {
            self.pop = open;
            self.take();
        }
    }

    /// Takes every shortcut that is to be ours now, and lets go of the others. Says which another program has, and goes on
    /// with the rest.
    fn take(&mut self) {
        let of_mode: Vec<Hotkey> = self.all[self.base..].iter().map(|(key, ..)| *key).collect();
        for (id, (key, command, ours)) in self.all.iter_mut().enumerate() {
            let hidden = id < self.base && of_mode.contains(key);
            let wanted = !hidden && is_wanted(key, command, self.paused || self.game, self.pop);
            if *ours && !wanted {
                hotkey::unregister(&self.window, id as i32);
                *ours = false;
            } else if wanted && !*ours {
                *ours = hotkey::register(&self.window, id as i32, *key).is_ok();
                if !*ours {
                    eprintln!("mochi-tiles: {key} for {command} is already used by another program");
                }
            }
        }
    }

    /// The shortcuts that another program has, but for those of a mode.
    pub fn taken(&self) -> Vec<String> {
        self.lost().map(|(key, command)| format!("{key} ({command})")).collect()
    }

    pub fn is_taken(&self, key: &Hotkey) -> bool {
        self.lost().any(|(other, _)| other == key)
    }

    fn lost(&self) -> impl Iterator<Item = (&Hotkey, &Command)> {
        let all = self.all[..self.base].iter();
        let lost =
            all.filter(|(key, command, ours)| !ours && is_wanted(key, command, self.paused || self.game, self.pop));
        lost.map(|(key, command, _)| (key, command))
    }

    /// The command of a shortcut that arrived; None when its key is only held down still.
    pub fn pressed(&mut self, id: i32) -> Option<Command> {
        // First: with only the modifiers seen, the program in front would open its menu when they are let go, and
        // Windows would change the keyboard layout after Alt+Shift.
        keyboard::tap(vk::MASK);
        // One may still be on its way while it is let go of.
        let (key, command, _) = self.all.get(usize::try_from(id).ok()?).filter(|(.., ours)| *ours)?.clone();
        self.wait_for_end();
        // The masking key makes Windows send held keys again, although it was asked not to.
        if self.held.contains(&key.vk) {
            return command.repeats().then_some(command);
        }
        self.held.push(key.vk);
        self.window.set_timer(HELD, HELD_MS);
        Some(command)
    }

    /// Forgets the keys that are up again.
    pub fn look_at_held(&mut self) {
        self.held.retain(|key| window::key_down(*key));
        if self.held.is_empty() {
            self.window.kill_timer(HELD);
        }
    }
}

/// Whether a shortcut is to be ours, as far as pausing and Pop go.
fn is_wanted(key: &Hotkey, command: &Command, paused: bool, pop: bool) -> bool {
    (!paused || command.works_paused()) && !(pop && is_row(key))
}

/// Whether Pop has this for one of its first nine rows.
fn is_row(key: &Hotkey) -> bool {
    key.modifiers == ALT && (u16::from(b'1')..=u16::from(b'9')).contains(&key.vk)
}

impl Drop for Shortcuts {
    fn drop(&mut self) {
        self.let_go();
    }
}
