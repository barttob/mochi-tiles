//! The why role: what decided about each open window. The Mochi Tiles that runs knows; without one, what it would decide.

use std::collections::HashMap;
use std::time::Duration;

use mochi_core::geometry::Rect;
use mochi_core::json::Json;
use mochi_core::poke::{self, Fields};
use mochi_windows::monitors::Monitor;
use mochi_windows::toplevel::{self, WindowId};
use mochi_windows::{pipe, tasks, tiles};
use tiles_core::Id;
use tiles_core::config::{Config, Treat, program};
use tiles_core::why::{Facts, Reason};
use tiles_core::world::World;
use tiles_windows::desktops::Desktops;
use tiles_windows::state;

use crate::found::{self, as_if_started, examine, name};
use crate::memory;

/// How long to wait for the one that runs. It asks many programs for their names.
const ANSWER: Duration = Duration::from_secs(3);

/// What is known when somebody asks.
pub struct Known<'a> {
    pub config: &'a Config,
    pub only: Option<&'a str>,
    pub world: &'a World,
    pub desktops: &'a Desktops,
    pub reasons: &'a HashMap<Id, Reason>,
    /// What a tiled window got when it was asked to fill its tile.
    pub got: &'a dyn Fn(Id) -> Option<Rect>,
    pub covers_a_screen: &'a dyn Fn(Id) -> bool,
}

pub fn run(wanted: Option<&str>, config: impl FnOnce() -> Result<Config, String>) -> Result<(), String> {
    let fields = match pipe::send_to(&tiles::pipe_name(), "why", ANSWER) {
        Ok(line) => poke::read_reply(&line)?,
        // The shared crate's words for a pipe that is not there.
        Err(error) if error == "Mochi is not running" => {
            let fields = would(&config()?)?;
            println!("Mochi Tiles does not run. If it did:\n");
            fields
        }
        Err(error) => return Err(error),
    };
    let mut any = false;
    for (key, value) in &fields {
        if key == "note" {
            println!("{}\n", value.as_str().unwrap_or_default());
        }
        for window in value.items() {
            let text = |key| window.get(key).and_then(Json::as_str).unwrap_or_default();
            if wanted.is_some_and(|wanted| !program(wanted).eq_ignore_ascii_case(program(text("program")))) {
                continue;
            }
            any = true;
            println!("{}  {}", text("program"), text("title"));
            let says = window.get("says").map(Json::items).unwrap_or_default();
            says.iter().filter_map(Json::as_str).for_each(|line| println!("    {line}"));
        }
    }
    match wanted {
        Some(wanted) if !any => Err(format!("{wanted} has no window open")),
        _ => Ok(()),
    }
}

fn would(config: &Config) -> Result<Fields, String> {
    let monitors = found::monitors();
    let desktops = Desktops::new();
    let (world, found) = as_if_started(&monitors, config, memory::read(None).as_deref(), &desktops)?;
    let reasons = found.iter().flatten().map(|window| (window.id.raw(), window.reason)).collect();
    let covers = |id| {
        let window = WindowId::from_raw(id);
        let maximised = state::look(window).is_ok_and(|now| now.maximised);
        !maximised && mochi_windows::placement::frame(window).is_some_and(|place| covers_a_screen(&monitors, &place))
    };
    let known = Known {
        config,
        only: None,
        world: &world,
        desktops: &desktops,
        reasons: &reasons,
        got: &|_| None,
        covers_a_screen: &covers,
    };
    Ok(answer(&known, None))
}

/// Whether something reaches over a whole screen, taskbar and all.
pub fn covers_a_screen(monitors: &[Monitor], place: &Rect) -> bool {
    let covers = |screen: &Rect| {
        place.x <= screen.x
            && place.y <= screen.y
            && place.right() >= screen.right()
            && place.bottom() >= screen.bottom()
    };
    monitors.iter().any(|monitor| covers(&monitor.rect))
}

/// All open windows from front to back, with what is to be said of each. A terminal that asks is in front itself, so the
/// window meant is mostly the second.
pub fn answer(known: &Known, note: Option<&str>) -> Fields {
    let front = toplevel::foreground().map(toplevel::root_owner);
    let mut windows = tasks::switch_windows(None);
    // Those that stay on top come first otherwise.
    windows.sort_by_key(|window| Some(window.id) != front);
    let windows = windows.into_iter().map(|window| {
        let mut says = facts(known, window.id).say();
        if known.world.is_urgent(window.id.raw()) {
            says.push("its program asks for attention".into());
        }
        let says = says.into_iter().map(Json::String).collect();
        let exe = tasks::identity(window.id).map(|identity| identity.exe).unwrap_or_default();
        Json::Object(vec![
            ("program".into(), Json::String(name(&exe))),
            ("title".into(), Json::String(toplevel::AppWindow::of(window.id).title)),
            ("says".into(), Json::Array(says)),
        ])
    });
    let mut out: Fields = note.map(|note| ("note".into(), Json::String(note.into()))).into_iter().collect();
    out.push(("windows".into(), Json::Array(windows.collect())));
    out
}

fn facts(known: &Known, window: WindowId) -> Facts {
    let Known { config, only, world, desktops, reasons, .. } = *known;
    let id = window.raw();
    if state::look(window).is_ok_and(|now| now.minimised) {
        return Facts::Minimised;
    }
    if let Some(workspace) = world.workspace_of(id).filter(|_| !world.in_sight(id)) {
        return Facts::Hidden(workspace.name.clone());
    }
    if !world.in_sight(id) {
        return match (examine(window, config, None, desktops), examine(window, config, only, desktops)) {
            (Some(_), None) => Facts::NotAsked,
            (_, Some(found)) if found.treat == Treat::Ignore => Facts::Ignored(found.reason),
            _ => Facts::NotOne,
        };
    }
    let reason = reasons.get(&id).copied().unwrap_or(Reason::Ordinary);
    let desk = world.desks().iter().find(|desk| desk.workspace.holds(id));
    let tile = world.places().into_iter().find(|(other, _)| *other == id).map(|(_, place)| place);
    match (desk, tile) {
        _ if (known.covers_a_screen)(id) => Facts::CoversScreen,
        _ if world.is_fullscreen(id) => Facts::Fullscreen,
        _ if world.is_floating(id) => Facts::Floats(reason),
        (Some(desk), Some(tile)) => Facts::Tiled {
            layout: desk.workspace.layout,
            tile,
            at: (known.got)(id),
            smallest: world.smallest(id),
            reason,
        },
        _ => Facts::NotOne,
    }
}
