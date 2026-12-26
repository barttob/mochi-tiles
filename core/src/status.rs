//! What there is, for other programs: every workspace with its windows, in JSON or as text.

use mochi_core::json::Json;
use mochi_core::poke::{self, Fields};

use crate::Id;
use crate::world::{World, order};

/// The workspaces by their names, numbers first. `focused` is the window that has the keyboard, if it is one of the
/// world's, and `program` says whose a window is.
pub fn status(world: &World, focused: Option<Id>, paused: bool, program: impl Fn(Id) -> String) -> Fields {
    let mut all = Vec::new();
    for (at, desk) in world.desks().iter().enumerate() {
        let shown = std::iter::once((true, &desk.workspace));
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
                ("urgent", Json::Bool(world.is_urgent(id))),
            ])
        });
        poke::object([
            ("name", poke::text(&workspace.name)),
            ("screen", number(at + 1)),
            ("shown", Json::Bool(shown)),
            ("in_use", Json::Bool(workspace.name == *in_use)),
            ("urgent", Json::Bool(workspace.all().any(|id| world.is_urgent(id)))),
            ("layout", poke::text(workspace.layout.name())),
            ("windows", Json::Array(windows.collect())),
        ])
    });
    let workspaces = Json::Array(workspaces.collect());
    vec![
        ("paused".into(), Json::Bool(paused)),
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
    for workspace in field("workspaces").map(Json::items).unwrap_or_default() {
        let flags = is(workspace, &[("shown", "shown"), ("in_use", "in use"), ("urgent", "asks for attention")]);
        let [name, screen, layout] = ["name", "screen", "layout"].map(|key| show(workspace, key));
        out.push(format!("workspace {name}: screen {screen}, {layout}{flags}"));
        for window in workspace.get("windows").map(Json::items).unwrap_or_default() {
            let flags = [
                ("floating", "floats"),
                ("fullscreen", "has the whole screen"),
                ("minimised", "minimised"),
                ("urgent", "asks for attention"),
            ];
            let front = if window.get("id") == field("focused") { ", in front" } else { "" };
            out.push(format!("    {} {}{front}{}", show(window, "id"), show(window, "program"), is(window, &flags)));
        }
    }
    out.join("\n")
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
        let fields = status(&world, Some(7), true, |id| format!("app \"{id}\""));
        let read = json::parse(&Json::Object(fields.clone()).to_string()).unwrap();
        assert_eq!(read, Json::Object(fields.clone()));
        let names: Vec<_> = read.get("workspaces").unwrap().items().iter().map(|w| w.get("name").unwrap()).collect();
        assert_eq!(names, [&poke::text("1"), &poke::text("2"), &poke::text("mail")]);
        let words = "Mochi Tiles is paused and moves nothing.\n\
            workspace 1: screen 1, master, shown, in use\n    7 app \"7\", in front\n\
            workspace 2: screen 2, dwindle, shown\n\
            workspace mail: screen 1, dwindle, asks for attention\n    8 app \"8\", floats, minimised, asks for attention";
        assert_eq!(plain(&fields), words);
    }
}
