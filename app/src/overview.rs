//! A picture of every workspace, to choose one from: how it is drawn, what its keys do, and the window that shows it, in a process of its
//! own (overlay.rs).

use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;

use mochi_core::geometry::Rect;
use mochi_core::json::Json;
use mochi_core::keys::vk;
use mochi_core::poke;
use mochi_core::snap::Dir;
use mochi_glaze::{TextSize, Theme};
use mochi_ui::{DrawOp, Font, RectF};
use mochi_windows::composition::{Compositor, Fill, Layer};
use mochi_windows::paint::Painter;
use mochi_windows::thumbnails::Previews;
use mochi_windows::toplevel;
use mochi_windows::window::{self, MouseButton, Window, WindowEvent, WindowKind, WindowSpec};
use tiles_core::Id;
use tiles_core::layout::beside;
use tiles_core::world::Sight;

const EDGE: f32 = 40.0;
const GAP: f32 = 24.0;
/// The line with the name under each picture.
const NAME: f32 = 30.0;
/// The largest share of the screen that one takes, or a single one would look like the screen itself.
const MOST: f32 = 0.45;

/// What came of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choice {
    Workspace(String),
    Window(Id),
    /// Closed with Escape: back to the window before.
    Back,
    /// Something else came to the front.
    Left,
}

impl Choice {
    fn line(&self) -> String {
        match self {
            Self::Workspace(name) => format!("workspace {name}"),
            Self::Window(id) => format!("window {id}"),
            Self::Back => "back".into(),
            Self::Left => "left".into(),
        }
    }

    pub fn parse(line: &str) -> Option<Self> {
        match line.split_once(' ') {
            Some(("workspace", name)) => Some(Self::Workspace(name.into())),
            Some(("window", id)) => id.parse().ok().map(Self::Window),
            None if line == "back" => Some(Self::Back),
            None if line == "left" => Some(Self::Left),
            _ => None,
        }
    }
}

/// Where each picture is, DIPs, without its name: all as large as they fit into `size`, in rows.
fn arrange(sights: &[Sight], (width, height): (f32, f32)) -> Vec<RectF> {
    let count = sights.len().max(1);
    let shape = |sight: &Sight| sight.work.width.max(1) as f32 / sight.work.height.max(1) as f32;
    let fit = |sight: &Sight, (w, h): (f32, f32)| {
        let high = h.min(w / shape(sight));
        (high * shape(sight), high)
    };
    let cell = |columns: usize| {
        let rows = count.div_ceil(columns);
        let w = (width - 2.0 * EDGE - GAP * (columns - 1) as f32) / columns as f32;
        let h = (height - 2.0 * EDGE - GAP * (rows - 1) as f32) / rows as f32 - NAME;
        (w.min(width * MOST).max(1.0), h.min(height * MOST).max(1.0))
    };
    let area = |columns: &usize| sights.iter().map(|sight| fit(sight, cell(*columns))).map(|(w, h)| w * h).sum::<f32>();
    let columns = (1..=count).max_by(|a, b| area(a).total_cmp(&area(b))).unwrap_or(1);
    let (w, h) = cell(columns);
    let rows = count.div_ceil(columns);
    let top = (height - rows as f32 * (h + NAME) - (rows - 1) as f32 * GAP) / 2.0;
    let place = |(at, sight): (usize, &Sight)| {
        let (row, column) = (at / columns, at % columns);
        let in_row = if row + 1 == rows { count - row * columns } else { columns };
        let start = (width - in_row as f32 * w - (in_row - 1) as f32 * GAP) / 2.0;
        let (own_w, own_h) = fit(sight, (w, h));
        let x = start + column as f32 * (w + GAP) + (w - own_w) / 2.0;
        RectF::new(x, top + row as f32 * (h + NAME + GAP) + (h - own_h) / 2.0, own_w, own_h)
    };
    sights.iter().enumerate().map(place).collect()
}

/// What is drawn, and where each workspace and each window is in it.
pub struct Look {
    pub ops: Vec<DrawOp>,
    pub cards: Vec<RectF>,
    /// Those in front last.
    windows: Vec<(Id, RectF)>,
}

pub fn look(sights: &[Sight], chosen: usize, size: (f32, f32), theme: &Theme) -> Look {
    let p = &theme.palette;
    let screens = sights.iter().map(|sight| sight.screen).max().unwrap_or(1);
    let font = |size, bold| Font { family: theme.font.clone(), size: theme.text_size(size), bold };
    let mut ops = DrawOp::wash(RectF::new(0.0, 0.0, size.0, size.1), 0.0, theme);
    let cards = arrange(sights, size);
    let mut windows = Vec::new();
    for (at, (sight, card)) in sights.iter().zip(&cards).enumerate() {
        let radius = theme.radius * 0.6;
        let fill = if at == chosen { p.accent.with_alpha(40) } else { p.raised.with_alpha(12) };
        ops.push(DrawOp::Fill { rect: *card, radius, colour: fill });
        if at == chosen {
            ops.push(DrawOp::Stroke { rect: card.inset(-1.0), radius: radius + 1.0, colour: p.focus, width: 2.0 });
        }
        let scale = card.w / sight.work.width.max(1) as f32;
        for (id, place) in &sight.windows {
            let rect = RectF::new(
                card.x + (place.x - sight.work.x) as f32 * scale,
                card.y + (place.y - sight.work.y) as f32 * scale,
                place.width as f32 * scale,
                place.height as f32 * scale,
            );
            // One that sticks out would lie on the workspace beside.
            let (x, y) = (rect.x.max(card.x), rect.y.max(card.y));
            let rect = RectF::new(x, y, rect.right().min(card.right()) - x, rect.bottom().min(card.bottom()) - y);
            if rect.w < 2.0 || rect.h < 2.0 {
                continue;
            }
            // Seen until Windows has a picture of the window, and where it has none.
            ops.push(DrawOp::Fill { rect, radius: 2.0, colour: p.surface.with_alpha(255) });
            ops.push(DrawOp::Stroke { rect, radius: 2.0, colour: p.raised.with_alpha(40), width: 1.0 });
            ops.push(DrawOp::Thumbnail { rect, window: *id });
            windows.push((*id, rect));
        }
        let mut name = sight.label.clone();
        if screens > 1 {
            name += &format!("  \u{b7}  screen {}", sight.screen);
        }
        if sight.windows.is_empty() {
            name += "  \u{b7}  empty";
        }
        let line = RectF::new(card.x, card.bottom() + 4.0, card.w, NAME - 4.0);
        let colour = if at == chosen { p.text } else { p.text_muted };
        ops.push(DrawOp::Text {
            rect: line,
            text: name,
            font: font(TextSize::Body, sight.in_use),
            colour,
            centre: true,
        });
        if sight.urgent {
            let dot = RectF::new(card.right() - 12.0, line.y + line.h / 2.0 - 4.0, 8.0, 8.0);
            ops.push(DrawOp::Fill { rect: dot, radius: 4.0, colour: p.accent });
        }
    }
    Look { ops, cards, windows }
}

#[derive(Debug, PartialEq)]
enum Effect {
    /// Lights up another one.
    Choose(usize),
    Done(Choice),
    Nothing,
}

/// What a key does. Digits go to that workspace, also when there is none yet.
fn key(sights: &[Sight], cards: &[RectF], chosen: usize, key: u16) -> Effect {
    const RETURN: u16 = 0x0D;
    const ARROWS: [(u16, Dir); 4] = [(0x25, Dir::Left), (0x26, Dir::Up), (0x27, Dir::Right), (0x28, Dir::Down)];
    if let Some((_, dir)) = ARROWS.iter().find(|(arrow, _)| *arrow == key) {
        let place = |(at, r): (usize, &RectF)| (at as Id, Rect::new(r.x as i32, r.y as i32, r.w as i32, r.h as i32));
        let places: Vec<(Id, Rect)> = cards.iter().enumerate().map(place).collect();
        return beside(&places, chosen as Id, *dir, &[]).map_or(Effect::Nothing, |at| Effect::Choose(at as usize));
    }
    match key {
        vk::ESCAPE => Effect::Done(Choice::Back),
        vk::TAB if !sights.is_empty() => Effect::Choose((chosen + 1) % sights.len()),
        RETURN => sights.get(chosen).map_or(Effect::Nothing, |s| Effect::Done(Choice::Workspace(s.name.clone()))),
        digit @ 0x31..=0x39 => Effect::Done(Choice::Workspace((digit - 0x30).to_string())),
        _ => Effect::Nothing,
    }
}

/// What is at a point: a window before the workspace it is on.
fn at(sights: &[Sight], look: &Look, (x, y): (f32, f32)) -> Option<(usize, Choice)> {
    let is_in = |r: &RectF| x >= r.x && x < r.right() && y >= r.y && y < r.bottom();
    let card = look.cards.iter().position(|card| is_in(&RectF::new(card.x, card.y, card.w, card.h + NAME)))?;
    let window = look.windows.iter().rev().find(|(_, rect)| is_in(rect)).map(|(id, _)| Choice::Window(*id));
    Some((card, window.unwrap_or_else(|| Choice::Workspace(sights[card].name.clone()))))
}

pub fn told(sights: &[Sight]) -> Json {
    fn numbers<const N: usize>(values: [i64; N]) -> Json {
        Json::Array(values.map(|value| Json::Number(value.to_string())).into())
    }
    let rect = |r: Rect| [r.x, r.y, r.width, r.height].map(i64::from);
    let one = |sight: &Sight| {
        let window = |(id, place): &(Id, Rect)| {
            let [x, y, w, h] = rect(*place);
            numbers([*id as i64, x, y, w, h])
        };
        poke::object([
            ("name", poke::text(&sight.name)),
            ("label", poke::text(&sight.label)),
            ("screen", Json::Number(sight.screen.to_string())),
            ("work", numbers(rect(sight.work))),
            ("in_use", Json::Bool(sight.in_use)),
            ("urgent", Json::Bool(sight.urgent)),
            ("windows", Json::Array(sight.windows.iter().map(window).collect())),
        ])
    };
    Json::Array(sights.iter().map(one).collect())
}

pub fn heard(json: &Json) -> Option<Vec<Sight>> {
    let numbers = |json: &Json| {
        let number = |json: &Json| if let Json::Number(text) = json { text.parse::<i64>().ok() } else { None };
        json.items().iter().map(number).collect::<Option<Vec<i64>>>()
    };
    let rect = |n: &[i64]| Some(Rect::new(*n.first()? as i32, *n.get(1)? as i32, *n.get(2)? as i32, *n.get(3)? as i32));
    let one = |json: &Json| {
        let window = |json: &Json| {
            let numbers = numbers(json)?;
            Some((*numbers.first()? as Id, rect(&numbers[1..])?))
        };
        let is = |key: &str| json.get(key) == Some(&Json::Bool(true));
        let Json::Number(screen) = json.get("screen")? else { return None };
        Some(Sight {
            name: json.get("name")?.as_str()?.into(),
            label: json.get("label")?.as_str()?.into(),
            screen: screen.parse().ok()?,
            work: rect(&numbers(json.get("work")?)?)?,
            in_use: is("in_use"),
            urgent: is("urgent"),
            windows: json.get("windows")?.items().iter().map(window).collect::<Option<_>>()?,
        })
    };
    json.items().iter().map(one).collect()
}

type Draw = Box<dyn Fn(&[DrawOp])>;

struct Shown {
    sights: Vec<Sight>,
    chosen: usize,
    look: Look,
    previews: Previews,
}

/// Covers `area`, and says what was chosen with `done`, once. `until` hears when it is to close without.
pub fn show(
    sights: Vec<Sight>,
    area: Rect,
    scale: f32,
    theme: &Theme,
    listen: impl FnOnce(&Window) -> bool,
    done: impl Fn(&str) + 'static,
) -> mochi_windows::Result<()> {
    let compositor = Compositor::for_current_thread()?;
    let painter = Painter::new(&compositor)?;
    let size = (area.width as f32 / scale, area.height as f32 / scale);
    let chosen = sights.iter().position(|sight| sight.in_use).unwrap_or(0);
    let first = look(&sights, chosen, size, theme);
    let state = Rc::new(RefCell::new(Shown { sights, chosen, look: first, previews: Previews::default() }));
    let redraw: Rc<OnceCell<Draw>> = Rc::default();
    let (shown, draws, own_theme) = (state.clone(), redraw.clone(), theme.clone());
    let spec = WindowSpec { title: "Mochi Tiles workspaces", kind: WindowKind::Popup, rect: area };
    let (is_done, pointer) = (Cell::new(false), Cell::new(None));
    let window = Window::create(&spec, move |_, event| {
        let finish = |choice: Choice| {
            if !is_done.replace(true) {
                done(&choice.line());
                window::quit();
            }
        };
        let Ok(mut shown) = shown.try_borrow_mut() else { return };
        let choose = |shown: &mut Shown, at: usize| {
            if shown.chosen != at {
                shown.chosen = at;
                shown.look = look(&shown.sights, at, size, &own_theme);
                if let Some(draw) = draws.get() {
                    draw(&shown.look.ops);
                }
            }
        };
        let point = |x: i32, y: i32| (x as f32 / scale, y as f32 / scale);
        match event {
            // Its shortcut was pressed again, or a command came from elsewhere.
            WindowEvent::Wake => window::quit(),
            WindowEvent::Activated(false) => finish(Choice::Left),
            WindowEvent::Key { vk, .. } => match key(&shown.sights, &shown.look.cards, shown.chosen, vk) {
                Effect::Choose(at) => choose(&mut shown, at),
                Effect::Done(choice) => finish(choice),
                Effect::Nothing => {}
            },
            // Windows says so too when the window comes under a pointer that rests, which must not undo what a key chose.
            WindowEvent::MouseMove { x, y } if pointer.replace(Some((x, y))).is_some_and(|last| last != (x, y)) => {
                if let Some((card, _)) = at(&shown.sights, &shown.look, point(x, y)) {
                    choose(&mut shown, card);
                }
            }
            WindowEvent::Click { button: MouseButton::Left, x, y } => {
                let found = at(&shown.sights, &shown.look, point(x, y));
                finish(found.map_or(Choice::Back, |(_, choice)| choice));
            }
            _ => {}
        }
    })?;
    let layer = Layer::attach(&compositor, &window)?;
    let (w, h) = (area.width.max(1), area.height.max(1));
    // Solid: over a screen of windows, windows on glass cannot be told apart.
    let ground = Fill::Solid(theme.palette.surface.with_alpha(255));
    layer.add_panel(0.0, 0.0, w as f32, h as f32, 0.0, ground)?;
    let surface = painter.surface(w as u32, h as u32)?;
    painter.draw(&surface, &state.borrow().look.ops, scale)?;
    layer.add_surface(&surface, 0.0, 0.0)?;
    let _ = redraw.set(Box::new(move |ops| {
        if let Err(error) = painter.draw(&surface, ops, scale) {
            eprintln!("mochi-tiles: showing the workspaces: {error}");
        }
    }));
    if listen(&window) {
        {
            let mut shown = state.borrow_mut();
            let Shown { look, previews, .. } = &mut *shown;
            previews.sync(&window, &look.ops, scale);
        }
        window.show();
        toplevel::force_to_front(window.id());
        window::run_message_loop();
    }
    state.borrow_mut().previews.clear();
    window.destroy();
    Ok(())
}

#[cfg(test)]
mod tests {
    use mochi_glaze::Scheme;

    use super::*;

    fn some(count: usize) -> Vec<Sight> {
        let work =
            |at: usize| if at % 3 == 1 { Rect::new(-1440, -634, 1440, 2560) } else { Rect::new(0, 36, 3440, 1404) };
        let one = |at: usize| Sight {
            name: (at + 1).to_string(),
            label: (at + 1).to_string(),
            screen: 1 + usize::from(at % 3 == 1),
            work: work(at),
            in_use: at == 1,
            urgent: at == 2,
            windows: vec![(at as Id * 10, work(at)), (at as Id * 10 + 1, Rect::new(-2000, 0, 2500, 500))],
        };
        (0..count).map(one).collect()
    }

    #[test]
    fn every_workspace_fits_and_keeps_its_shape() {
        let theme = mochi_look::sample(Scheme::Dark);
        for (count, size) in [(1, (3440.0, 1404.0)), (2, (1440.0, 2560.0)), (5, (1440.0, 860.0)), (14, (960.0, 1700.0))]
        {
            let sights = some(count);
            let Look { cards, windows, .. } = look(&sights, 0, size, &theme);
            for (at, (card, sight)) in cards.iter().zip(&sights).enumerate() {
                let inside = card.x >= 0.0 && card.y >= 0.0 && card.right() <= size.0 && card.bottom() + NAME <= size.1;
                assert!(inside && card.w > 20.0, "{at} of {count}: {card:?}");
                let shape = sight.work.width as f32 / sight.work.height as f32;
                assert!((card.w / card.h - shape).abs() < 0.01, "{card:?}");
                let apart = |b: &RectF| {
                    card.right() <= b.x
                        || b.right() <= card.x
                        || card.bottom() + NAME <= b.y
                        || b.bottom() + NAME <= card.y
                };
                assert!(cards[at + 1..].iter().all(apart), "{count}");
                let own = windows.iter().filter(|(id, _)| *id / 10 == at as Id);
                let within = |r: &RectF| r.x >= card.x - 0.1 && r.right() <= card.right() + 0.1 && r.y >= card.y - 0.1;
                assert!(own.clone().all(|(_, rect)| within(rect)), "nothing lies on another one");
            }
        }
    }

    #[test]
    fn keys_and_clicks_choose() {
        let (sights, theme) = (some(4), mochi_look::sample(Scheme::Dark));
        let look = look(&sights, 1, (2000.0, 1200.0), &theme);
        let press = |chosen, code| key(&sights, &look.cards, chosen, code);
        let go = |name: &str| Effect::Done(Choice::Workspace(name.into()));
        assert_eq!((press(0, 0x27), press(0, 0x25)), (Effect::Choose(1), Effect::Nothing));
        assert_eq!((press(1, 0x0D), press(1, 0x37)), (go("2"), go("7")));
        assert_eq!((press(3, vk::TAB), press(3, vk::ESCAPE)), (Effect::Choose(0), Effect::Done(Choice::Back)));
        let card = look.cards[2];
        let hit = |x, y| at(&sights, &look, (x, y));
        assert_eq!(hit(card.x + 1.0, card.y + 1.0), Some((2, Choice::Window(21))), "the one in front");
        assert_eq!(hit(card.right() - 1.0, card.y + card.h - 1.0), Some((2, Choice::Window(20))));
        assert_eq!(hit(card.x + 5.0, card.bottom() + 9.0), Some((2, Choice::Workspace("3".into()))), "its name");
        assert_eq!(hit(1.0, 1.0), None);
    }

    #[test]
    fn the_other_process_hears_what_it_is_told() {
        let sights = some(3);
        let line = told(&sights).to_string();
        assert_eq!(heard(&mochi_core::json::parse(&line).unwrap()), Some(sights));
        for choice in [Choice::Workspace("a b".into()), Choice::Window(66190), Choice::Back, Choice::Left] {
            assert_eq!(Choice::parse(&choice.line()), Some(choice));
        }
        assert_eq!((Choice::parse("window x"), Choice::parse("")), (None, None));
    }
}
