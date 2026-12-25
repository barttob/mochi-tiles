//! Keeps the arrangement of the windows on the disk while the program runs, on a thread of its own, and has the next start
//! go on with it.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use tiles_core::config::program;

use crate::way_back;

/// How long nothing has to change before it is written.
const QUIET: Duration = Duration::from_secs(1);

pub struct Memory {
    texts: Option<Sender<String>>,
    thread: Option<JoinHandle<()>>,
    /// What was handed over last.
    last: String,
}

/// %LOCALAPPDATA%\MochiTiles\arrangement.state. A run for one program has its own, so that it does not cost the others
/// their places; None when its name cannot be a file's.
fn path(only: Option<&str>) -> Option<PathBuf> {
    let state = way_back::default_state().ok()?;
    let Some(only) = only else { return Some(state.with_file_name("arrangement.state")) };
    let only = program(only).to_lowercase();
    let is_plain = |c: char| c.is_alphanumeric() || "-_ ".contains(c);
    only.chars().all(is_plain).then(|| state.with_file_name(format!("arrangement-{only}.state")))
}

/// What the last run left, if any.
pub fn read(only: Option<&str>) -> Option<String> {
    let path = path(only)?;
    let text = fs::read_to_string(&path);
    if let Err(error) = &text
        && error.kind() != ErrorKind::NotFound
    {
        eprintln!("mochi-tiles: cannot read {}: {error}", path.display());
    }
    text.ok()
}

impl Memory {
    /// What the last run left, and the thread that writes from now on. Without a place to write to, nothing is kept.
    pub fn start(only: Option<&str>) -> (Self, Option<String>) {
        let mut memory = Self { texts: None, thread: None, last: String::new() };
        let Some(path) = path(only) else { return (memory, None) };
        let text = read(only);
        let (texts, changes) = mpsc::channel();
        let write = move || write_all(&path, &changes);
        if let Ok(thread) = thread::Builder::new().name("tiles-memory".into()).spawn(write) {
            (memory.texts, memory.thread) = (Some(texts), Some(thread));
        }
        (memory, text)
    }

    /// Has the arrangement written down soon, if it is another one. Never waits.
    pub fn note(&mut self, text: String) {
        if let Some(texts) = self.texts.as_ref().filter(|_| text != self.last) {
            let _ = texts.send(text.clone());
            self.last = text;
        }
    }
}

impl Drop for Memory {
    /// What changed last is written at once.
    fn drop(&mut self) {
        self.texts = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn write_all(path: &Path, changes: &Receiver<String>) {
    let mut told = false;
    while let Ok(mut text) = changes.recv() {
        // Windows that open or are dragged change it many times in a row.
        let ended = loop {
            match changes.recv_timeout(QUIET) {
                Ok(newer) => text = newer,
                Err(error) => break error == RecvTimeoutError::Disconnected,
            }
        };
        if let Err(error) = way_back::replace(path, &text)
            && !std::mem::replace(&mut told, true)
        {
            eprintln!("mochi-tiles: {error}");
        }
        if ended {
            return;
        }
    }
}
