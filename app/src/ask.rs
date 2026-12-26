//! The run, state and commands roles, and how a second Mochi Tiles asks the one that runs.

use std::process::ExitCode;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use mochi_core::json::Json;
use mochi_core::poke::{self, Fields, Reply};
use mochi_windows::{pipe, tiles};
use tiles_core::command::{Command, Request};
use tiles_core::status;

use crate::resident;

/// How long to wait: longer than the one that runs does for itself, so that its reason arrives.
const ANSWER: Duration = Duration::from_secs(3);
/// How long a request may wait to be heard. With the time the one that runs takes at most, that is within `ANSWER`.
const GOOD_FOR: Duration = Duration::from_secs(1);
pub const NOT_RUNNING: &str = "Mochi Tiles does not run; `mochi-tiles start` starts it";

/// Asks the Mochi Tiles that runs. None when none does.
pub fn ask(request: &Request) -> Option<Reply> {
    match pipe::send_to(&tiles::pipe_name(), &request.line(now() + GOOD_FOR.as_millis() as u64), ANSWER) {
        Ok(line) => Some(poke::read_reply(&line)),
        // The shared crate's words for a pipe that is not there; it takes every server for the shell.
        Err(error) if error == "Mochi is not running" => None,
        Err(error) => Some(Err(error.replacen("Mochi", "Mochi Tiles", 1))),
    }
}

/// Milliseconds since 1970.
pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_millis() as u64)
}

/// Has a command done and says what came of it. With `json` that goes to standard output also when it failed; the exit
/// code says which it is.
pub fn run(command: &str, json: bool) -> ExitCode {
    let reply = Request::run(command).and_then(|request| match request {
        // Done when every window is back, not when it was heard.
        Request::Run(Command::Quit) => match resident::quit()? {
            true => Ok(Fields::new()),
            false => Err(NOT_RUNNING.into()),
        },
        request => ask(&request).unwrap_or_else(|| Err(NOT_RUNNING.into())),
    });
    say(&reply, json, |_| "ok".into())
}

/// Says what is on each workspace.
pub fn state(json: bool) -> ExitCode {
    say(&ask(&Request::State).unwrap_or_else(|| Err(NOT_RUNNING.into())), json, status::plain)
}

/// Prints an answer and has the exit code say whether it is a good one.
fn say(reply: &Reply, json: bool, plain: impl Fn(&Fields) -> String) -> ExitCode {
    match reply {
        _ if json => println!("{}", poke::reply_json(reply)),
        Ok(fields) => println!("{}", plain(fields)),
        Err(error) => eprintln!("mochi-tiles: {error}"),
    }
    if reply.is_ok() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// Lists every command.
pub fn list(json: bool) {
    if json {
        let entry = |(name, takes, about): (&str, &str, &str)| {
            let takes = if takes.is_empty() { Json::Null } else { poke::text(takes) };
            poke::object([("name", poke::text(name)), ("argument", takes), ("about", poke::text(about))])
        };
        let commands = Json::Array(Command::ABOUT.into_iter().map(entry).collect());
        return println!("{}", poke::reply_json(&Ok(vec![("commands".into(), commands)])));
    }
    for (name, takes, about) in Command::ABOUT {
        let takes = if takes.is_empty() { String::new() } else { format!("<{takes}>") };
        println!("{:<38} {about}", format!("{name} {takes}"));
    }
}
