//! Proves the way back: ends a process that shuffles windows by force, at random moments, and looks whether every
//! window is as it was. Only ever touches windows it opened itself.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use mochi_core::geometry::Rect;
use mochi_core::snap::Shown;
use mochi_windows::toplevel::{self, WindowId};
use mochi_windows::window::{self, Window, WindowEvent, WindowKind, WindowSpec};
use mochi_windows::{monitors, placement, process, tasks, tiles};
use tiles_core::way_back::Was;
use tiles_windows::hiding::{self, Hiding};
use tiles_windows::state::{self, Border};

use crate::way_back::{self, Change, WayBack};

const WINDOWS: usize = 6;
/// The longest a run lives, milliseconds. Starting its keeper is in it, so some die before they touch a window.
const LONGEST: u64 = 700;
/// How long the windows may take to be back.
const PATIENCE: Duration = Duration::from_secs(4);

/// A child process that is ended with this one's interest in it.
struct Ended(Child);

impl Drop for Ended {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub fn run(runs: u32) -> Result<(), String> {
    let folder = std::env::temp_dir().join(format!("mochi-tiles-crash-{}", std::process::id()));
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let done = crashes(runs, &folder.join("windows.state"));
    let _ = std::fs::remove_dir_all(&folder);
    done
}

fn crashes(runs: u32, state: &Path) -> Result<(), String> {
    let mut dummies = Ended(start(&["dummies"], Stdio::piped())?);
    let ids = line(&mut dummies.0)?;
    let ids: Vec<&str> = ids.split_whitespace().collect();
    let windows: Vec<WindowId> = ids.iter().filter_map(|id| id.parse().ok()).map(WindowId::from_raw).collect();
    // They maximise and settle on their own thread.
    thread::sleep(Duration::from_millis(600));
    let before = look(&windows)?;
    let state_arg = state.to_string_lossy();
    let arguments: Vec<&str> = ["shuffle", "--state", &state_arg].into_iter().chain(ids).collect();

    let mut random = Random::new();
    let (mut slowest, mut bad, mut changed, mut focus) = (Duration::ZERO, 0, 0, 0);
    for run in 1..=runs {
        // Every fourth time the keeper dies as well, and `restore` has to do it.
        let both = run % 4 == 0;
        let mut shuffle = Ended(start(&arguments, Stdio::null())?);
        let keeper = if both { line(&mut shuffle.0)?.trim().parse().ok() } else { None };
        thread::sleep(Duration::from_millis(random.below(LONGEST)));
        if let Some(keeper) = keeper {
            process::end(keeper).map_err(|error| format!("cannot end the keeper: {error}"))?;
        }
        drop(shuffle);
        let since = Instant::now();
        changed += u32::from(look(&windows)? != before);
        let front = toplevel::foreground();
        if both {
            let restore = start(&["restore", "--state", &state_arg], Stdio::null())?.wait();
            if !restore.is_ok_and(|code| code.success()) {
                println!("run {run}: restore failed");
            }
        }
        while !is_well(state, &windows, &before) && since.elapsed() < PATIENCE {
            thread::sleep(Duration::from_millis(10));
        }
        slowest = slowest.max(since.elapsed());
        // Another program's window may come forward meanwhile, which is the user's doing.
        let ours = toplevel::foreground().filter(|now| front != Some(*now));
        if let Some(at) = ours.and_then(|now| windows.iter().position(|&id| id == now)) {
            focus += 1;
            println!(
                "run {run}: window {} came to the front, was {:?}",
                at + 1,
                front.map(|id| toplevel::AppWindow::of(id).class)
            );
        }
        if !is_well(state, &windows, &before) {
            bad += 1;
            for (was, now) in before.iter().zip(look(&windows)?).filter(|(was, now)| *was != now) {
                println!("run {run}: was {was:?}\n       is {now:?}");
            }
            for (at, id) in windows.iter().enumerate() {
                let (cloaked, mark) = (hiding::is_cloaked(*id), tasks::workspace(*id));
                if cloaked || mark.is_some() {
                    println!("run {run}: window {} is cloaked: {cloaked}, with the mark {mark:?}", at + 1);
                }
            }
            println!("run {run}: written down still: {}", state.exists());
            // The next run starts from good windows again, or it would only repeat this one's news.
            way_back::restore(state)?;
        }
    }
    println!("{runs} ends by force, {changed} of them with windows changed, {} with the keeper ended too", runs / 4);
    println!("{bad} left a window wrong; the slowest was back after {} ms", slowest.as_millis());
    println!("{focus} times one came to the front while it was put back");
    if bad == 0 { Ok(()) } else { Err(format!("{bad} of {runs} runs left windows behind")) }
}

fn look(windows: &[WindowId]) -> Result<Vec<Was>, String> {
    windows.iter().map(|&id| state::read(id).map_err(|error| format!("a test window is gone: {error}"))).collect()
}

fn is_well(state: &Path, windows: &[WindowId], before: &[Was]) -> bool {
    !state.exists()
        && look(windows).is_ok_and(|now| now == before)
        && windows.iter().all(|&id| tasks::workspace(id).is_none() && !hiding::is_cloaked(id))
}

fn start(arguments: &[&str], stdin: Stdio) -> Result<Child, String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let mut command = Command::new(exe);
    command.args(arguments).stdin(stdin).stdout(Stdio::piped()).stderr(Stdio::inherit());
    command.spawn().map_err(|error| error.to_string())
}

fn line(child: &mut Child) -> Result<String, String> {
    let mut line = String::new();
    let out = child.stdout.take().ok_or("a test process has no output")?;
    BufReader::new(out).read_line(&mut line).map_err(|error| error.to_string())?;
    Ok(line)
}

/// The dummies role: opens windows of several kinds, prints them, and stays until its input ends.
pub fn dummies() -> Result<(), String> {
    let mut ids = String::new();
    for index in 0..WINDOWS {
        let title = format!("Mochi Tiles test {}", index + 1);
        let at = 60 * index as i32;
        let spec = WindowSpec { title: &title, kind: WindowKind::Normal, rect: Rect::new(80 + at, 80 + at, 640, 400) };
        let window = Window::create(&spec, |window, event| {
            if event == WindowEvent::CloseRequested {
                window.destroy();
            }
        });
        let window = window.map_err(|error| error.to_string())?;
        let id = window.id();
        state::show(id);
        match index {
            1 => placement::show(id, Shown::Maximised),
            2 => state::set_topmost(id, true),
            _ => {}
        }
        ids += &format!("{} ", id.raw());
    }
    say(&ids)?;
    // Whoever started this one is gone when the input ends, however it went.
    thread::spawn(|| {
        let _ = std::io::stdin().read(&mut [0]);
        std::process::exit(0);
    });
    window::run_message_loop();
    Ok(())
}

/// The shuffle role: does to these windows all that Mochi Tiles will do, at random and without end.
pub fn shuffle(state: PathBuf, windows: &[isize]) -> Result<(), String> {
    let mut way_back = WayBack::start(state)?;
    say(&way_back.keeper().to_string())?;
    let mut random = Random::new();
    let mut hiding = Hiding::new();
    let work = monitors::all().first().ok_or("there is no screen")?.work;
    loop {
        let id = WindowId::from_raw(windows[random.below(windows.len() as u64) as usize]);
        let what = random.below(8);
        let change = if what == 7 { Change::Border } else { Change::Any };
        if way_back.take(&[id], change)?.is_empty() {
            return Err("a test window is gone".into());
        }
        match what {
            0 | 1 => {
                let mut side = |length: i32| 200 + random.below(length as u64 / 2) as i32;
                let (width, height) = (side(work.width), side(work.height));
                let _ = placement::place(id, Rect::new(work.x + width / 3, work.y + height / 3, width, height));
            }
            2 => {
                let _ = hiding.hide(id, "2", random.below(3) == 0);
            }
            // As it is hidden where Windows does not let it be cloaked.
            3 => {
                let _ = tiles::mark(id, "2");
                state::hide(id);
            }
            4 => {
                let _ = hiding.show(id);
            }
            5 => placement::show(id, if random.below(2) == 0 { Shown::Normal } else { Shown::Maximised }),
            6 => state::set_topmost(id, random.below(2) == 0),
            _ => {
                state::set_border(id, if random.below(2) == 0 { Border::Gone } else { Border::Colour([203, 166, 247]) })
            }
        }
        thread::sleep(Duration::from_millis(random.below(12)));
    }
}

fn say(line: &str) -> Result<(), String> {
    let mut out = std::io::stdout();
    writeln!(out, "{line}").and_then(|()| out.flush()).map_err(|error| error.to_string())
}

/// Numbers that need only differ from one run to the next (xorshift).
struct Random(u64);

impl Random {
    fn new() -> Self {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |time| time.as_nanos() as u64);
        Self(now | 1)
    }

    fn below(&mut self, limit: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % limit
    }
}
