//! The plan role: which open windows Mochi Tiles would take, and where it would put them. Only looks.

use mochi_core::geometry::Rect;
use mochi_windows::monitors;
use mochi_windows::paint::render_png;
use mochi_windows::placement;
use mochi_windows::tasks;
use mochi_windows::toplevel::{self, AppWindow, WindowId};
use tiles_core::config::{Config, Traits, Treat};
use tiles_core::world::{Screen, World};
use tiles_windows::limits;

use crate::args::Plan;
use crate::view::{self, Tile};

/// How wide the picture is, DIPs.
const PICTURE: f32 = 960.0;

struct Found {
    id: WindowId,
    exe: String,
    title: String,
    treat: Treat,
}

pub fn run(options: &Plan, config: &Config) -> Result<(), String> {
    let screens = monitors::all();
    let mut config = config.clone();
    config.layout.default = options.layout.unwrap_or(config.layout.default);
    let known =
        screens.iter().map(|screen| Screen { name: screen.name.clone(), work: screen.work, scale: screen.scale() });
    let mut world = World::new(known.collect(), &config).ok_or("there is no screen")?;
    // From the back, so that the windows open as if one after another.
    let mut windows = tasks::switch_windows(None);
    windows.reverse();
    let mut found: Vec<Vec<Found>> = screens.iter().map(|_| Vec::new()).collect();
    for window in windows.into_iter().filter(|window| !window.minimised) {
        let Some(on) = monitors::of_window(window.id) else { continue };
        let Some(at) = screens.iter().position(|screen| screen.name == on.name) else { continue };
        // The shell's own windows have no identity.
        let Some(app) = tasks::identity(window.id) else { continue };
        let class = AppWindow::of(window.id).class;
        let treat = config.treat(Traits {
            exe: &app.exe,
            title: &window.title,
            class: &class,
            topmost: window.topmost,
            fixed: !limits::is_resizable(window.id),
        });
        // Without a place it is gone by now.
        let Some(own) = placement::frame(window.id) else { continue };
        if treat != Treat::Ignore {
            world.open(window.id.raw(), &on.name, (treat == Treat::Float).then_some(own));
        }
        found[at].push(Found { id: window.id, exe: app.exe, title: window.title, treat });
    }
    if let Some(front) = toplevel::foreground() {
        world.focus(front.raw());
    }
    let places = world.places();
    for (number, (screen, windows)) in screens.iter().zip(&found).enumerate() {
        let focused = world.desks()[number].workspace.focused();
        let tile = |window: &Found| {
            let id = window.id.raw();
            let rect = places.iter().find(|(other, _)| *other == id && window.treat == Treat::Tile)?.1;
            Some(Tile { rect, name: name(&window.exe), focused: focused == Some(id) })
        };
        let tiles: Vec<Option<Tile>> = windows.iter().map(tile).collect();
        println!("screen {} ({} at {}%)", number + 1, place(screen.work), screen.dpi * 100 / 96);
        for (window, tile) in windows.iter().zip(&tiles) {
            let to = match (tile, window.treat) {
                (Some(tile), _) => place(tile.rect) + &too_small(window.id, tile.rect),
                (None, Treat::Float) => "floats where it is".into(),
                (None, _) => "left alone".into(),
            };
            println!("  {to:<28} {}  {}", name(&window.exe), window.title);
        }
        if number == 0
            && let Some(path) = &options.picture
        {
            let tiles: Vec<Tile> = tiles.into_iter().flatten().collect();
            let theme = mochi_look::quick();
            let (ops, height) = view::screen(screen.work, &tiles, PICTURE, &theme);
            let back = Some(theme.palette.surface.with_alpha(255));
            render_png(&ops, PICTURE, height, 1.0, back, path).map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

/// What to add for a window that will not become as small as its tile.
fn too_small(id: WindowId, tile: Rect) -> String {
    match limits::smallest(id) {
        Some((width, height)) if width > tile.width || height > tile.height => {
            format!(" (stays {}×{})", width.max(tile.width), height.max(tile.height))
        }
        _ => String::new(),
    }
}

fn place(r: Rect) -> String {
    format!("{}×{} at {}, {}", r.width, r.height, r.x, r.y)
}

fn name(exe: &str) -> String {
    let path = std::path::Path::new(exe);
    path.file_stem().map_or_else(|| "?".into(), |stem| stem.to_string_lossy().into_owned())
}
