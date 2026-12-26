//! What becomes of a window that the user drags with Mod held: where it is, or where its edges are, for each place of the pointer.

use mochi_core::geometry::Rect;
use mochi_core::snap::Dir;
use tiles_core::Id;
use tiles_core::world::World;
use tiles_windows::mouse::At;

/// Smaller than this no floating window is made, pixels.
const LEAST: (i32, i32) = (140, 60);

pub struct Drag {
    pub id: Id,
    /// Where a tile is while it is moved: wherever the pointer takes it. None for any other window, whose place the world knows.
    pub place: Option<Rect>,
    /// Where it would land if it were let go now.
    pub landing: Option<Rect>,
    resizes: bool,
    from: At,
    /// Where the window was.
    start: Rect,
    /// The edges that go with the pointer when it resizes, and where they were.
    edges: Vec<(Dir, i32)>,
}

impl Drag {
    pub fn new(world: &World, id: Id, resizes: bool, from: At, start: Rect) -> Self {
        // The corner nearest to the pointer. A tile's edge at the edge of the screen cannot move, but the one opposite can.
        let across =
            if from.0 * 2 < start.x * 2 + start.width { [Dir::Left, Dir::Right] } else { [Dir::Right, Dir::Left] };
        let down = if from.1 * 2 < start.y * 2 + start.height { [Dir::Up, Dir::Down] } else { [Dir::Down, Dir::Up] };
        let floats = world.is_floating(id);
        let edge = |sides: [Dir; 2]| {
            if floats {
                return Some((sides[0], side(&start, sides[0])));
            }
            sides.into_iter().find_map(|side| Some((side, world.edge(id, side)?)))
        };
        let edges = if resizes { [across, down].into_iter().filter_map(edge).collect() } else { Vec::new() };
        Self { id, place: None, landing: None, resizes, from, start, edges }
    }

    /// The pointer is there now.
    pub fn follow(&mut self, world: &mut World, at: At) {
        let (dx, dy) = (at.0 - self.from.0, at.1 - self.from.1);
        let moved = Rect { x: self.start.x + dx, y: self.start.y + dy, ..self.start };
        let floats = world.is_floating(self.id);
        match (self.resizes, floats) {
            (false, true) => drop(world.moved(self.id, moved)),
            (false, false) => {
                self.place = Some(moved);
                self.landing = world.landing(self.id, at);
            }
            (true, true) => {
                let smallest = world.smallest(self.id);
                let least = (smallest.0.max(LEAST.0), smallest.1.max(LEAST.1));
                let edges = self.edges.iter().map(|(side, was)| (*side, was + if is_across(*side) { dx } else { dy }));
                world.moved(self.id, resized(self.start, edges, least));
            }
            (true, false) => {
                for (side, was) in &self.edges {
                    world.set_edge(self.id, *side, was + if is_across(*side) { dx } else { dy });
                }
            }
        }
    }

    /// The button is up. A tile goes to what it was let go over, or back.
    pub fn end(&mut self, world: &mut World, at: At) {
        self.follow(world, at);
        self.landing = None;
        if self.place.take().is_some() {
            world.drop_at(self.id, at);
        }
    }
}

/// A tile that the user drags by its title or by an edge, which Windows moves.
pub struct Hold {
    pub id: Id,
    start: Rect,
    /// The edges that were moved. They stay so in the world until the end, also when they go back.
    edges: Vec<Dir>,
    pub landing: Option<Rect>,
}

impl Hold {
    /// `start` is where it was before.
    pub fn new(id: Id, start: Rect) -> Self {
        Self { id, start, edges: Vec::new(), landing: None }
    }

    /// True while it is moved, not resized.
    pub fn moves(&self) -> bool {
        self.edges.is_empty()
    }

    /// The window is at `now`. The tiles beside it follow its edges; without any, it would land at the pointer, if that is given.
    pub fn follow(&mut self, world: &mut World, now: Rect, pointer: Option<At>) {
        let differs = |a: i32, b: i32| (a - b).abs() > 2;
        let resized = differs(now.width, self.start.width) || differs(now.height, self.start.height);
        let changed = |edge| differs(side(&now, edge), side(&self.start, edge));
        // Pulled at one edge or corner, the opposite ones stay. If they do not, it was moved, and a screen with another scale made it
        // larger or smaller.
        let is_pulled = !(changed(Dir::Left) && changed(Dir::Right) || changed(Dir::Up) && changed(Dir::Down));
        if resized && is_pulled {
            for edge in [Dir::Left, Dir::Right, Dir::Up, Dir::Down] {
                if changed(edge) && !self.edges.contains(&edge) {
                    self.edges.push(edge);
                }
            }
        }
        for edge in &self.edges {
            world.set_edge(self.id, *edge, side(&now, *edge));
        }
        self.landing = pointer.filter(|_| self.moves()).and_then(|at| world.landing(self.id, at));
    }
}

fn is_across(side: Dir) -> bool {
    matches!(side, Dir::Left | Dir::Right)
}

fn side(rect: &Rect, side: Dir) -> i32 {
    match side {
        Dir::Left => rect.x,
        Dir::Right => rect.right(),
        Dir::Up => rect.y,
        Dir::Down => rect.bottom(),
    }
}

/// `rect` with some edges elsewhere, the opposite ones where they were.
fn resized(rect: Rect, edges: impl Iterator<Item = (Dir, i32)>, least: (i32, i32)) -> Rect {
    let mut out = rect;
    for (side, at) in edges {
        match side {
            Dir::Left => out.x = at.min(rect.right() - least.0),
            Dir::Right => out.width = (at - rect.x).max(least.0),
            Dir::Up => out.y = at.min(rect.bottom() - least.1),
            Dir::Down => out.height = (at - rect.y).max(least.1),
        }
        match side {
            Dir::Left => out.width = rect.right() - out.x,
            Dir::Up => out.height = rect.bottom() - out.y,
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use tiles_core::config::Config;
    use tiles_core::world::Screen;

    use super::*;

    fn world() -> World {
        let work = Rect::new(0, 0, 2008, 1008);
        let screen = Screen { name: "A".into(), key: "A".into(), work, scale: 1.0 };
        let gapless = Config::parse("[gaps]\ninner = 8\nouter = 0").unwrap();
        World::new(vec![screen], &gapless).unwrap()
    }

    fn at(world: &World, id: Id) -> Rect {
        world.places().into_iter().find(|(other, _)| *other == id).unwrap().1
    }

    #[test]
    fn a_floating_window_follows_the_pointer_by_its_nearest_corner() {
        let mut world = world();
        let place = Rect::new(500, 300, 600, 400);
        world.open(1, "A", place, true);
        Drag::new(&world, 1, false, (600, 400), place).end(&mut world, (650, 380));
        assert_eq!(at(&world, 1), Rect::new(550, 280, 600, 400));
        world.set_smallest(1, (300, 0));
        let mut drag = Drag::new(&world, 1, true, (560, 290), at(&world, 1));
        drag.follow(&mut world, (460, 270));
        assert_eq!(at(&world, 1), Rect::new(450, 260, 700, 420));
        drag.end(&mut world, (5000, 5000));
        assert_eq!(at(&world, 1), Rect::new(850, 620, 300, 60), "no smaller than it can be, its other corner in place");
        let mut drag = Drag::new(&world, 1, true, (1140, 670), at(&world, 1));
        drag.end(&mut world, (1150, 770));
        assert_eq!(at(&world, 1), Rect::new(850, 620, 310, 160));
    }

    #[test]
    fn a_tile_is_resized_with_the_one_beside_it_and_dropped_on_another() {
        let mut world = world();
        world.open(1, "A", Rect::default(), false);
        world.open(2, "A", Rect::default(), false);
        let one = at(&world, 1);
        // Its left and lower edges are those of the screen, so the right one moves.
        let mut drag = Drag::new(&world, 1, true, (100, 900), one);
        drag.follow(&mut world, (0, 950));
        assert_eq!((at(&world, 1).width, at(&world, 2).x), (900, 908));
        drag.end(&mut world, (300, 900));
        assert_eq!((at(&world, 1).width, at(&world, 2).x), (1200, 1208));
        let mut drag = Drag::new(&world, 1, false, (100, 100), at(&world, 1));
        drag.follow(&mut world, (1600, 500));
        assert_eq!(drag.landing, Some(at(&world, 2)));
        assert_eq!((drag.place, at(&world, 1).x), (Some(Rect::new(1500, 400, 1200, 1008)), 0), "its tile is kept");
        drag.end(&mut world, (1600, 500));
        assert_eq!((drag.place, at(&world, 1).x, at(&world, 2).x), (None, 1208, 0));
    }

    #[test]
    fn tiles_follow_an_edge_that_windows_moves_and_go_back_with_it() {
        let mut world = world();
        world.open(1, "A", Rect::default(), false);
        world.open(2, "A", Rect::default(), false);
        let (one, two) = (at(&world, 1), at(&world, 2));
        let mut hold = Hold::new(1, one);
        hold.follow(&mut world, Rect { width: 700, ..one }, Some((700, 500)));
        assert_eq!((hold.moves(), hold.landing, at(&world, 2).x), (false, None, 708));
        hold.follow(&mut world, one, None);
        assert_eq!((at(&world, 1), at(&world, 2)), (one, two), "Escape");
        let mut hold = Hold::new(1, one);
        hold.follow(&mut world, Rect { x: 900, y: 50, ..one }, Some((1500, 500)));
        assert_eq!((hold.moves(), hold.landing, at(&world, 1)), (true, Some(two), one));
        hold.follow(&mut world, Rect { x: 900, y: 50, ..one }, None);
        assert_eq!(hold.landing, None);
        // Over a screen with another scale Windows gives it another size.
        hold.follow(&mut world, Rect::new(700, 60, 1500, 1500), Some((1500, 500)));
        assert_eq!((hold.moves(), hold.landing, at(&world, 1), at(&world, 2)), (true, Some(two), one, two));
    }
}
