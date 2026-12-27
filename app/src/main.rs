//! mochi-tiles.exe: reads the command line and runs what it asks for.
//!
//! Only `start` moves the user's windows, and only `restore` and quitting put them back.

#![windows_subsystem = "windows"]

mod args;
mod ask;
mod bar;
mod crash;
mod crash_test;
mod drag;
mod found;
mod games;
mod hex;
mod install;
mod memory;
mod mover;
mod overlay;
mod overview;
mod plan;
mod release;
mod render;
mod resident;
mod settings;
mod sheet;
mod shortcuts;
mod tabs;
mod update;
mod view;
mod watch;
mod way_back;
mod why;

use std::path::PathBuf;
use std::process::ExitCode;

use args::Role;
use install::Places;
use tiles_windows::dialog;
use update::Way;

fn main() -> ExitCode {
    mochi_windows::system::attach_parent_console();
    if is_setup() {
        crash::install("setup");
        return match install::set_up() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                dialog::complain(&error);
                ExitCode::FAILURE
            }
        };
    }
    crash::install(&std::env::args().nth(1).unwrap_or_default());
    let role = match args::parse(std::env::args().skip(1)) {
        Ok(role) => role,
        Err(error) => {
            eprintln!("mochi-tiles: {error}\n\n{}", args::USAGE);
            return ExitCode::from(2);
        }
    };
    // From the Start menu, at sign-in and from Windows' list of apps there is nobody to read what is written.
    let in_a_box = match role {
        Role::Start { .. } => !dialog::has_output(),
        Role::Uninstall { ask, .. } => ask,
        Role::Install { tell, .. } => tell,
        Role::Update { way, .. } => way == Way::Ask,
        _ => false,
    };
    let done = match role {
        Role::Plan(options) => settings::read(options.config.clone()).and_then(|config| plan::run(&options, &config)),
        Role::Why { program, config } => why::run(program.as_deref(), || settings::read(config)),
        // Its failures may have to be JSON too.
        Role::Run { command, json } => return ask::run(&command, json),
        Role::State { json } => return ask::state(json),
        Role::Watch => watch::run(),
        Role::Commands { json } => {
            ask::list(json);
            Ok(())
        }
        Role::Render(options) => render::run(&options),
        Role::Check { config } => settings::read(config).map(|_| println!("ok")),
        Role::Start { config, only } => resident::start(config, only),
        Role::Crashes => crash::list(),
        Role::Quit => {
            resident::quit().map(|ran| println!("{}", if ran { "every window is back" } else { "it does not run" }))
        }
        Role::Restore { state } => restore(state),
        Role::Install { sign_in, tell, place } => Places::new(place).and_then(|places| {
            let ran = install::install(&places, sign_in)?;
            if tell {
                update::tell(concat!("Mochi Tiles ", env!("CARGO_PKG_VERSION"), " is installed"));
            }
            println!(
                "Mochi Tiles is installed{}",
                if ran { ", and runs again" } else { "; `mochi-tiles start` starts it" }
            );
            Ok(())
        }),
        Role::Uninstall { ask: true, place, .. } => {
            Places::new(place).and_then(|places| install::uninstall_asking(&places))
        }
        Role::Uninstall { everything, place, .. } => Places::new(place).and_then(|places| {
            install::uninstall(&places, everything)?;
            println!("Mochi Tiles is removed");
            Ok(())
        }),
        Role::Update { way, place } => update::run(way, place),
        Role::Release(task) => release::run(&task),
        Role::CrashTest { runs } => crash_test::run(runs),
        Role::Keeper { watch, state } => way_back::keep(watch, &state),
        Role::Overlay => overlay::role(),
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
            if in_a_box {
                dialog::complain(&error);
            }
            ExitCode::FAILURE
        }
    }
}

/// Whether this is the setup program, started with a double click. Browsers add a number to the name of a second one.
fn is_setup() -> bool {
    let name = std::env::current_exe().ok().and_then(|exe| Some(exe.file_stem()?.to_string_lossy().to_lowercase()));
    std::env::args_os().len() == 1 && name.is_some_and(|name| name.starts_with("mochitilessetup"))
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
