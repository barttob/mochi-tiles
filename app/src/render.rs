//! Draws every layout with one to six sample windows, and a mode, into PNG files.

use mochi_core::geometry::Rect;
use mochi_glaze::Scheme;
use mochi_ui::{DrawOp, RectF};
use mochi_windows::paint::{TextMeasurer, render_png};
use tiles_core::Id;
use tiles_core::config::Config;
use tiles_core::layout::{Layout, Room, Smallest};
use tiles_core::workspace::Workspace;

use crate::args::Render;
use crate::view::{self, Tile};

const SCREEN: Rect = Rect::new(0, 0, 2560, 1400);
const WIDTH: f32 = 720.0;
const GAP: i32 = 24;
const NAMES: [&str; 6] = ["Browser", "Editor", "Terminal", "Music", "Notes", "Chat"];

pub fn run(options: &Render) -> Result<(), String> {
    std::fs::create_dir_all(&options.out).map_err(|error| error.to_string())?;
    let theme = mochi_look::sample(if options.light { Scheme::Light } else { Scheme::Dark });
    let area = Rect::new(GAP, GAP, SCREEN.width - 2 * GAP, SCREEN.height - 2 * GAP);
    let smallest = Smallest::new();
    let room = Room { area, alone: None, gap: GAP, floor: (0, 0), smallest: &smallest };
    for layout in Layout::ALL {
        for count in [1, 2, 3, 6] {
            let mut workspace = Workspace::new("1", layout, 0.55);
            (0..count).for_each(|id| workspace.open(id as Id, None));
            let mut tiles: Vec<Tile> = Vec::new();
            for (id, rect) in workspace.places(&room) {
                let focused = workspace.focused() == Some(id);
                tiles.push(Tile { rect, name: NAMES[id as usize].into(), focused });
            }
            if layout == Layout::Monocle {
                tiles.retain(|tile| tile.focused);
            }
            let (ops, height) = view::screen(SCREEN, &tiles, WIDTH, &theme);
            let path = options.out.join(format!("{}-{count}.png", layout.name()));
            let back = Some(theme.palette.surface.with_alpha(255));
            render_png(&ops, WIDTH, height, options.scale, back, &path).map_err(|error| error.to_string())?;
            println!("{}", path.display());
        }
    }
    let measure = TextMeasurer::new().map_err(|error| error.to_string())?;
    let keys = Config::default().mode("resize").unwrap_or_default();
    let keys: Vec<String> = keys.iter().map(|(key, _)| key.to_string()).collect();
    let (mut ops, width, height) = view::pill(&view::mode("resize", &keys), WIDTH, &theme, &measure);
    let bounds = RectF::new(0.0, 0.0, width, height);
    let colour = theme.palette.surface.with_alpha(255);
    ops.insert(0, DrawOp::Fill { rect: bounds, radius: theme.radius, colour });
    let path = options.out.join("mode.png");
    render_png(&ops, width, height, options.scale, None, &path).map_err(|error| error.to_string())?;
    println!("{}", path.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_layout_paints_at_every_scale() {
        for (scale, light) in [(1.0, false), (1.5, true), (2.0, false)] {
            let out = std::env::temp_dir().join(format!("mochi-tiles-render-{}-{scale}", std::process::id()));
            run(&Render { light, scale, out: out.clone() }).unwrap();
            assert_eq!(std::fs::read_dir(&out).unwrap().count(), Layout::ALL.len() * 4 + 1);
            std::fs::remove_dir_all(&out).unwrap();
        }
    }
}
