//! How a window glides to another place: it has its new size at once, since many programs cannot draw themselves anew for each
//! step, and only its place changes.

use std::time::Duration;

use mochi_core::geometry::Rect;

pub const GLIDE: Duration = Duration::from_millis(160);

/// How far from its new place a window begins, pixels: one of its edges is where that was, and nothing sticks out of what it covers
/// before and after. Zeros when it only gets larger or smaller.
pub fn start(old: Rect, new: Rect) -> (i32, i32) {
    let least = |a: i32, b: i32| match (a > 0, b > 0, a < 0, b < 0) {
        (true, true, ..) => a.min(b),
        (.., true, true) => a.max(b),
        _ => 0,
    };
    (least(old.x - new.x, old.right() - new.right()), least(old.y - new.y, old.bottom() - new.bottom()))
}

/// How far from its new place it still is `since` it began; None once it is there. Quick at first, and never too far.
pub fn left(start: (i32, i32), since: Duration) -> Option<(i32, i32)> {
    let to_go = 1.0 - since.as_secs_f32() / GLIDE.as_secs_f32();
    let part = |from: i32| (from as f32 * to_go.powi(3)).round() as i32;
    (to_go > 0.0).then(|| (part(start.0), part(start.1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_begins_where_it_was_and_covers_nothing_else() {
        let (old, moved) = (Rect::new(0, 0, 800, 600), Rect::new(1000, 0, 800, 600));
        assert_eq!(start(old, moved), (-1000, 0));
        assert_eq!(start(old, Rect::new(0, 0, 400, 600)), (0, 0), "only narrower");
        assert_eq!(start(old, Rect::new(100, 0, 600, 600)), (0, 0), "narrower at both sides");
        for new in [Rect::new(900, 700, 300, 200), Rect::new(-1500, 100, 1400, 900), Rect::new(700, -50, 900, 100)] {
            let (dx, dy) = start(old, new);
            let first = Rect::new(new.x + dx, new.y + dy, new.width, new.height);
            assert!(first.x >= old.x.min(new.x) && first.right() <= old.right().max(new.right()), "{first:?}");
            assert!(first.y >= old.y.min(new.y) && first.bottom() <= old.bottom().max(new.bottom()), "{first:?}");
        }
    }

    #[test]
    fn it_comes_nearer_all_the_time_and_arrives() {
        let ways: Vec<i32> =
            (0..160).step_by(8).map(|ms| left((-900, 40), Duration::from_millis(ms)).unwrap().0).collect();
        assert_eq!(ways[0], -900);
        assert!(ways.windows(2).all(|pair| pair[0] <= pair[1]) && ways.iter().all(|way| *way <= 0), "{ways:?}");
        assert_eq!(left((-900, 40), GLIDE), None);
    }
}
