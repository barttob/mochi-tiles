//! mochi-tiles.exe: reads the command line and runs what it asks for.
//!
//! Only `start` moves the user's windows, and only `restore` and quitting put them back.

#![windows_subsystem = "windows"]

mod args;
mod crash_test;
mod found;
mod mover;
mod plan;
mod render;
mod resident;
mod shortcuts;
mod view;
mod way_back;
mod why;

use std::path::PathBuf;
use std::process::ExitCode;

use args::Role;
use tiles_core::config::Config;

fn main() -> ExitCode {
    mochi_windows::system::attach_parent_console();
    let role = match args::parse(std::env::args().skip(1)) {
        Ok(role) => role,
        Err(error) => {
            eprintln!("mochi-tiles: {error}\n\n{}", args::USAGE);
            return ExitCode::from(2);
        }
    };
    let done = match role {
        Role::Plan(options) => settings(options.config.clone()).and_then(|config| plan::run(&options, &config)),
        Role::Why { program, config } => why::run(program.as_deref(), || settings(config)),
        Role::Render(options) => render::run(&options),
        Role::Check { config } => settings(config).map(|_| println!("ok")),
        Role::Start { config, only } => settings(config).and_then(|config| resident::start(config, only)),
        Role::Quit => {
            resident::quit().map(|ran| println!("{}", if ran { "every window is back" } else { "it does not run" }))
        }
        Role::Restore { state } => restore(state),
        Role::CrashTest { runs } => crash_test::run(runs),
        Role::Keeper { watch, state } => way_back::keep(watch, &state),
        Role::Dummies => crash_test::dummies(),
        Role::Shuffle { state, windows } => crash_test::shuffle(state, &windows),
        Role::Help => {
            println!("{}", args::USAGE);
            Ok(())
        }
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("mochi-tiles: {error}");
            ExitCode::FAILURE
        }
    }
}

fn restore(state: Option<PathBuf>) -> Result<(), String> {
    // One that runs would only move them again. Should it hang, its windows are put back without it.
    if state.is_none() {
        match resident::quit() {
            Ok(true) => {
                println!("every window is back");
                return Ok(());
            }
            Ok(false) => {}
            Err(error) => eprintln!("mochi-tiles: {error}"),
        }
    }
    let state = state.map_or_else(way_back::default_state, Ok)?;
    let done = way_back::restore(&state)?;
    println!("{} windows put back", done.back);
    if done.left == 0 {
        return Ok(());
    }
    Err(format!("{} did not come back, because their program hangs or runs as administrator; try again", done.left))
}

/// The settings in `path`, or in %APPDATA%\MochiTiles\tiles.toml, which need not exist.
fn settings(path: Option<PathBuf>) -> Result<Config, String> {
    let own = || Some(PathBuf::from(std::env::var_os("APPDATA")?).join("MochiTiles").join("tiles.toml"));
    let named = path.is_some();
    let Some(path) = path.or_else(own) else { return Ok(Config::default()) };
    match std::fs::read_to_string(&path) {
        Ok(text) => Config::parse(text.trim_start_matches('\u{feff}'))
            .map_err(|error| format!("{} line {}: {}", path.display(), error.line, error.message)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound && !named => Ok(Config::default()),
        Err(error) => Err(format!("cannot read {}: {error}", path.display())),
    }
}
