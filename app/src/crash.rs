//! Crash reports: a file for each time Mochi Tiles itself fails, kept on this PC. Nothing sends them.

use std::backtrace::{Backtrace, BacktraceStatus};
use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Write as _};
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use mochi_windows::crash::on_native_crash;
use mochi_windows::{locale, registry};

use crate::way_back;

/// How many are kept, the newest. A part that fails again and again must not fill the disk.
const KEPT: usize = 20;
/// A longer backtrace is cut.
const LONGEST: usize = 8 * 1024;
/// The file that says which one the user was told about last.
const SEEN: &str = "seen";

/// The first line of each report. Found out beforehand: one that dies does as little as it can.
static HEAD: OnceLock<String> = OnceLock::new();

/// When a report was written, in seconds, and which one of that second it is.
type Key = (u64, u32);

#[derive(Debug, PartialEq)]
pub struct Report {
    pub path: PathBuf,
    /// Local time, such as `2026-12-17 00:41`.
    pub when: String,
    /// Such as `panic: index out of bounds at app/src/mover.rs:42`.
    pub what: String,
}

/// From now on this process leaves a report if it fails; `role` says which part it is.
pub fn install(role: &str) {
    let build = registry::machine_string(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber");
    let _ = HEAD.set(format!(
        "Mochi Tiles {} ({role}), Windows build {}",
        env!("CARGO_PKG_VERSION"),
        build.as_deref().unwrap_or("unknown")
    ));
    let previous = std::panic::take_hook();
    // The program ends right after the hook, so the report is written first.
    std::panic::set_hook(Box::new(move |info| {
        write(&panicked(info));
        previous(info);
    }));
    on_native_crash(|crash| {
        write(&format!("crash: 0x{:08X} in {}+0x{:X}", crash.code, crash.module, crash.offset));
    });
}

/// Every report, newest first.
pub fn reports() -> Result<Vec<Report>, String> {
    Ok(listed(&folder()?).into_iter().filter_map(|(_, path)| read(path)).collect())
}

/// Whether one was written since this was asked last.
pub fn is_news() -> bool {
    folder().is_ok_and(|folder| is_news_in(&folder))
}

/// The `crashes` role.
pub fn list() -> Result<(), String> {
    let reports = reports()?;
    if reports.is_empty() {
        println!("Mochi Tiles has not crashed");
        return Ok(());
    }
    for Report { path, when, what } in reports {
        println!("{when}  {what}\n    {}", path.display());
    }
    println!("\nThese files stay on this PC. An error may quote a window's title, so read one before you pass it on.");
    Ok(())
}

fn folder() -> Result<PathBuf, String> {
    Ok(way_back::default_state()?.with_file_name("crashes"))
}

fn panicked(info: &PanicHookInfo) -> String {
    let payload = info.payload();
    let text = payload.downcast_ref::<&str>().copied();
    let message = text.or_else(|| payload.downcast_ref::<String>().map(String::as_str)).unwrap_or("(no message)");
    let at = info.location().map_or(String::new(), |at| format!(" at {}:{}", at.file(), at.line()));
    let trace = Backtrace::force_capture();
    let trace = if trace.status() == BacktraceStatus::Captured { trace.to_string() } else { String::new() };
    format!("panic: {message}{at}\n\n{}", cut(trace.trim_end()))
}

/// Whole lines, up to `LONGEST`.
fn cut(text: &str) -> &str {
    if text.len() <= LONGEST {
        return text;
    }
    let end = (0..=LONGEST).rev().find(|end| text.is_char_boundary(*end)).unwrap_or(0);
    text[..end].rfind('\n').map_or(&text[..end], |line| &text[..line])
}

fn write(what: &str) {
    let now = locale::now();
    let when = format!("{:04}-{:02}-{:02} {:02}:{:02}", now.year, now.month, now.day, now.hour, now.minute);
    let head = HEAD.get().map_or("Mochi Tiles", String::as_str);
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs());
    // It fails already; there is nobody left to tell.
    if let Ok(folder) = folder() {
        let _ = save(&folder, seconds, &format!("{head}\n{when}\n{}\n", what.trim_end()));
    }
}

/// Never replaces one: several threads or processes may fail within a second.
fn save(folder: &Path, seconds: u64, text: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(folder)?;
    for (_, old) in listed(folder).into_iter().skip(KEPT - 1) {
        let _ = fs::remove_file(old);
    }
    let mut more = 0;
    loop {
        let path = folder.join(match more {
            0 => format!("crash-{seconds}.txt"),
            _ => format!("crash-{seconds}-{more}.txt"),
        });
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => return file.write_all(text.as_bytes()).map(|()| path),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => more += 1,
            Err(error) => return Err(error),
        }
    }
}

/// None for a file that is no report.
fn key(name: &str) -> Option<Key> {
    let name = name.strip_prefix("crash-")?.strip_suffix(".txt")?;
    let (seconds, more) = name.split_once('-').unwrap_or((name, "0"));
    Some((seconds.parse().ok()?, more.parse().ok()?))
}

/// Newest first.
fn listed(folder: &Path) -> Vec<(Key, PathBuf)> {
    let files = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut found: Vec<_> = files.filter_map(|file| Some((key(file.file_name().to_str()?)?, file.path()))).collect();
    found.sort_by(|a, b| b.cmp(a));
    found
}

fn read(path: PathBuf) -> Option<Report> {
    let text = fs::read(&path).ok()?;
    let text = String::from_utf8_lossy(&text);
    let mut lines = text.lines().skip(1).map(str::to_string);
    Some(Report { when: lines.next().unwrap_or_default(), what: lines.next().unwrap_or_default(), path })
}

fn is_news_in(folder: &Path) -> bool {
    let Some((newest, path)) = listed(folder).into_iter().next() else { return false };
    let seen = fs::read_to_string(folder.join(SEEN)).ok().and_then(|name| key(name.trim()));
    if seen >= Some(newest) {
        return false;
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    if let Err(error) = way_back::replace(&folder.join(SEEN), &name) {
        eprintln!("mochi-tiles: {error}");
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_newest_reports_and_tells_of_each_once() {
        let folder = std::env::temp_dir().join(format!("mochi-tiles-reports-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        assert!(!is_news_in(&folder));

        let text = |what: &str| format!("Mochi Tiles 0.1.0 (start)\n2026-12-17 00:41\n{what}\n\n0: main\n");
        let first = save(&folder, 100, &text("panic: a at b.rs:1")).unwrap();
        assert!(is_news_in(&folder) && !is_news_in(&folder));
        let second = save(&folder, 100, &text("panic: again")).unwrap();
        assert!(is_news_in(&folder) && !is_news_in(&folder), "another one in the same second");
        let order: Vec<PathBuf> = listed(&folder).into_iter().map(|(_, path)| path).collect();
        assert_eq!(order, [second, first.clone()]);
        let report = Report { path: first.clone(), when: "2026-12-17 00:41".into(), what: "panic: a at b.rs:1".into() };
        assert_eq!(read(first), Some(report));

        fs::write(folder.join("notes.txt"), "mine").unwrap();
        // More digits, so that these sort by number and not by name.
        (1000..1030).for_each(|seconds| drop(save(&folder, seconds, "x").unwrap()));
        let kept: Vec<u64> = listed(&folder).iter().map(|((seconds, _), _)| *seconds).collect();
        assert_eq!(kept, (1010..1030).rev().collect::<Vec<_>>());
        assert!(folder.join("notes.txt").exists());
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn cuts_long_backtraces_at_a_line() {
        let long = "é frame\n".repeat(2000);
        let short = cut(&long);
        assert!(short.len() <= LONGEST && short.len() > LONGEST - 20 && short.ends_with("frame"));
        assert_eq!(cut("0: main"), "0: main");
        assert!(cut(&"é".repeat(LONGEST)).len() <= LONGEST);
    }
}
