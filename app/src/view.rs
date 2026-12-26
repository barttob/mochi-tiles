//! How things are drawn: a screen of tiled windows small, for plans and the layouts' pictures, and what says that a mode is on.
//! Pure.

use mochi_core::geometry::Rect;
use mochi_glaze::{TextSize, Theme};
use mochi_ui::{DrawOp, Font, Measure, RectF};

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

/// The tab of a group in a picture: its title, and whether its program asks for attention.
pub type Tab = (String, bool);

/// The tabs of a group, `width` by `height` DIPs, with the `shown` one lit and the one under the pointer a little.
pub fn tabs(
    tabs: &[Tab],
    shown: usize,
    under: Option<usize>,
    (width, height): (f32, f32),
    theme: &Theme,
) -> Vec<DrawOp> {
    const EDGE: f32 = 3.0;
    const PAD: f32 = 10.0;
    const DOT: f32 = 6.0;
    let p = &theme.palette;
    let bounds = RectF::new(0.0, 0.0, width, height);
    let mut ops = DrawOp::wash(bounds, tab_radius(theme, height), theme);
    let each = width / tabs.len().max(1) as f32;
    for (at, (title, asks)) in tabs.iter().enumerate() {
        let rect = RectF::new(at as f32 * each, 0.0, each, height).inset(EDGE);
        let radius = (tab_radius(theme, height) - EDGE).max(0.0);
        let fill = match under {
            _ if at == shown => Some(p.accent.with_alpha(40)),
            Some(under) if under == at => Some(p.raised.with_alpha(17)),
            _ => None,
        };
        ops.extend(fill.map(|colour| DrawOp::Fill { rect, radius, colour }));
        let mut text = RectF::new(rect.x + PAD, rect.y, (rect.w - 2.0 * PAD).max(0.0), rect.h);
        if *asks {
            let dot = RectF::new(text.x, rect.y + (rect.h - DOT) / 2.0, DOT, DOT);
            ops.push(DrawOp::Fill { rect: dot, radius: DOT / 2.0, colour: p.accent });
            text = RectF::new(text.x + DOT + 6.0, text.y, (text.w - DOT - 6.0).max(0.0), text.h);
        }
        let colour = if at == shown { p.text } else { p.text_muted };
        let font = Font { family: theme.font.clone(), size: theme.text_size(TextSize::Body), bold: at == shown };
        ops.push(DrawOp::Text { rect: text, text: title.clone(), font, colour, centre: true });
    }
    ops
}

pub fn tab_radius(theme: &Theme, height: f32) -> f32 {
    (theme.radius * 0.8).min(height / 2.0)
}

/// The keys that fit; a mode with more has them in its settings.
const KEYS: usize = 12;

/// The words for a mode that is on: its name, its keys and how it ends.
pub fn mode(name: &str, keys: &[String]) -> [String; 3] {
    let arrow = |key: &String| match key.as_str() {
        "Left" => "\u{2190}".into(),
        "Up" => "\u{2191}".into(),
        "Right" => "\u{2192}".into(),
        "Down" => "\u{2193}".into(),
        _ => key.clone(),
    };
    let mut shown: Vec<String> = keys.iter().take(KEYS).map(arrow).collect();
    shown.extend((keys.len() > KEYS).then(|| "\u{2026}".into()));
    let mut letters = name.chars();
    let name = letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default();
    [name, shown.join("  "), "Esc ends".into()]
}

/// Those words on a panel, and its size in DIPs, `widest` at most. The panel itself is the window's.
pub fn pill(words: &[String; 3], widest: f32, theme: &Theme, measure: &dyn Measure) -> (Vec<DrawOp>, f32, f32) {
    const EDGE: f32 = 18.0;
    const BETWEEN: f32 = 16.0;
    let p = &theme.palette;
    let looks =
        [(TextSize::Body, true, p.text), (TextSize::Body, false, p.accent), (TextSize::Caption, false, p.text_muted)];
    let height = (theme.text_size(TextSize::Body) * 1.4 + 22.0).round();
    let mut texts = Vec::new();
    let mut x = EDGE;
    for (text, (size, bold, colour)) in words.iter().zip(looks) {
        let font = Font { family: theme.font.clone(), size: theme.text_size(size), bold };
        // The end matters less than the name, and is cut first.
        let width = measure.text(text, &font).0.ceil().min((widest - EDGE - x).max(0.0));
        let rect = RectF::new(x, 0.0, width, height);
        texts.push(DrawOp::Text { rect, text: text.clone(), font, colour, centre: false });
        x += width + BETWEEN;
    }
    let bounds = RectF::new(0.0, 0.0, x - BETWEEN + EDGE, height);
    let mut ops = DrawOp::wash(bounds, theme.radius, theme);
    ops.append(&mut texts);
    ops.extend(DrawOp::border(bounds, theme.radius, theme));
    (ops, bounds.w, height)
}
