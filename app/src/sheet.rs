//! The list of shortcuts: how it is drawn, and what the process that shows it (overlay.rs) is told.

use mochi_core::json::Json;
use mochi_core::poke;
use mochi_glaze::{TextSize, Theme};
use mochi_ui::{DrawOp, Font, Measure, RectF};
use tiles_core::sheet::{Line, Section};

const EDGE: f32 = 24.0;
/// Between two columns, and between keys and words.
const GUTTER: f32 = 36.0;
const GAP: f32 = 14.0;
/// Between two sections.
const APART: f32 = 16.0;
/// How wide the panel would rather be, to its height.
const SHAPE: f32 = 1.5;
const END: &str = "Esc or a click closes. tiles.toml changes them";
const TAKEN: &str = "another program has it";

pub struct Look {
    pub ops: Vec<DrawOp>,
    pub size: (f32, f32),
    /// To draw it at, so that it fits: 1 if there is room for it.
    pub shrink: f32,
}

/// The sections in columns, on a panel no larger than `room` DIPs once it is shrunk.
pub fn look(sections: &[Section], room: (f32, f32), theme: &Theme, measure: &dyn Measure) -> Look {
    let p = &theme.palette;
    let font = |size| Font { family: theme.font.clone(), size: theme.text_size(size), bold: false };
    let (body, caption) = (font(TextSize::Body), font(TextSize::Caption));
    let heading = Font::heading(theme, TextSize::Subtitle);
    let row = (body.size * 1.75).round();
    let title = (heading.size * 1.9).round();
    let wide = |text: &str, font: &Font| measure.text(text, font).0.ceil();
    let does = |line: &Line| if line.taken { format!("{}: {TAKEN}", line.does) } else { line.does.clone() };

    let all = || sections.iter().flat_map(|section| &section.lines);
    let keys_wide = all().flat_map(|line| &line.keys).map(|keys| wide(keys, &body)).fold(0.0, f32::max);
    let words_wide = all().map(|line| wide(&does(line), &body)).fold(0.0, f32::max);
    let names = sections.iter().map(|section| wide(&section.name, &heading)).fold(0.0, f32::max);
    let column = (keys_wide + GAP + words_wide).max(names);
    let tall = |section: &Section| title + section.lines.iter().map(|line| line.keys.len()).sum::<usize>() as f32 * row;
    let heights: Vec<f32> = sections.iter().map(tall).collect();

    let size = |columns: &[usize], height: f32| {
        let count = columns.last().map_or(1, |last| last + 1) as f32;
        let width = count * column + (count - 1.0) * GUTTER;
        (width.max(wide(END, &caption)) + 2.0 * EDGE, height + APART / 2.0 + row + 2.0 * EDGE)
    };
    let shrink = |(w, h): (f32, f32)| (room.0 / w).min(room.1 / h).min(1.0);
    // The largest that fits, and of those the one of the best shape.
    let off = |(w, h): (f32, f32)| (w / h / SHAPE).ln().abs();
    let (columns, size) = (1..=sections.len().max(1))
        .map(|count| {
            let (columns, height) = flow(&heights, count);
            let size = size(&columns, height);
            (columns, size)
        })
        .max_by(|(_, a), (_, b)| shrink(*a).total_cmp(&shrink(*b)).then(off(*b).total_cmp(&off(*a))))
        .unwrap_or_default();

    let bounds = RectF::new(0.0, 0.0, size.0, size.1);
    let mut ops = DrawOp::wash(bounds, theme.radius, theme);
    let mut text = |rect, text: String, font: &Font, colour| {
        ops.push(DrawOp::Text { rect, text, font: font.clone(), colour, centre: false });
    };
    let (mut y, mut last) = (EDGE, 0);
    for (section, at) in sections.iter().zip(&columns) {
        if *at != last {
            (y, last) = (EDGE, *at);
        }
        let x = EDGE + *at as f32 * (column + GUTTER);
        text(RectF::new(x, y, column, title), section.name.clone(), &heading, p.text);
        y += title;
        for line in &section.lines {
            let (first, second) = if line.taken { (p.text_muted, p.text_muted) } else { (p.accent, p.text) };
            text(RectF::new(x + keys_wide + GAP, y, words_wide, row), does(line), &body, second);
            for keys in &line.keys {
                text(RectF::new(x, y, keys_wide, row), keys.clone(), &body, first);
                y += row;
            }
        }
        y += APART;
    }
    text(RectF::new(EDGE, size.1 - EDGE - row, size.0 - 2.0 * EDGE, row), END.into(), &caption, p.text_muted);
    ops.extend(DrawOp::border(bounds, theme.radius, theme));
    Look { ops, size, shrink: shrink(size) }
}

/// Which column each section is in, whole and in their order, so that the tallest of `count` columns is as low as it can be; and
/// how tall that is.
fn flow(heights: &[f32], count: usize) -> (Vec<usize>, f32) {
    let fill = |most: f32| {
        let (mut column, mut y, mut columns, mut tallest) = (0, 0.0, Vec::new(), 0.0_f32);
        for height in heights {
            let below = if y > 0.0 { y + APART + height } else { *height };
            if y > 0.0 && below > most {
                column += 1;
                y = *height;
            } else {
                y = below;
            }
            tallest = tallest.max(y);
            columns.push(column);
        }
        (columns, tallest)
    };
    // One that is the lowest ends with some run of sections, so nothing between those heights has to be tried.
    let runs = (0..heights.len()).flat_map(|from| {
        let run = heights[from..].iter().scan(-APART, |y, height| {
            *y += APART + height;
            Some(*y)
        });
        run.collect::<Vec<f32>>()
    });
    let fits = runs.map(|most| fill(most + 0.5)).filter(|(columns, _)| columns.last().is_none_or(|last| *last < count));
    fits.min_by(|(_, a), (_, b)| a.total_cmp(b)).unwrap_or_default()
}

pub fn told(sections: &[Section]) -> Json {
    let line = |line: &Line| {
        poke::object([
            ("keys", Json::Array(line.keys.iter().map(|keys| poke::text(keys)).collect())),
            ("does", poke::text(&line.does)),
            ("taken", Json::Bool(line.taken)),
        ])
    };
    let section = |section: &Section| {
        poke::object([
            ("name", poke::text(&section.name)),
            ("lines", Json::Array(section.lines.iter().map(line).collect())),
        ])
    };
    Json::Array(sections.iter().map(section).collect())
}

pub fn heard(json: &Json) -> Option<Vec<Section>> {
    let text = |json: &Json| json.as_str().map(str::to_string);
    let line = |json: &Json| {
        Some(Line {
            keys: json.get("keys")?.items().iter().map(text).collect::<Option<_>>()?,
            does: text(json.get("does")?)?,
            taken: json.get("taken")? == &Json::Bool(true),
        })
    };
    let section = |json: &Json| {
        let lines = json.get("lines")?.items().iter().map(line).collect::<Option<_>>()?;
        Some(Section { name: text(json.get("name")?)?, lines })
    };
    json.items().iter().map(section).collect()
}

#[cfg(test)]
mod tests {
    use mochi_glaze::Scheme;
    use mochi_windows::paint::TextMeasurer;
    use tiles_core::config::Config;
    use tiles_core::sheet::sheet;

    use super::*;

    #[test]
    fn everything_is_on_the_panel_and_nothing_on_something_else() {
        let (theme, measure) = (mochi_look::sample(Scheme::Dark), TextMeasurer::new().unwrap());
        let sections = sheet(&Config::default(), |key| key.vk == u16::from(b'L'));
        let texts =
            1 + sections.iter().map(|s| 1 + s.lines.iter().map(|l| 1 + l.keys.len()).sum::<usize>()).sum::<usize>();
        // The largest screens here, an upright one, and a small laptop at 150%.
        for (room, fits) in
            [((3440.0, 1404.0), true), ((1440.0, 2560.0), true), ((1920.0, 1040.0), true), ((853.0, 440.0), false)]
        {
            let look = look(&sections, room, &theme, &measure);
            assert_eq!(look.shrink >= 1.0, fits, "{room:?}: {:?} {}", look.size, look.shrink);
            assert!(look.size.0 * look.shrink <= room.0 + 0.1 && look.size.1 * look.shrink <= room.1 + 0.1);
            assert!(look.shrink > 0.5, "it can be read: {}", look.shrink);
            let of = |op: &DrawOp| {
                if let DrawOp::Text { rect, text, font, .. } = op {
                    Some((*rect, text.clone(), font.clone()))
                } else {
                    None
                }
            };
            let all: Vec<_> = look.ops.iter().filter_map(of).collect();
            assert_eq!(all.len(), texts);
            for (nth, (a, text, font)) in all.iter().enumerate() {
                assert!(measure.text(text, font).0 <= a.w + 0.1, "{text} is cut off");
                assert!(a.x >= 0.0 && a.y >= 0.0 && a.right() <= look.size.0 && a.bottom() <= look.size.1, "{text}");
                let apart = |b: &RectF| a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y;
                assert!(all[nth + 1..].iter().all(|(b, ..)| apart(b)), "{text}");
            }
        }
        assert!(look(&[], (800.0, 600.0), &theme, &measure).size.0 > 0.0);
    }

    #[test]
    fn columns_are_as_low_as_they_can_be() {
        assert_eq!(flow(&[100.0, 20.0, 20.0, 60.0], 2), (vec![0, 1, 1, 1], 100.0 + 2.0 * APART));
        assert_eq!(flow(&[50.0, 50.0], 5), (vec![0, 1], 50.0));
        assert_eq!(flow(&[], 1), (vec![], 0.0));
    }

    #[test]
    fn the_other_process_hears_what_it_is_told() {
        let sections = sheet(&Config::default(), |key| key.vk == u16::from(b'L'));
        let line = told(&sections).to_string();
        assert_eq!(heard(&mochi_core::json::parse(&line).unwrap()), Some(sections));
    }
}
