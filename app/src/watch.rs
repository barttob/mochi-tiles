//! The watch role: a line for each change, told by the Mochi Tiles that runs to a pipe of the one that watches. So it
//! waits for nobody, and nothing polls.

use std::io::Write as _;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use mochi_core::json::Json;
use mochi_windows::pipe::{self, PipeServer};
use mochi_windows::{process, tiles};
use tiles_core::command::Request;

use crate::ask::{NOT_RUNNING, ask};

const ANSWER: Duration = Duration::from_millis(500);
/// How long until one that did not take a line is told again.
const AGAIN: Duration = Duration::from_secs(1);

/// The pipe of the process that watches.
fn pipe_of(pid: u32) -> String {
    format!("{}-watch-{pid}", tiles::pipe_name())
}

/// Prints what there is now, and again after each change, until Mochi Tiles ends or nobody reads any more.
pub fn run() -> Result<(), String> {
    let own = std::process::id();
    let (tell, lines) = mpsc::channel();
    let ended = tell.clone();
    // Whoever reads this may be slow, and is not to hold up the one that tells.
    let on_line = move |line| {
        let _ = tell.send(Some(line));
        "ok".into()
    };
    let _server = PipeServer::start_at(&pipe_of(own), on_line).map_err(|error| error.to_string())?;
    let fields = ask(&Request::Watch(own)).unwrap_or_else(|| Err(NOT_RUNNING.into()))?;
    let pid = fields.iter().find_map(|(key, value)| match value {
        Json::Number(pid) if key == "pid" => pid.parse().ok(),
        _ => None,
    });
    let pid = pid.ok_or("Mochi Tiles gave an answer this version cannot read")?;
    let wait = move || {
        // One that is gone already cannot be opened.
        if let Ok(process) = process::Watch::open(pid) {
            process.wait();
        }
        let _ = ended.send(None);
    };
    thread::Builder::new().name("tiles-end".into()).spawn(wait).map_err(|error| error.to_string())?;
    let mut out = std::io::stdout();
    while let Ok(Some(line)) = lines.recv() {
        if writeln!(out, "{line}").and_then(|()| out.flush()).is_err() {
            break;
        }
    }
    Ok(())
}

/// A process that watches, on the side of the one that tells.
pub struct Watcher {
    lines: Sender<String>,
    last: String,
}

impl Watcher {
    pub fn new(pid: u32) -> Result<Self, String> {
        let (lines, told) = mpsc::channel();
        let tell = move || tell(&pipe_of(pid), &told);
        thread::Builder::new().name("tiles-watch".into()).spawn(tell).map_err(|error| error.to_string())?;
        Ok(Self { lines, last: String::new() })
    }

    /// Tells it what there is now, if that is something else than before. Never waits. False when it is gone.
    pub fn note(&mut self, line: &str) -> bool {
        if self.last == line {
            return true;
        }
        self.last = line.into();
        self.lines.send(line.into()).is_ok()
    }
}

/// Runs until the pipe is gone, or this program ends.
fn tell(pipe: &str, lines: &Receiver<String>) {
    while let Ok(mut line) = lines.recv() {
        loop {
            // For one that lags behind only the last counts.
            line = lines.try_iter().last().unwrap_or(line);
            match pipe::send_to(pipe, &line, ANSWER) {
                Ok(_) => break,
                // The shared crate's words for a pipe that is not there.
                Err(error) if error == "Mochi is not running" => return,
                Err(_) => {}
            }
            match lines.recv_timeout(AGAIN) {
                Ok(newer) => line = newer,
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }
}
