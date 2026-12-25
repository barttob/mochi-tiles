//! mochi-tiles.exe: reads the command line and runs what it asks for.
//!
//! Nothing here moves a window yet. The first thing that does comes with the watchdog that can undo it (ROADMAP,
//! phase 0).

#![windows_subsystem = "windows"]

mod args;
mod plan;
mod render;
mod view;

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
        Role::Render(options) => render::run(&options),
        Role::Check { config } => settings(config).map(|_| println!("ok")),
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
