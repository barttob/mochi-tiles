//! What Windows has: its screens as the world knows them, and what a window is and the settings say to do with it.

use std::collections::HashMap;

use mochi_core::geometry::Rect;
use mochi_windows::monitors::{self, Monitor};
use mochi_windows::toplevel::{self, AppWindow, WindowId};
use mochi_windows::{placement, process, tasks};
use tiles_core::Id;
use tiles_core::arrangement::{self, Kept};
use tiles_core::config::{Config, Opening, Traits, Treat, program};
use tiles_core::why::Reason;
use tiles_core::world::{Screen, World};
use tiles_windows::desktops::{Desktops, On};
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
    /// What else a rule says of it when it opens.
    pub opening: Opening,
    /// Where it is now, as seen.
    pub place: Rect,
}

/// Looks at a window; None for those that are not windows of a program, are out of sight or have no title yet, and with
/// `only` for those of other programs.
pub fn examine(id: WindowId, config: &Config, only: Option<&str>, desktops: &Desktops) -> Option<Found> {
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
    let traits = Traits { exe: &exe, title: &title, class: &class, topmost: now.topmost, fixed };
    let (treat, reason) =
        if desktops.of(id) == On::All { (Treat::Ignore, Reason::Everywhere) } else { config.treat(traits) };
    let opening = config.opening(traits);
    Some(Found { id, treat, reason, opening, place: placement::frame(id)?, exe, title })
}

/// What to do with a window by the settings there were and by the new ones; also of a minimised one. None when it is gone.
pub fn compare(id: WindowId, old: &Config, new: &Config) -> Option<[(Treat, Reason); 2]> {
    let AppWindow { title, class, .. } = AppWindow::of(id);
    let (exe, topmost) = (tasks::identity(id)?.exe, state::look(id).ok()?.topmost);
    let traits = Traits { exe: &exe, title: &title, class: &class, topmost, fixed: !limits::is_resizable(id) };
    Some([old, new].map(|config| config.treat(traits)))
}

/// The process a window belongs to, and when that started.
pub fn owner(id: WindowId) -> Option<(u32, u64)> {
    let pid = AppWindow::of(id).pid;
    Some((pid, process::start_time(pid).ok()?))
}

/// What the last run left.
pub struct Before {
    /// By the id of their virtual desktop. Any of them may be missing.
    pub worlds: HashMap<String, World>,
    pub kept: HashMap<Id, Kept>,
    /// Why the windows are tiled or float.
    pub reasons: HashMap<Id, Reason>,
}

/// Goes on with the arrangement of the last run: with the windows that are still there, unless the settings now say to
/// leave them alone. None when it cannot be read.
pub fn go_on(
    text: &str,
    config: &Config,
    only: Option<&str>,
    monitors: &[Monitor],
    desktops: &Desktops,
) -> Option<Before> {
    let Some((worlds, windows)) = arrangement::read(text, config) else {
        eprintln!("mochi-tiles: the arrangement of the last run cannot be read; starting without it");
        return None;
    };
    let mut before = Before { worlds: HashMap::new(), kept: HashMap::new(), reasons: HashMap::new() };
    for (desktop, world) in worlds {
        let desktop = desktops.known_as(&desktop);
        if desktops.has(desktop) {
            let world = go_on_with(world, desktop, &windows, &mut before, (config, only, monitors, desktops));
            before.worlds.insert(desktop.into(), world);
        }
    }
    Some(before)
}

/// Goes on with the world of one virtual desktop, and notes in `before` what is known of its windows.
fn go_on_with(
    mut world: World,
    desktop: &str,
    windows: &[Kept],
    before: &mut Before,
    (config, only, monitors, desktops): (&Config, Option<&str>, &[Monitor], &Desktops),
) -> World {
    let mut minimised = HashMap::new();
    let mut anew = Vec::new();
    for mut old in windows.iter().copied() {
        let window = WindowId::from_raw(old.id);
        if !world.holds(old.id) || owner(window) != Some((old.pid, old.started)) {
            continue;
        }
        let Ok(now) = state::look(window) else { continue };
        let is_in_sight = match desktops.of(window) {
            On::Shown if desktop == desktops.shown() => tasks::is_app(window),
            // Windows covers it with its desktop.
            On::Other(on) if desktop == on => now.visible,
            _ => continue,
        };
        let Some([(treat, reason), _]) = compare(window, config, config) else { continue };
        if treat == Treat::Ignore || !is_asked(window, only) || !now.minimised && !is_in_sight {
            continue;
        }
        if treat != old.said && now.minimised {
            // It is new when it comes back, as while the program runs.
            continue;
        }
        if treat != old.said {
            anew.push((old.id, treat));
            (old.said, old.since) = (treat, None);
        }
        minimised.insert(old.id, now.minimised);
        world.set_smallest(old.id, limits::smallest(window).unwrap_or_default());
        before.reasons.insert(old.id, old.since.unwrap_or(reason));
        before.kept.insert(old.id, old);
    }
    world.keep(|id| minimised.get(&id).copied());
    world.set_screens(screens(monitors));
    for (id, treat) in anew {
        match placement::frame(WindowId::from_raw(id)) {
            Some(place) if treat == Treat::Float => world.float(id, place),
            _ => {
                if !world.tile(id) {
                    before.reasons.insert(id, Reason::NoRoom);
                }
            }
        }
    }
    for (id, reason) in &before.reasons {
        if *reason == Reason::NoRoom {
            world.wait_for_room(*id);
        }
    }
    world
}

/// Whether the window is of the program that `only` names, if it names any.
fn is_asked(id: WindowId, only: Option<&str>) -> bool {
    let is = |only: &str| tasks::identity(id).is_some_and(|own| program(only).eq_ignore_ascii_case(program(&own.exe)));
    only.is_none_or(is)
}

/// What counts of a rule for a window that was open before Mochi Tiles: its workspace, but the user has put it where it is and
/// looks at another one.
pub fn at_start(opening: &Opening) -> Opening {
    let Opening { workspace, pinned, .. } = opening;
    Opening { quiet: workspace.is_some(), workspace: workspace.clone(), pinned: *pinned, ..Opening::default() }
}

/// What would come of the windows that are open now if Mochi Tiles started, after a run that
/// left `last`: the world, and what was found on each of
/// `screens`. Changes nothing.
pub fn as_if_started(
    monitors: &[Monitor],
    config: &Config,
    last: Option<&str>,
    desktops: &Desktops,
) -> Result<(World, Vec<Vec<Found>>), String> {
    let new = World::new(screens(monitors), config).ok_or("there is no screen")?;
    let before = last.and_then(|last| go_on(last, config, None, monitors, desktops));
    let (mut world, reasons) = match before {
        Some(Before { mut worlds, reasons, .. }) => (worlds.remove(desktops.shown()).unwrap_or(new), reasons),
        None => (new, HashMap::new()),
    };
    // From the back, so that the windows open as if one after another.
    let mut windows = tasks::switch_windows(None);
    windows.reverse();
    let mut found: Vec<Vec<Found>> = monitors.iter().map(|_| Vec::new()).collect();
    for window in windows.into_iter().filter(|window| !window.minimised) {
        let Some(on) = monitors::of_window(window.id) else { continue };
        let Some(at) = monitors.iter().position(|screen| screen.name == on.name) else { continue };
        let Some(mut window) = examine(window.id, config, None, desktops) else { continue };
        let id = window.id.raw();
        if world.holds(id) {
            window.reason = reasons.get(&id).copied().unwrap_or(window.reason);
        } else if window.treat != Treat::Ignore {
            world.set_smallest(id, limits::smallest(window.id).unwrap_or_default());
            let how = at_start(&window.opening);
            if world.open_as(id, &on.name, window.place, window.treat == Treat::Float, &how) {
                window.reason = Reason::NoRoom;
            }
        }
        found[at].push(window);
    }
    if let Some(front) = toplevel::foreground() {
        world.show_window(front.raw());
        world.focus(front.raw());
    }
    Ok((world, found))
}

/// A program's name without folder and `.exe`.
pub fn name(exe: &str) -> String {
    let path = std::path::Path::new(exe);
    path.file_stem().map_or_else(|| "?".into(), |stem| stem.to_string_lossy().into_owned())
}
