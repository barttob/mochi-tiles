//! The plan role: which open windows Mochi Tiles would take, and where it would put them. Only looks.

use mochi_core::geometry::Rect;
use mochi_windows::paint::render_png;
use tiles_core::Id;
use tiles_core::config::{Config, Treat};
use tiles_core::why::Reason;
use tiles_windows::desktops::Desktops;

use crate::args::Plan;
use crate::found::{self, Found, name};
use crate::memory;
use crate::view::{self, Tile};

/// How wide the picture is, DIPs.
const PICTURE: f32 = 960.0;

pub fn run(options: &Plan, config: &Config) -> Result<(), String> {
    let screens = found::monitors();
    let mut config = config.clone();
    if let Some(layout) = options.layout {
        config.layout.default = layout;
        config.workspaces.values_mut().for_each(|own| own.layout = None);
    }
    // Another layout is asked for to see it, and not what was there before.
    let last = if options.layout.is_none() { memory::read(None) } else { None };
    let (world, found) = found::as_if_started(&screens, &config, last.as_deref(), &Desktops::new())?;
    let places = world.places();
    for (number, (screen, windows)) in screens.iter().zip(&found).enumerate() {
        let focused = world.desks()[number].workspace.focused();
        let tile = |window: &Found| {
            let id = window.id.raw();
            let tiled = |other: Id| other == id && !world.is_floating(id);
            let rect = places.iter().find(|(other, _)| tiled(*other))?.1;
            Some(Tile { rect, name: name(&window.exe), focused: focused == Some(id) })
        };
        let tiles: Vec<Option<Tile>> = windows.iter().map(tile).collect();
        println!("screen {} ({} at {}%)", number + 1, place(screen.work), screen.dpi * 100 / 96);
        for (window, tile) in windows.iter().zip(&tiles) {
            let to = match (tile, window.treat) {
                (Some(tile), _) => place(tile.rect) + &too_small(world.smallest(window.id.raw()), tile.rect),
                (None, _) if world.is_out_of_view(window.id.raw()) => "out of view".into(),
                (None, _) if world.holds(window.id.raw()) && !world.in_sight(window.id.raw()) => {
                    let on = world.workspace_of(window.id.raw());
                    let on = on.map(|workspace| world.full(&workspace.name)).unwrap_or_default();
                    format!("on workspace {on}")
                }
                (None, Treat::Float) => "floats where it is".into(),
                (None, Treat::Tile) if window.reason == Reason::NoRoom => "floats, for want of room".into(),
                (None, Treat::Tile) => "floats".into(),
                (None, Treat::Ignore) => "left alone".into(),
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
fn too_small((width, height): (i32, i32), tile: Rect) -> String {
    if width <= tile.width && height <= tile.height {
        return String::new();
    }
    format!(" (stays {}×{})", width.max(tile.width), height.max(tile.height))
}

fn place(r: Rect) -> String {
    format!("{}×{} at {}, {}", r.width, r.height, r.x, r.y)
}
