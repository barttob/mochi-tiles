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
    /// The id of each is its place here.
    registered: Vec<(Hotkey, Command)>,
    /// Keys of shortcuts that are down since their first press.
    held: Vec<u16>,
}

impl Shortcuts {
    /// Registers these; says which another program has already, and goes on with the rest.
    pub fn register(window: Window, shortcuts: Vec<(Hotkey, Command)>) -> Self {
        let mut registered = Vec::with_capacity(shortcuts.len());
        for (key, command) in shortcuts {
            match hotkey::register(&window, registered.len() as i32, key) {
                Ok(()) => registered.push((key, command)),
                Err(_) => eprintln!("mochi-tiles: {key} for {command} is already used by another program"),
            }
        }
        Self { window, registered, held: Vec::new() }
    }

    /// The command of a shortcut that arrived; None when its key is only held down still.
    pub fn pressed(&mut self, id: i32) -> Option<Command> {
        // First: with only the modifiers seen, the program in front would open its menu when they are let go, and
        // Windows would change the keyboard layout after Alt+Shift.
        keyboard::tap(vk::MASK);
        let (key, command) = *self.registered.get(usize::try_from(id).ok()?)?;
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
        (0..self.registered.len()).for_each(|id| hotkey::unregister(&self.window, id as i32));
    }
}
