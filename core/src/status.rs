//! What there is, for other programs: every workspace with its windows, in JSON or as text.

use mochi_core::json::Json;
use mochi_core::poke::{self, Fields};

use crate::Id;
use crate::workspace::Workspace;
use crate::world::{World, order};

/// The workspaces by their names, numbers first. `focused` is the window that has the keyboard, if it is one of the
/// world's, and `program` says whose a window is.
pub fn status(
    world: &World,
    focused: Option<Id>,
    paused: bool,
    mode: Option<&str>,
    program: impl Fn(Id) -> String,
) -> Fields {
    let mut all = Vec::new();
    for (at, desk) in world.desks().iter().enumerate() {
        let shown = desk.in_sight().map(|own| (true, own));
        all.extend(shown.chain(desk.hidden.iter().map(|other| (false, other))).map(|(shown, own)| (at, shown, own)));
    }
    all.sort_by_key(|(.., workspace)| order(&workspace.name));
    let in_use = &world.current().workspace.name;
    let workspaces = all.into_iter().map(|(at, shown, workspace)| {
        let windows = workspace.all().map(|id| {
            poke::object([
                ("id", number(id)),
                ("program", poke::text(&program(id))),
                ("floating", Json::Bool(workspace.is_floating(id))),
                ("fullscreen", Json::Bool(workspace.fullscreen() == Some(id))),
                ("minimised", Json::Bool(workspace.is_minimised(id))),
                ("scrolled", Json::Bool(world.is_out_of_view(id))),
                ("group", world.group_of(id).map_or(Json::Null, |group| number(group[0]))),
                ("pinned", Json::Bool(world.is_pinned(id))),
                ("urgent", Json::Bool(world.is_urgent(id))),
            ])
        });
        poke::object([
            ("name", poke::text(&world.full(&workspace.name))),
            ("screen", number(at + 1)),
            ("shown", Json::Bool(shown)),
            ("in_use", Json::Bool(workspace.name == *in_use)),
            ("scratchpad", Json::Bool(workspace.scratch)),
            ("urgent", Json::Bool(workspace.all().any(|id| world.is_urgent(id)))),
            ("layout", poke::text(workspace.layout.name())),
            ("windows", Json::Array(windows.collect())),
        ])
    });
    let workspaces = Json::Array(workspaces.collect());
    vec![
        ("paused".into(), Json::Bool(paused)),
        ("mode".into(), mode.map_or(Json::Null, poke::text)),
        ("focused".into(), focused.map_or(Json::Null, number)),
        ("workspaces".into(), workspaces),
    ]
}

/// The same in lines for people.
pub fn plain(fields: &Fields) -> String {
    let field = |key: &str| fields.iter().find(|(name, _)| name == key).map(|(_, value)| value);
    let is = |of: &Json, flags: &[(&str, &str)]| -> String {
        let on = flags.iter().filter(|(key, _)| of.get(key) == Some(&Json::Bool(true)));
        on.map(|(_, word)| format!(", {word}")).collect()
    };
    let show = |of: &Json, key: &str| match of.get(key) {
        Some(Json::String(text) | Json::Number(text)) => text.clone(),
        _ => String::new(),
    };
    let mut out = Vec::new();
    if field("paused") == Some(&Json::Bool(true)) {
        out.push("Mochi Tiles is paused and moves nothing.".to_string());
    }
    if let Some(Json::String(mode)) = field("mode") {
        out.push(format!("Mode {mode} is on."));
    }
    for workspace in field("workspaces").map(Json::items).unwrap_or_default() {
        let flags = is(
            workspace,
            &[
                ("shown", "shown"),
                ("in_use", "in use"),
                ("scratchpad", "a scratchpad"),
                ("urgent", "asks for attention"),
            ],
        );
        let [name, screen, layout] = ["name", "screen", "layout"].map(|key| show(workspace, key));
        out.push(format!("workspace {name}: screen {screen}, {layout}{flags}"));
        for window in workspace.get("windows").map(Json::items).unwrap_or_default() {
            let flags = [
                ("floating", "floats"),
                ("fullscreen", "has the whole screen"),
                ("minimised", "minimised"),
                ("scrolled", "out of view"),
                ("pinned", "pinned"),
                ("urgent", "asks for attention"),
            ];
            let group = if matches!(window.get("group"), Some(Json::Number(_))) { ", in a group" } else { "" };
            let front = if window.get("id") == field("focused") { ", in front" } else { "" };
            out.push(format!(
                "    {} {}{front}{group}{}",
                show(window, "id"),
                show(window, "program"),
                is(window, &flags)
            ));
        }
    }
    out.join("\n")
}

/// The same in few words, for a Bar that shows text only: the workspaces of each screen, `[2]` the one in use, `(4)` one that
/// another screen shows, `3!` one with a window that asks for attention. Changes only when a workspace does or another window
/// was used last on one, whose icon the shell shows; not with every window.
pub fn bar(world: &World, paused: bool) -> Fields {
    let in_use = world.current().workspace.name.as_str();
    let screens = world.desks().iter().enumerate().map(|(at, desk)| {
        let shown: Vec<&str> = desk.in_sight().map(|workspace| workspace.name.as_str()).collect();
        let mut all: Vec<&Workspace> = desk.in_sight().chain(&desk.hidden).collect();
        all.sort_by_key(|workspace| order(&workspace.name));
        let words = all.into_iter().map(|workspace| {
            let mark = if workspace.all().any(|id| world.is_urgent(id)) { "!" } else { "" };
            let label = world.label(at, &workspace.name);
            match workspace.name.as_str() {
                name if name == in_use => format!("[{label}{mark}]"),
                name if shown.contains(&name) => format!("({label}{mark})"),
                _ => format!("{label}{mark}"),
            }
        });
        let text = words.collect::<Vec<_>>().join(" ");
        poke::object([("shown", poke::text(&world.label(at, &desk.workspace.name))), ("text", poke::text(&text))])
    });
    let screens: Vec<Json> = screens.collect();
    let mut fronts: Vec<&Workspace> = world.workspaces().collect();
    fronts.sort_by_key(|workspace| order(&workspace.name));
    let fronts = fronts.into_iter().map(|workspace| workspace.all().next().map_or(Json::Null, number)).collect();
    let mut text: Vec<&str> = screens.iter().filter_map(|screen| screen.get("text")?.as_str()).collect();
    text.extend(paused.then_some("paused"));
    let layout = world.current().workspace.layout.name();
    let used = world.used();
    let tip = if paused { "Mochi Tiles is paused".into() } else { format!("Workspace {used}, {layout}") };
    vec![
        ("text".into(), poke::text(&text.join(" · "))),
        ("tip".into(), poke::text(&tip)),
        ("shown".into(), poke::text(&used)),
        ("layout".into(), poke::text(layout)),
        ("paused".into(), Json::Bool(paused)),
        ("screens".into(), Json::Array(screens)),
        ("fronts".into(), Json::Array(fronts)),
    ]
}

fn number(value: impl ToString) -> Json {
    Json::Number(value.to_string())
}

#[cfg(test)]
mod tests {
    use mochi_core::geometry::Rect;
    use mochi_core::json;

    use super::*;
    use crate::config::Config;
    use crate::layout::Layout;
    use crate::world::Screen;

    #[test]
    fn a_bar_shows_which_is_in_use_and_which_calls() {
        let screen = |name: &str, x| Screen {
            name: name.into(),
            key: name.into(),
            work: Rect::new(x, 0, 1920, 1080),
            scale: 1.0,
        };
        let mut world = World::new(vec![screen("A", 0), screen("B", 1920)], &Config::default()).unwrap();
        let says = |world: &World, paused, key: &str| {
            let fields = bar(world, paused);
            fields.iter().find(|(name, _)| name == key).and_then(|(_, value)| value.as_str()).unwrap().to_string()
        };
        for (id, to) in [(7, "10"), (8, "3")] {
            world.open(id, "A", Rect::new(50, 50, 600, 400), false);
            world.send_to(to);
        }
        world.call(7);
        assert_eq!(says(&world, false, "text"), "[1] 3 10! · (2)");
        world.show("10");
        world.open(9, "B", Rect::new(2000, 50, 600, 400), false);
        assert_eq!(says(&world, true, "text"), "3 (10!) · [2] · paused");
        let fronts = |world: &World| bar(world, false).pop().unwrap().1;
        assert_eq!(fronts(&world), Json::Array(vec![number(9), number(8), number(7)]), "in the order of their names");
        assert_eq!(
            (says(&world, false, "tip"), says(&world, false, "shown")),
            ("Workspace 2, dwindle".into(), "2".into())
        );
    }

    #[test]
    fn separate_numbers_are_short_on_the_bar_and_full_for_scripts() {
        let screen = |name: &str, x| Screen {
            name: name.into(),
            key: name.into(),
            work: Rect::new(x, 0, 1920, 1080),
            scale: 1.0,
        };
        let config = Config::parse("[workspaces]\nseparate = true").unwrap();
        let mut world = World::new(vec![screen("A", 0), screen("B", 1920)], &config).unwrap();
        world.open(7, "A", Rect::new(50, 50, 600, 400), false);
        world.open(8, "B", Rect::new(2000, 50, 600, 400), false);
        world.show(&world.named("2"));
        let text = |world: &World| bar(world, false)[0].1.as_str().unwrap().to_string();
        assert_eq!(text(&world), "(1) · 1 [2]");
        world.set_screens(vec![screen("A", 0)]);
        assert_eq!(text(&world), "1 2:1 [2:2]");
        let fields = status(&world, None, false, None, |_| String::new());
        let names: Vec<_> = fields[3].1.items().iter().map(|own| own.get("name").unwrap().as_str().unwrap()).collect();
        assert_eq!(names, ["1:1", "2:1", "2:2"]);
    }

    #[test]
    fn says_what_is_where_in_words_a_script_can_read() {
        let screen = |name: &str, x| Screen {
            name: name.into(),
            key: name.into(),
            work: Rect::new(x, 0, 1920, 1080),
            scale: 1.0,
        };
        let mut world = World::new(vec![screen("A", 0), screen("B", 1920)], &Config::default()).unwrap();
        let place = Rect::new(50, 50, 600, 400);
        world.open(7, "A", place, false);
        world.open(8, "A", place, true);
        world.send_to("mail");
        world.call(8);
        world.minimise(8);
        world.set_layout(Layout::Master);
        let fields = status(&world, Some(7), true, Some("resize"), |id| format!("app \"{id}\""));
        let read = json::parse(&Json::Object(fields.clone()).to_string()).unwrap();
        assert_eq!(read, Json::Object(fields.clone()));
        let names: Vec<_> = read.get("workspaces").unwrap().items().iter().map(|w| w.get("name").unwrap()).collect();
        assert_eq!(names, [&poke::text("1"), &poke::text("2"), &poke::text("mail")]);
        let words = "Mochi Tiles is paused and moves nothing.\nMode resize is on.\n\
            workspace 1: screen 1, master, shown, in use\n    7 app \"7\", in front\n\
            workspace 2: screen 2, dwindle, shown\n\
            workspace mail: screen 1, dwindle, asks for attention\n    8 app \"8\", floats, minimised, asks for attention";
        assert_eq!(plain(&fields), words);
    }
}
