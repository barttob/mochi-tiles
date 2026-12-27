//! The way back: what each window was like is on the disk before it is changed, and a second process, the keeper, puts
//! all of them back should this one die.
//!
//! Order matters: the keeper watches before the first window is written down, and a window is on the disk before it is
//! changed, so there is no moment where a crash leaves one hidden with nobody to bring it back.

use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use mochi_core::taskbar::Owner;
use mochi_windows::toplevel::WindowId;
use mochi_windows::{monitors, process};
use tiles_core::way_back::{Saved, Was};
use tiles_windows::hiding::{self, Hiding};
use tiles_windows::state;

const DETACHED_PROCESS: u32 = 0x0000_0008;
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;

/// How long windows get to come back after each time they are asked, milliseconds. A window that comes to a screen
/// with another scale resizes itself afterwards, and its program may be busy.
const WAITS: [u64; 4] = [120, 120, 240, 480];
/// How long the keeper of a run that died gets to finish before the next run does it: longer than all of `WAITS`.
const KEEPER_TIME: Duration = Duration::from_millis(1500);
/// How long the keeper tries to read what is written down.
const PATIENCE: Duration = Duration::from_secs(3);
/// How long the keeper goes on trying to show windows that only Explorer can, which may have crashed too, and how often.
const EXPLORER_TIME: Duration = Duration::from_secs(10 * 60);
const EXPLORER_AGAIN: Duration = Duration::from_secs(1);
/// What the keeper says once it watches.
const WATCHING: &str = "watching";

/// Where the windows are written down: %LOCALAPPDATA%\MochiTiles\windows.state.
pub fn default_state() -> Result<PathBuf, String> {
    let local = std::env::var_os("LOCALAPPDATA").ok_or("Windows does not say where %LOCALAPPDATA% is")?;
    Ok(PathBuf::from(local).join("MochiTiles").join("windows.state"))
}

/// What is going to be changed about a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// Its colour, and nothing else.
    Border,
    /// Its place, whether it can be seen, or anything else.
    Any,
}

/// Leave to change windows, for as long as it lives. Dropped, it puts every one of them back.
pub struct WayBack {
    state: PathBuf,
    saved: Saved,
    keeper: Child,
}

impl WayBack {
    /// Puts back what a run that died left behind, and starts the keeper. Fails while another run has windows.
    pub fn start(state: PathBuf) -> Result<Self, String> {
        let since = Instant::now();
        while let Some((left, _)) = read(&state)? {
            if is_running(left.owner) {
                return Err(format!("Mochi Tiles runs already, as process {}", left.owner.pid));
            }
            if since.elapsed() > KEEPER_TIME {
                restore(&state)?;
                break;
            }
            thread::sleep(Duration::from_millis(30));
        }
        // What does not come back even now, because its program hangs, stays written down as it was at first.
        let left = read(&state)?.map(|(saved, _)| saved.windows).unwrap_or_default();
        let pid = std::process::id();
        let started = process::start_time(pid).map_err(|error| error.to_string())?;
        if let Some(folder) = state.parent() {
            fs::create_dir_all(folder).map_err(|error| format!("cannot make {}: {error}", folder.display()))?;
        }
        let keeper = start_keeper(&state)?;
        let way_back = Self { state, saved: Saved { owner: Owner { pid, started }, windows: left }, keeper };
        if !way_back.saved.windows.is_empty() {
            write(&way_back.state, &way_back.saved)?;
        }
        Ok(way_back)
    }

    /// Writes down what these windows are like, unless they are written down already, and returns those that may be
    /// changed so now. Those that are gone, or whose process Windows does not tell about, may not.
    pub fn take(&mut self, windows: &[WindowId], change: Change) -> Result<Vec<WindowId>, String> {
        if !matches!(self.keeper.try_wait(), Ok(None)) {
            self.keeper = start_keeper(&self.state)?;
        }
        let mut saved = self.saved.clone();
        saved.windows.retain(state::is_there);
        let mut taken = Vec::with_capacity(windows.len());
        for &id in windows {
            let at = saved.windows.iter().position(|was| was.id == id.raw());
            // With only its border changed so far, what it is like now is what it was like, wherever its user put it.
            if at.is_none_or(|at| saved.windows[at].border_only && change == Change::Any) {
                let Ok(was) = state::read(id) else { continue };
                let was = Was { border_only: change == Change::Border, ..was };
                match at {
                    Some(at) => saved.windows[at] = was,
                    None => saved.windows.push(was),
                }
            }
            taken.push(id);
        }
        if saved != self.saved {
            write(&self.state, &saved)?;
            self.saved = saved;
        }
        Ok(taken)
    }

    /// Puts some windows back for good, and forgets those that are back. Returns the others. May wait for their programs, as
    /// `restore` does.
    pub fn release(&mut self, windows: &[WindowId]) -> Result<Vec<WindowId>, String> {
        let mut saved = self.saved.clone();
        let is_one = |was: &mut Was| windows.contains(&WindowId::from_raw(was.id));
        let ours: Vec<Was> = saved.windows.extract_if(.., is_one).filter(state::is_there).collect();
        let left = put_back(ours);
        let ids = left.iter().map(|was| WindowId::from_raw(was.id)).collect();
        saved.windows.extend(left);
        if saved != self.saved {
            write(&self.state, &saved)?;
            self.saved = saved;
        }
        Ok(ids)
    }

    /// The windows written down, which at the start are those that a run before could not put back.
    pub fn windows(&self) -> impl Iterator<Item = WindowId> + '_ {
        self.saved.windows.iter().map(|was| WindowId::from_raw(was.id))
    }

    pub fn keeper(&self) -> u32 {
        self.keeper.id()
    }
}

impl Drop for WayBack {
    fn drop(&mut self) {
        // From memory: the file may have been deleted, locked or damaged meanwhile.
        self.saved.windows.retain(state::is_there);
        let left = put_back(std::mem::take(&mut self.saved.windows));
        if !left.is_empty() {
            eprintln!("mochi-tiles: {} windows did not come back; `mochi-tiles restore` tries again", left.len());
            self.saved.windows = left;
            if let Err(error) = write(&self.state, &self.saved) {
                eprintln!("mochi-tiles: {error}");
            }
            // The keeper tries once more, when this process has ended.
            return;
        }
        match fs::remove_file(&self.state) {
            Err(error) if error.kind() != ErrorKind::NotFound => {
                eprintln!("mochi-tiles: cannot delete {}: {error}", self.state.display());
            }
            _ => {}
        }
        let _ = self.keeper.kill();
        let _ = self.keeper.wait();
    }
}

/// What `restore` did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Restored {
    pub back: usize,
    /// Windows that did not come back, because their program hangs or runs as administrator. They stay written down.
    pub left: usize,
}

/// Puts back every window written down in `state`, and forgets those that are back. While the run that wrote them
/// down is still going it forgets nothing, for that run may change them again.
pub fn restore(state: &Path) -> Result<Restored, String> {
    let Some((mut saved, wrong)) = read(state)? else { return Ok(Restored::default()) };
    saved.windows.retain(state::is_there);
    let all = saved.windows.len();
    saved.windows = put_back(saved.windows);
    let done = Restored { back: all - saved.windows.len(), left: saved.windows.len() };
    let others = saved.owner.pid != std::process::id() && is_running(saved.owner);
    if others {
        return Ok(done);
    }
    if !wrong.is_empty() {
        let kept = state.with_extension("broken");
        fs::copy(state, &kept).map_err(|error| format!("cannot write {}: {error}", kept.display()))?;
    }
    if saved.windows.is_empty() {
        match fs::remove_file(state) {
            // The keeper and `restore` may finish at once.
            Err(error) if error.kind() != ErrorKind::NotFound => {
                return Err(format!("cannot delete {}: {error}", state.display()));
            }
            _ => {}
        }
    } else {
        write(state, &saved)?;
    }
    if wrong.is_empty() {
        return Ok(done);
    }
    let lines: Vec<String> = wrong.iter().map(usize::to_string).collect();
    Err(format!("{} windows are back, but line {} could not be read", done.back, lines.join(", ")))
}

/// The keeper: waits for process `watch` to end, then puts back what it had changed.
pub fn keep(watch: u32, state: &Path) -> Result<(), String> {
    // With the handle open, a process that dies at once is noticed too.
    let handle = process::Watch::open(watch).map_err(|error| error.to_string())?;
    let mut out = std::io::stdout();
    writeln!(out, "{WATCHING}").and_then(|()| out.flush()).map_err(|error| error.to_string())?;
    handle.wait();
    let since = Instant::now();
    let done = put_back_of(watch, state, since);
    crate::bar::ended(state, watch);
    done
}

/// Puts back what process `watch`, which has ended, had changed.
fn put_back_of(watch: u32, state: &Path, since: Instant) -> Result<(), String> {
    let log_file = state.with_file_name("keeper.log");
    let found =
        read_patiently(state, since).inspect_err(|error| log(&log_file, &format!("process {watch} died; {error}")))?;
    match found {
        // It put everything back itself, or a newer run has windows of its own.
        None => return Ok(()),
        Some((saved, wrong)) if saved.owner.pid != watch && wrong.is_empty() => return Ok(()),
        Some(_) => {}
    }
    let done = restore(state);
    let ms = since.elapsed().as_millis();
    let line = match &done {
        Ok(Restored { back, left: 0 }) => format!("process {watch} died; {back} windows back in {ms} ms"),
        Ok(Restored { back, left }) => {
            format!("process {watch} died; {back} windows back in {ms} ms, {left} did not come back")
        }
        Err(error) => format!("process {watch} died; {error}"),
    };
    log(&log_file, &line);
    if done.as_ref().is_ok_and(|done| done.left > 0) {
        let shown = uncover_later(watch, state)?;
        if shown > 0 {
            log(
                &log_file,
                &format!("{shown} hidden windows back once Explorer was, after {} s", since.elapsed().as_secs()),
            );
        }
    }
    done.map(drop)
}

/// Goes on with the windows that are still cloaked, which only Explorer changes, until it is there. The others that did not come back are
/// left alone: their user may have done something with them meanwhile. Returns how many came back.
fn uncover_later(watch: u32, state: &Path) -> Result<usize, String> {
    // Neither `restore` nor a new run has taken over.
    let ours = || Ok::<_, String>(read(state)?.map(|(saved, _)| saved).filter(|saved| saved.owner.pid == watch));
    let is_hidden = |was: &mut Was| {
        let id = WindowId::from_raw(was.id);
        state::is_there(was) && hiding::is_marked(id) && hiding::is_cloaked(id)
    };
    let (since, mut shown) = (Instant::now(), 0);
    while since.elapsed() < EXPLORER_TIME {
        let Some(mut saved) = ours()? else { break };
        let hidden: Vec<Was> = saved.windows.extract_if(.., is_hidden).collect();
        if hidden.is_empty() {
            break;
        }
        let count = hidden.len();
        let left = if state::desktop().is_some() { put_back(hidden) } else { hidden };
        if left.len() < count && ours()?.is_some() {
            shown += count - left.len();
            saved.windows.extend(left);
            saved.windows.retain(state::is_there);
            if saved.windows.is_empty() {
                let _ = fs::remove_file(state);
            } else {
                write(state, &saved)?;
            }
        }
        thread::sleep(EXPLORER_AGAIN);
    }
    Ok(shown)
}

/// Another program, such as a backup, may have the file open for a moment.
fn read_patiently(state: &Path, since: Instant) -> Result<Option<(Saved, Vec<usize>)>, String> {
    loop {
        match read(state) {
            Err(_) if since.elapsed() < PATIENCE => thread::sleep(Duration::from_millis(50)),
            done => return done,
        }
    }
}

/// Asks the windows to be as they were until they are; returns those that are not in the end.
fn put_back(mut windows: Vec<Was>) -> Vec<Was> {
    let mut hiding = Hiding::new();
    for wait in WAITS {
        if windows.is_empty() {
            break;
        }
        let screens = monitors::all();
        windows.iter().for_each(|was| state::put_back(was, &screens));
        // Last, so that they appear in their places, and so that an Explorer that hangs holds up no others.
        windows.iter().for_each(|was| hiding.put_back(WindowId::from_raw(was.id)));
        // Also when all seem back at once: what the run that died asked for may still be on its way.
        thread::sleep(Duration::from_millis(wait));
        windows.retain(|was| {
            if !state::is_there(was) {
                return false;
            }
            let id = WindowId::from_raw(was.id);
            let back = state::is_back(was, &screens) && hiding.is_back(id);
            if back {
                hiding::unmark(id);
            }
            !back
        });
    }
    windows
}

fn is_running(owner: Owner) -> bool {
    owner.pid != 0 && process::is_running(owner.pid, owner.started)
}

/// What is written down, with the lines that cannot be read; None when nothing is.
fn read(state: &Path) -> Result<Option<(Saved, Vec<usize>)>, String> {
    match fs::read(state) {
        Ok(bytes) => Ok(Some(Saved::parse(&String::from_utf8_lossy(&bytes)))),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("cannot read {}: {error}", state.display())),
    }
}

/// Whoever reads the file sees the old one or the new one, never half of it.
pub fn replace(path: &Path, text: &str) -> Result<(), String> {
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, text)
        .and_then(|()| fs::rename(&temporary, path))
        .map_err(|error| format!("cannot write {}: {error}", path.display()))
}

fn write(state: &Path, saved: &Saved) -> Result<(), String> {
    replace(state, &saved.to_text())
}

fn log(path: &Path, line: &str) {
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{line}");
    }
}

/// Starts the keeper and waits until it watches this process.
fn start_keeper(state: &Path) -> Result<Child, String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let spawn = |flags| {
        Command::new(&exe)
            .args(["keeper", "--watch", &std::process::id().to_string(), "--state"])
            .arg(state)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(flags)
            .spawn()
    };
    // Out of this process's job if that is allowed, so that whoever ends the job does not end the keeper with it.
    let flags = DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP;
    let mut keeper = spawn(flags | CREATE_BREAKAWAY_FROM_JOB)
        .or_else(|_| spawn(flags))
        .map_err(|error| format!("cannot start the keeper: {error}"))?;
    let mut line = String::new();
    if let Some(out) = keeper.stdout.take() {
        let _ = BufReader::new(out).read_line(&mut line);
    }
    if line.trim() == WATCHING {
        return Ok(keeper);
    }
    let _ = keeper.kill();
    let _ = keeper.wait();
    Err("the keeper did not start, and without it no window is touched".into())
}
