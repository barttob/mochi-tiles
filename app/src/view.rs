//! How a screen of tiled windows is drawn small, for plans and the layouts' pictures. Pure.

use mochi_core::geometry::Rect;
use mochi_glaze::{TextSize, Theme};
use mochi_ui::{DrawOp, Font, RectF};

/// A window in a picture.
#[derive(Clone, Debug)]
pub struct Tile {
    /// On the screen, pixels.
    pub rect: Rect,
    pub name: String,
    pub focused: bool,
}

/// `tiles` on `screen` drawn `width` DIPs wide, and how tall that is. The window in use has the accent's border, the
/// others the theme's quiet one, as real windows are to have.
pub fn screen(screen: Rect, tiles: &[Tile], width: f32, theme: &Theme) -> (Vec<DrawOp>, f32) {
    let scale = width / screen.width.max(1) as f32;
    let height = screen.height as f32 * scale;
    let p = &theme.palette;
    let mut ops = DrawOp::wash(RectF::new(0.0, 0.0, width, height), 0.0, theme);
    let font = |size, bold| Font { family: theme.font.clone(), size: theme.text_size(size), bold };
    for tile in tiles {
        let along = |at: i32, from: i32| (at - from) as f32 * scale;
        let (x, y) = (along(tile.rect.x, screen.x), along(tile.rect.y, screen.y));
        let rect = RectF::new(x, y, tile.rect.width as f32 * scale, tile.rect.height as f32 * scale);
        let radius = (theme.radius * 0.6).min(rect.w / 2.0).min(rect.h / 2.0);
        ops.push(DrawOp::Fill { rect, radius, colour: p.surface.with_alpha(210) });
        let (colour, line) = if tile.focused { (p.accent, 2.0) } else { (p.border, 1.0) };
        ops.push(DrawOp::Stroke { rect: rect.inset(line / 2.0), radius, colour, width: line });
        let ink = if tile.focused { p.text } else { p.text_muted };
        let name = RectF::new(rect.x + 8.0, rect.y + rect.h / 2.0 - 18.0, (rect.w - 16.0).max(0.0), 20.0);
        let body = font(TextSize::Body, tile.focused);
        ops.push(DrawOp::Text { rect: name, text: tile.name.clone(), font: body, colour: ink, centre: true });
        let size = format!("{} × {}", tile.rect.width, tile.rect.height);
        let (caption, under) = (font(TextSize::Caption, false), name.offset(0.0, 19.0));
        ops.push(DrawOp::Text { rect: under, text: size, font: caption, colour: p.text_muted, centre: true });
    }
    (ops, height)
}
