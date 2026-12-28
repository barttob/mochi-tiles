//! The world as it is kept on the disk, so that the next start goes on where the last one ended. Numbers of windows, and
//! names of workspaces and monitors: no titles and no programs.

use std::collections::HashSet;
use std::fmt::Write;
use std::str::{FromStr, SplitWhitespace};

use mochi_core::geometry::Rect;

use crate::Id;
use crate::command::is_workspace;
use crate::config::{Config, Treat};
use crate::layout::{Layout, MASTERS, Side};
use crate::tree::{Axis, Node, RATIO, Tree, Way};
use crate::why::Reason;
use crate::workspace::{Away, Workspace};
use crate::world::{Desk, Screen, World, first_columns, first_layout, first_master, own_screen};

/// Far more screens than there can be.
const SCREENS: usize = 1000;

const HEADER: &str = "mochi-tiles-arrangement 2";
/// No tree of windows is this deep, but a damaged file could be.
const DEEPEST: usize = 256;

/// A window of the world. A handle is used again once its window is gone, so the process belongs to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kept {
    pub id: Id,
    pub pid: u32,
    pub started: u64,
    /// What the settings said to do with it.
    pub said: Treat,
    /// What decided after the settings did.
    pub since: Option<Reason>,
}

/// The worlds with the ids of their virtual desktops.
pub type Worlds = Vec<(String, World)>;

/// What can be written down as `Kept::since`. The others follow from the settings.
const REASONS: [(Reason, &str); 4] = [
    (Reason::ByHand, "by-hand"),
    (Reason::NoRoom, "no-room"),
    (Reason::Strayed, "strayed"),
    (Reason::Refused, "refused"),
];

/// Each world with the id of its virtual desktop, which is empty while there has never been a second one.
pub fn write(worlds: &[(&str, &World)], windows: &[Kept]) -> String {
    let mut text = format!("{HEADER}\n");
    for kept in windows {
        let said = if kept.said == Treat::Float { "float" } else { "tile" };
        let _ = write!(text, "window {} {} {} {said}", kept.id, kept.pid, kept.started);
        if let Some((_, word)) = REASONS.iter().find(|(reason, _)| Some(*reason) == kept.since) {
            let _ = write!(text, " {word}");
        }
        text.push('\n');
    }
    for (desktop, world) in worlds {
        let _ = writeln!(text, "desktop {desktop}");
        write_world(world, &mut text);
    }
    text
}

fn write_world(world: &World, text: &mut String) {
    for (key, number) in world.numbers.iter().filter(|_| world.split) {
        let _ = writeln!(text, "number {number} {key}");
    }
    if let Some(last) = &world.last {
        let _ = writeln!(text, "last {last}");
    }
    if !world.pinned.is_empty() {
        let pinned: Vec<String> = world.pinned.iter().map(Id::to_string).collect();
        let _ = writeln!(text, "pinned {}", pinned.join(" "));
    }
    let mut shown: Vec<_> = world.shown.iter().collect();
    shown.sort();
    for (key, name) in shown {
        let _ = writeln!(text, "showed {name} {key}");
    }
    for (at, Desk { screen, workspace, under, hidden }) in world.desks.iter().enumerate() {
        let current = if at == world.current { "in-use" } else { "other" };
        let _ = writeln!(text, "screen {current} {} {} {}", screen.scale, numbers(screen.work), screen.key);
        // The next start begins without a scratchpad.
        for workspace in under.iter().chain([workspace]).chain(hidden) {
            write_workspace(world, workspace, text);
        }
    }
}

fn write_workspace(world: &World, workspace: &Workspace, text: &mut String) {
    let _ = write!(text, "workspace {}", workspace.name);
    // Only what its user chose: the rest is as the settings say by then.
    if workspace.layout != first_layout(&world.own, &world.layout, &workspace.name) {
        let _ = write!(text, " layout={}", workspace.layout.name());
    }
    let (master, first) = (workspace.master, first_master(&world.own, &world.layout, &workspace.name));
    if master.share != first.share {
        let _ = write!(text, " master={}", master.share);
    }
    if master.count != first.count {
        let _ = write!(text, " masters={}", master.count);
    }
    if master.side != first.side {
        let _ = write!(text, " side={}", master.side.name());
    }
    if workspace.strip.columns != first_columns(&world.own, &world.layout, &workspace.name) {
        let _ = write!(text, " columns={}", workspace.strip.columns);
    }
    if let Some(screen) = own_screen(&world.own, &workspace.name) {
        let _ = write!(text, " screen={screen}");
    }
    if workspace.waits {
        text.push_str(" waits");
    }
    if workspace.scratch {
        text.push_str(" scratch");
    }
    text.push('\n');
    if let Some(root) = &workspace.tiled.root {
        text.push_str("tiles");
        write_node(root, text);
        text.push('\n');
    }
    for group in &workspace.groups {
        let ids: Vec<String> = group.iter().map(Id::to_string).collect();
        let _ = writeln!(text, "group {}", ids.join(" "));
    }
    if workspace.strip.start > 0 {
        let _ = writeln!(text, "scrolled {}", workspace.strip.start);
    }
    for (id, width) in &workspace.strip.widths {
        let _ = writeln!(text, "wide {id} {width}");
    }
    for (id, place) in &workspace.floating {
        let _ = writeln!(text, "floats {id} {}", numbers(*place));
    }
    for (id, place) in &workspace.minimised {
        let _ = match place {
            Some(place) => writeln!(text, "minimised {id} {}", numbers(*place)),
            None => writeln!(text, "minimised {id}"),
        };
    }
    if !workspace.recent.is_empty() {
        let recent: Vec<String> = workspace.recent.iter().map(Id::to_string).collect();
        let _ = writeln!(text, "recent {}", recent.join(" "));
    }
    if let Some(id) = workspace.fullscreen {
        let _ = writeln!(text, "whole {id}");
    }
    if let Some(away) = &workspace.away {
        let _ = writeln!(text, "home {}", away.screen);
        for (id, was, put) in &away.floats {
            let _ = writeln!(text, "was {id} {} {}", numbers(*was), numbers(*put));
        }
    }
}

fn write_node(node: &Node, text: &mut String) {
    match node {
        Node::Window(id) => drop(write!(text, " {id}")),
        Node::Split { way, ratio, halves } => {
            let way = match way {
                Way::Kept(Axis::Across) => "across",
                Way::Kept(Axis::Down) => "down",
                Way::Tight(Axis::Across) => "tight-across",
                Way::Tight(Axis::Down) => "tight-down",
                Way::Shape => "free",
            };
            let _ = write!(text, " {way} {ratio}");
            halves.iter().for_each(|half| write_node(half, text));
        }
    }
}

fn numbers(Rect { x, y, width, height }: Rect) -> String {
    format!("{x} {y} {width} {height}")
}

/// The worlds as they were written down, each on the screens there were then, with the windows it may still have. What was not
/// chosen by hand is as `config` says now. None when anything in it is wrong: half an arrangement helps nobody.
pub fn read(text: &str, config: &Config) -> Option<(Worlds, Vec<Kept>)> {
    let mut parts = text.strip_prefix(HEADER)?.split("\ndesktop ");
    let windows = parts.next()?.lines().skip(1).map(|line| {
        let mut words = line.strip_prefix("window ")?.split_whitespace();
        kept(&mut words).filter(|_| words.next().is_none())
    });
    let windows = windows.collect::<Option<_>>()?;
    let mut worlds = Worlds::new();
    let mut ids = HashSet::new();
    for part in parts {
        let (desktop, lines) = part.split_once('\n')?;
        let world = read_world(lines, config)?;
        if worlds.iter().any(|(other, _)| other == desktop) || !world.all().all(|id| ids.insert(id)) {
            return None;
        }
        worlds.push((desktop.into(), world));
    }
    Some((worlds, windows))
}

fn read_world(text: &str, config: &Config) -> Option<World> {
    let mut world = World::empty(config);
    // Each screen has the one it shows first.
    let mut desks: Vec<(Screen, Vec<Workspace>)> = Vec::new();
    for line in text.lines() {
        let (what, rest) = line.split_once(' ')?;
        let mut words = rest.split_whitespace();
        match what {
            "last" => world.last = Some(words.next()?.into()),
            "number" => {
                let (number, key) = rest.split_once(' ')?;
                let number = number.parse().ok().filter(|number| (1..=SCREENS).contains(number))?;
                if world.numbers.iter().any(|(other, taken)| other == key || *taken == number) {
                    return None;
                }
                world.numbers.push((key.into(), number));
                world.split = true;
                continue;
            }
            "pinned" => {
                world.pinned = words.map(|word| word.parse().ok()).collect::<Option<_>>()?;
                continue;
            }
            "showed" => {
                let (name, key) = rest.split_once(' ')?;
                world.shown.insert(key.into(), name.into());
                continue;
            }
            "screen" => {
                if words.next()? == "in-use" {
                    world.current = desks.len();
                }
                let (scale, work) = (number(&mut words)?, rect(&mut words)?);
                // A key may have spaces in it.
                let key = rest.splitn(7, ' ').nth(6)?.to_string();
                desks.push((Screen { name: String::new(), key, work, scale }, Vec::new()));
                continue;
            }
            "workspace" => {
                let workspace = begin(&mut world, words)?;
                desks.last_mut()?.1.push(workspace);
                continue;
            }
            _ => {
                let workspace = desks.last_mut()?.1.last_mut()?;
                if what == "home" {
                    workspace.away = Some(Away { screen: rest.into(), floats: Vec::new() });
                    continue;
                }
                fill(workspace, what, &mut words)?;
            }
        }
        if words.next().is_some() {
            return None;
        }
    }
    for (screen, mut workspaces) in desks {
        workspaces.iter_mut().for_each(Workspace::keep_in_sight);
        let hidden = workspaces.split_off(workspaces.len().min(1));
        world.desks.push(Desk { screen, workspace: workspaces.pop()?, under: None, hidden });
    }
    let known: HashSet<Id> = world.all().collect();
    world.pinned.retain(|id| known.contains(id));
    is_sound(&world).then_some(world)
}

fn number<T: FromStr>(words: &mut SplitWhitespace) -> Option<T> {
    words.next()?.parse().ok()
}

fn rect(words: &mut SplitWhitespace) -> Option<Rect> {
    let rect = Rect::new(number(words)?, number(words)?, number(words)?, number(words)?);
    // Far more than Windows has, and few enough to be added up.
    let fits = |number: i32| (-1_000_000..=1_000_000).contains(&number);
    (fits(rect.x) && fits(rect.y) && rect.width >= 0 && rect.height >= 0 && fits(rect.width) && fits(rect.height))
        .then_some(rect)
}

fn kept(words: &mut SplitWhitespace) -> Option<Kept> {
    let (id, pid, started) = (number(words)?, number(words)?, number(words)?);
    let said = match words.next()? {
        "float" => Treat::Float,
        "tile" => Treat::Tile,
        _ => return None,
    };
    let since = match words.next() {
        Some(word) => Some(REASONS.iter().find(|(_, other)| *other == word)?.0),
        None => None,
    };
    Some(Kept { id, pid, started, said, since })
}

fn begin(world: &mut World, mut words: SplitWhitespace) -> Option<Workspace> {
    // Whether its screen is there is known once the screens are.
    let mut workspace = world.new_workspace(words.next()?.into(), usize::MAX);
    (workspace.scratch, workspace.waits) = (false, false);
    let mut screen = None;
    for word in words {
        match word.split_once('=') {
            Some(("layout", name)) => workspace.layout = Layout::parse(name)?,
            Some(("master", share)) => workspace.master.share = share.parse().ok()?,
            Some(("masters", count)) => workspace.master.count = count.parse().ok()?,
            Some(("columns", count)) => workspace.strip.columns = count.parse().ok()?,
            Some(("side", name)) => workspace.master.side = Side::parse(name)?,
            Some(("screen", number)) => screen = Some(number.parse().ok()?),
            None if word == "waits" => workspace.waits = true,
            None if word == "scratch" => workspace.scratch = true,
            _ => return None,
        }
    }
    // The settings want another one than they did then.
    let wanted = own_screen(&world.own, &workspace.name);
    if wanted != screen {
        workspace.waits = wanted.is_some();
    }
    Some(workspace)
}

fn fill(workspace: &mut Workspace, what: &str, words: &mut SplitWhitespace) -> Option<()> {
    match what {
        "tiles" => workspace.tiled = Tree { root: Some(node(words, 0)?) },
        "group" => workspace.groups.push(words.map(|word| word.parse().ok()).collect::<Option<_>>()?),
        "scrolled" => workspace.strip.start = number(words)?,
        "wide" => workspace.strip.set_width(number(words)?, number(words)?),
        "floats" => workspace.floating.push((number(words)?, rect(words)?)),
        "minimised" => {
            let id = number(words)?;
            let place = if words.clone().next().is_some() { Some(rect(words)?) } else { None };
            workspace.minimised.push((id, place));
        }
        "recent" => workspace.recent = words.map(|word| word.parse().ok()).collect::<Option<_>>()?,
        "whole" => workspace.fullscreen = Some(number(words)?),
        "was" => workspace.away.as_mut()?.floats.push((number(words)?, rect(words)?, rect(words)?)),
        _ => return None,
    }
    Some(())
}

fn node(words: &mut SplitWhitespace, depth: usize) -> Option<Node> {
    let way = match words.next()? {
        "across" => Way::Kept(Axis::Across),
        "down" => Way::Kept(Axis::Down),
        "tight-across" => Way::Tight(Axis::Across),
        "tight-down" => Way::Tight(Axis::Down),
        "free" => Way::Shape,
        id => return Some(Node::Window(id.parse().ok()?)),
    };
    let ratio: f32 = number(words)?;
    if depth > DEEPEST || !ratio.is_finite() || !(0.0..=1.0).contains(&ratio) {
        return None;
    }
    let halves = Box::new([node(words, depth + 1)?, node(words, depth + 1)?]);
    Some(Node::Split { way, ratio, halves })
}

/// Whether everything holds that the rest of the program relies on.
fn is_sound(world: &World) -> bool {
    let (mut names, mut ids, mut keys) = (HashSet::new(), HashSet::new(), HashSet::new());
    world.current < world.desks.len()
        && world.desks.iter().all(|desk| {
            let Screen { key, scale, .. } = &desk.screen;
            keys.insert(key) && (0.5..=10.0).contains(scale)
        })
        && world.workspaces().all(|workspace| {
            let mut placed = workspace.tiled.windows();
            // One of each group has a tile, the others are behind it.
            let shown = |group: &Vec<Id>| group.iter().filter(|id| placed.contains(id)).count() == 1;
            let has_tiles = workspace.groups.iter().all(shown);
            placed.extend(workspace.floating.iter().map(|(id, _)| *id));
            let behind: Vec<Id> =
                workspace.groups.iter().flatten().copied().filter(|id| !placed.contains(id)).collect();
            placed.extend(behind);
            let (mut placed, mut recent) = (placed, workspace.recent.clone());
            placed.sort_unstable();
            recent.sort_unstable();
            is_workspace(&workspace.name)
                && names.insert(&workspace.name)
                && RATIO.contains(&workspace.master.share)
                && (1..=MASTERS).contains(&workspace.master.count)
                && (1..=MASTERS).contains(&workspace.strip.columns)
                && workspace.strip.widths.iter().all(|(_, width)| (0.001..=1000.0).contains(width))
                && has_tiles
                && placed == recent
                && workspace.all().all(|id| ids.insert(id))
                && workspace.fullscreen.is_none_or(|id| recent.binary_search(&id).is_ok())
        })
}

#[cfg(test)]
mod tests {
    use mochi_core::snap::Dir;

    use super::*;

    fn screen(key: &str, x: i32, width: i32) -> Screen {
        Screen { name: key.into(), key: key.into(), work: Rect::new(x, 0, width, 1400), scale: 1.0 }
    }

    fn two() -> Vec<Screen> {
        vec![screen(r"\\?\DISPLAY#A 1", 0, 3440), screen("B", -1440, 1440)]
    }

    /// Two screens, a hidden workspace, and a window of every kind.
    fn some(config: &Config) -> World {
        let mut w = World::new(two(), config).unwrap();
        let tile = Rect::default();
        for id in 1..=3 {
            w.open(id, two()[0].name.as_str(), tile, false);
        }
        w.grow(Axis::Across, 0.13);
        w.open(4, "B", Rect::new(-900, 200, 400, 300), true);
        w.open(5, "B", tile, false);
        w.minimise(5);
        w.show("mail");
        w.open(6, "B", tile, false);
        w.open(7, "B", tile, false);
        w.set_layout(Layout::Master);
        w.grow(Axis::Across, 0.1);
        assert!(w.set_side(Side::Bottom) && w.change_masters(true));
        w.toggle_fullscreen();
        w.show("chat");
        for id in 10..=13 {
            w.open(id, "B", tile, false);
        }
        w.set_layout(Layout::Scrolling);
        assert!(w.change_columns(true) && w.grow(Axis::Across, 0.1) && w.is_out_of_view(10));
        assert!(w.join(Dir::Left) && w.group_of(13) == Some(&[12, 13]));
        w.show("2");
        w
    }

    /// Its only world.
    fn one(text: &str, config: &Config) -> Option<World> {
        Some(read(text, config)?.0.pop()?.1)
    }

    fn keep(id: Id) -> Kept {
        Kept { id, pid: 70, started: 1 << 60, said: Treat::Tile, since: None }
    }

    #[test]
    fn what_is_read_is_what_was_written() {
        let config = Config::default();
        let mut w = some(&config);
        let windows: Vec<Kept> = REASONS.iter().map(|(reason, _)| Kept { since: Some(*reason), ..keep(9) }).collect();
        for screens in [two(), vec![two().remove(0)]] {
            // Away from their screen the second time.
            w.set_screens(screens.clone());
            let text = write(&[("", &w)], &windows);
            let (mut worlds, kept) = read(&text, &config).unwrap();
            let mut read = worlds.pop().unwrap().1;
            assert_eq!(kept, windows);
            assert_eq!(write(&[("", &read)], &kept), text);
            read.set_screens(screens);
            assert_eq!((read.places(), read.focused()), (w.places(), w.focused()));
            read.set_screens(two());
            let mut back = w.clone();
            back.set_screens(two());
            assert_eq!((read.desks(), read.places()), (back.desks(), back.places()));
        }
    }

    #[test]
    fn each_virtual_desktop_has_its_own_world() {
        let config = Config::default();
        let (first, mut second) = (some(&config), World::new(two(), &config).unwrap());
        second.show("mail");
        second.open(8, "A", Rect::default(), false);
        let text = write(&[("X-1", &first), ("X-2", &second)], &[keep(1), keep(8)]);
        let (worlds, kept) = read(&text, &config).unwrap();
        assert_eq!((worlds[0].0.as_str(), worlds[1].0.as_str(), kept.len()), ("X-1", "X-2", 2));
        assert_eq!(write(&[("X-1", &worlds[0].1), ("X-2", &worlds[1].1)], &kept), text);
        assert!(read(&write(&[("X-1", &first), ("X-2", &first)], &[]), &config).is_none(), "no window is on two");
        assert!(read(&write(&[("X-1", &first), ("X-1", &second)], &[]), &config).is_none());
    }

    #[test]
    fn windows_that_closed_or_were_minimised_meanwhile_leave_their_tiles() {
        let config = Config::default();
        let mut w = one(&write(&[("", &some(&config))], &[]), &config).unwrap();
        w.set_screens(two());
        // 1 and 7 are gone, 2 was minimised, 5 was restored.
        w.keep(|id| (id != 1 && id != 7).then_some(id == 2));
        assert_eq!(w.all().collect::<HashSet<_>>(), HashSet::from([2, 3, 4, 5, 6, 10, 11, 12, 13]));
        assert!(w.is_minimised(2) && w.in_sight(5) && !w.in_sight(6));
        assert_eq!(w.places().iter().find(|(id, _)| *id == 3).unwrap().1.width, 3424, "it has the screen for itself");
        w.keep(|id| (id != 6).then_some(false));
        assert!(w.show("mail") && w.current().workspace.layout == Layout::Dwindle, "left empty, it was gone");
    }

    #[test]
    fn settings_that_changed_meanwhile_count_and_choices_stay() {
        let config = Config::default();
        let text = write(&[("", &some(&config))], &[]);
        let now = Config::parse("[layout]\ndefault = 'monocle'\n[workspace.1]\nscreen = 2").unwrap();
        let mut w = one(&text, &now).unwrap();
        w.set_screens(two());
        assert_eq!(w.screen_of(1).unwrap().name, "B");
        assert_eq!(w.workspace_of(1).unwrap().layout, Layout::Monocle);
        assert_eq!(w.workspace_of(6).unwrap().layout, Layout::Master, "its user chose that");
    }

    #[test]
    fn a_damaged_file_is_refused_and_never_does_harm() {
        let config = Config::default();
        let text = write(&[("", &some(&config))], &[keep(1), keep(2)]);
        for (from, to) in [
            ("arrangement 2", "arrangement 1"),
            ("recent 3 2 1", "recent 3 2 1 1"),
            ("recent 3 2 1", "recent 3 2"),
            ("workspace mail", "workspace 1"),
            ("floats 4", "floats 3"),
            ("tiles ", "tiles across NaN "),
            ("minimised 5", "minimised 6"),
            ("tile\n", "tile by-magic\n"),
            ("masters=2", "masters=0"),
            ("columns=3", "columns=10"),
            ("group 12 13", "group 11 13"),
            ("group 12 13", "group 13 13"),
            ("wide 13 ", "wide 13 -"),
            ("side=bottom", "side=under"),
        ] {
            assert!(text.contains(from), "{from} in {text}");
            assert!(read(&text.replacen(from, to, 1), &config).is_none(), "{to}");
        }
        assert!(read(&format!("{text}tiles{}", " free 0.5".repeat(100_000)), &config).is_none());
        // Cut off or with a word missing, it is refused or still a world to work with.
        let words: Vec<&str> = text.split_inclusive([' ', '\n']).collect();
        for at in 0..words.len() {
            let without = words[..at].concat() + &words[at + 1..].concat();
            for text in [words[..at].concat(), without] {
                if let Some(mut w) = one(&text, &config) {
                    w.set_screens(two());
                    w.keep(|id| Some(id == 2));
                    w.places();
                    w.show("mail");
                    w.grow(Axis::Across, 0.1);
                }
            }
        }
    }
}
