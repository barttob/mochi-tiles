//! The shortcuts: registering them, and telling a press from a key that is held (docs/decisions/0006-shortcuts.md).

use mochi_core::hotkey::Hotkey;
use mochi_core::keys::vk;
use mochi_windows::window::{self, Window};
use mochi_windows::{hotkey, keyboard};
use tiles_core::command::Command;

/// Looks whether the key of a shortcut is still down. Runs only while one is.
pub const HELD: usize = 3;
const HELD_MS: u32 = 15;

pub struct Shortcuts {
    window: Window,
    /// The id of each is its place here; with whether it is ours now.
    all: Vec<(Hotkey, Command, bool)>,
    /// Keys of shortcuts that are down since their first press.
    held: Vec<u16>,
}

impl Shortcuts {
    pub fn register(window: Window, shortcuts: Vec<(Hotkey, Command)>) -> Self {
        let mut all = Self { window, all: Vec::new(), held: Vec::new() };
        all.replace(shortcuts, false);
        all
    }

    /// Has these instead of those there were.
    pub fn replace(&mut self, shortcuts: Vec<(Hotkey, Command)>, paused: bool) {
        if self.all.iter().map(|(key, command, _)| (*key, *command)).eq(shortcuts.iter().copied()) {
            return;
        }
        self.let_go();
        self.all = shortcuts.into_iter().map(|(key, command)| (key, command, false)).collect();
        self.set_paused(paused);
    }

    fn let_go(&self) {
        let ours = self.all.iter().enumerate().filter(|(_, (.., ours))| *ours);
        ours.for_each(|(id, _)| hotkey::unregister(&self.window, id as i32));
    }

    /// Takes every shortcut, or while `paused` only those that work then, and lets go of the others. Says which another
    /// program has, and goes on with the rest.
    pub fn set_paused(&mut self, paused: bool) {
        for (id, (key, command, ours)) in self.all.iter_mut().enumerate() {
            let wanted = !paused || command.works_paused();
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

    /// The command of a shortcut that arrived; None when its key is only held down still.
    pub fn pressed(&mut self, id: i32) -> Option<Command> {
        // First: with only the modifiers seen, the program in front would open its menu when they are let go, and
        // Windows would change the keyboard layout after Alt+Shift.
        keyboard::tap(vk::MASK);
        // One may still be on its way while it is let go of.
        let (key, command, _) = *self.all.get(usize::try_from(id).ok()?).filter(|(.., ours)| *ours)?;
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

impl Drop for Shortcuts {
    fn drop(&mut self) {
        self.let_go();
    }
}
