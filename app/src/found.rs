//! What Windows has: its screens as the world knows them, and what a window is and the settings say to do with it.

use mochi_core::geometry::Rect;
use mochi_windows::monitors::{self, Monitor};
use mochi_windows::toplevel::{self, AppWindow, WindowId};
use mochi_windows::{placement, tasks};
use tiles_core::config::{Config, Traits, Treat, program};
use tiles_core::why::Reason;
use tiles_core::world::{Screen, World};
use tiles_windows::screens::key;
use tiles_windows::{limits, state};

/// Every screen in the order of their numbers in the settings: the main one, then from left to right.
pub fn monitors() -> Vec<Monitor> {
    let mut all = monitors::all();
    all.sort_by_key(|m| (!m.primary, m.rect.x, m.rect.y));
    all
}

pub fn screens(monitors: &[Monitor]) -> Vec<Screen> {
    let screen = |m: &Monitor| Screen { name: m.name.clone(), key: key(&m.name), work: m.work, scale: m.scale() };
    monitors.iter().map(screen).collect()
}

pub struct Found {
    pub id: WindowId,
    /// The program's full path.
    pub exe: String,
    pub title: String,
    pub treat: Treat,
    pub reason: Reason,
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
    let fixed = !limits::is_resizable(id);
    let (treat, reason) = config.treat(Traits { exe: &exe, title: &title, class: &class, topmost: now.topmost, fixed });
    Some(Found { id, treat, reason, place: placement::frame(id)?, exe, title })
}

/// What to do with a window by the settings there were and by the new ones; also of a minimised one. None when it is gone.
pub fn compare(id: WindowId, old: &Config, new: &Config) -> Option<[(Treat, Reason); 2]> {
    let AppWindow { title, class, .. } = AppWindow::of(id);
    let (exe, topmost) = (tasks::identity(id)?.exe, state::look(id).ok()?.topmost);
    let traits = Traits { exe: &exe, title: &title, class: &class, topmost, fixed: !limits::is_resizable(id) };
    Some([old, new].map(|config| config.treat(traits)))
}

/// What would come of the windows that are open now if Mochi Tiles started: the world, and what was found on each of
/// `screens`. Changes nothing.
pub fn as_if_started(monitors: &[Monitor], config: &Config) -> Result<(World, Vec<Vec<Found>>), String> {
    let mut world = World::new(screens(monitors), config).ok_or("there is no screen")?;
    // From the back, so that the windows open as if one after another.
    let mut windows = tasks::switch_windows(None);
    windows.reverse();
    let mut found: Vec<Vec<Found>> = monitors.iter().map(|_| Vec::new()).collect();
    for window in windows.into_iter().filter(|window| !window.minimised) {
        let Some(on) = monitors::of_window(window.id) else { continue };
        let Some(at) = monitors.iter().position(|screen| screen.name == on.name) else { continue };
        let Some(mut window) = examine(window.id, config, None) else { continue };
        if window.treat != Treat::Ignore {
            let id = window.id.raw();
            world.set_smallest(id, limits::smallest(window.id).unwrap_or_default());
            if world.open(id, &on.name, window.place, window.treat == Treat::Float) {
                window.reason = Reason::NoRoom;
            }
        }
        found[at].push(window);
    }
    if let Some(front) = toplevel::foreground() {
        world.focus(front.raw());
    }
    Ok((world, found))
}

/// A program's name without folder and `.exe`.
pub fn name(exe: &str) -> String {
    let path = std::path::Path::new(exe);
    path.file_stem().map_or_else(|| "?".into(), |stem| stem.to_string_lossy().into_owned())
}
