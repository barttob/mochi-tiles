//! What Windows has: its screens as the world knows them, and what a window is and the settings say to do with it.

use mochi_core::geometry::Rect;
use mochi_windows::monitors::Monitor;
use mochi_windows::toplevel::{AppWindow, WindowId};
use mochi_windows::{placement, tasks};
use tiles_core::config::{Config, Traits, Treat, program};
use tiles_core::world::Screen;
use tiles_windows::{limits, state};

pub fn screens(monitors: &[Monitor]) -> Vec<Screen> {
    let screen = |m: &Monitor| Screen { name: m.name.clone(), work: m.work, scale: m.scale() };
    monitors.iter().map(screen).collect()
}

pub struct Found {
    pub id: WindowId,
    /// The program's full path.
    pub exe: String,
    pub title: String,
    pub treat: Treat,
    /// Where it is now, as seen.
    pub place: Rect,
}

/// Looks at a window; None for those that are not windows of a program, are out of sight or have no title yet, and with
/// `only` for those of other programs.
pub fn examine(id: WindowId, config: &Config, only: Option<&str>) -> Option<Found> {
    if !tasks::is_app(id) {
        return None;
    }
    let AppWindow { title, class, .. } = AppWindow::of(id);
    if title.is_empty() {
        return None;
    }
    let now = state::look(id).ok().filter(|now| !now.minimised)?;
    // The shell's own windows have no identity.
    let exe = tasks::identity(id)?.exe;
    if only.is_some_and(|only| !program(only).eq_ignore_ascii_case(program(&exe))) {
        return None;
    }
    let traits =
        Traits { exe: &exe, title: &title, class: &class, topmost: now.topmost, fixed: !limits::is_resizable(id) };
    let treat = config.treat(traits);
    Some(Found { id, treat, place: placement::frame(id)?, exe, title })
}
