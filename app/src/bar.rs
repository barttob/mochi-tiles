//! Keeps `status.json` for Mochi's Bar, on a thread of its own: the workspaces in few words, for its custom Bit. The shell is told to read
//! it again, so that it need not look every second.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use mochi_core::json::{self, Json};
use mochi_core::poke::{self, Fields};
use mochi_windows::pipe;

use crate::way_back;

const NAME: &str = "status.json";
/// The Bit has to have this id to be told.
const REFRESH: &str = "run bit.workspaces.refresh";
const ANSWER: Duration = Duration::from_millis(500);

pub struct Bar {
    texts: Option<Sender<Fields>>,
    thread: Option<JoinHandle<()>>,
    /// What was handed over last.
    last: Fields,
}

impl Bar {
    /// Without a place to write to, nothing is shown.
    pub fn start() -> Self {
        let mut bar = Self { texts: None, thread: None, last: Fields::new() };
        let Ok(state) = way_back::default_state() else { return bar };
        let (texts, changes) = mpsc::channel();
        let write = move || write_all(&state.with_file_name(NAME), &changes);
        if let Ok(thread) = thread::Builder::new().name("tiles-bar".into()).spawn(write) {
            (bar.texts, bar.thread) = (Some(texts), Some(thread));
        }
        bar
    }

    /// Has it shown, if it is something else than before. Never waits.
    pub fn note(&mut self, fields: Fields) {
        if let Some(texts) = self.texts.as_ref().filter(|_| fields != self.last) {
            let _ = texts.send(fields.clone());
            self.last = fields;
        }
    }
}

impl Drop for Bar {
    fn drop(&mut self) {
        self.texts = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn write_all(path: &Path, changes: &Receiver<Fields>) {
    let mut told = false;
    while let Ok(fields) = changes.recv() {
        // Behind by several, only the last counts.
        let mut fields = changes.try_iter().last().unwrap_or(fields);
        fields.push(("pid".into(), Json::Number(std::process::id().to_string())));
        if let Err(error) = write(path, fields)
            && !std::mem::replace(&mut told, true)
        {
            eprintln!("mochi-tiles: {error}");
        }
    }
    clear(path, std::process::id());
}

/// Has nothing shown any more after process `pid` ended, unless another one shows its own already. `state` is in the same folder.
pub fn ended(state: &Path, pid: u32) {
    let path: PathBuf = state.with_file_name(NAME);
    clear(&path, pid);
}

fn clear(path: &Path, pid: u32) {
    let json = fs::read_to_string(path).ok().and_then(|text| json::parse(&text));
    if json.is_some_and(|json| json.get("pid") == Some(&Json::Number(pid.to_string()))) {
        let off = [("text", ""), ("tip", "Mochi Tiles does not run")];
        // Not deleted, which the Bit would show as a mistake.
        let _ = write(path, off.map(|(key, value)| (key.to_string(), poke::text(value))).into());
    }
}

fn write(path: &Path, fields: Fields) -> Result<(), String> {
    way_back::replace(path, &Json::Object(fields).to_string())?;
    // Without the shell, or without the Bit, nobody shows it, which is no loss.
    let _ = pipe::send(REFRESH, ANSWER);
    Ok(())
}
