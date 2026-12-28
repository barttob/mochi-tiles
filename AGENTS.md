# Mochi Tiles: guidelines

## What this is

A tiling window manager for Windows 11, native Rust, one small program. It gives every window its place, so nobody has to drag
one again. It behaves as Hyprland does as far as Windows allows, learns from GlazeWM how Windows has to be handled, and
looks as if it were a part of Mochi Shell, while being a program of its own. **GlazeWM's code must not be copied** (GPL;
`docs/inspiration.md`).

Read before working: this file, then `docs/windows.md` before touching anyone's window, `docs/design.md` for anything seen,
`docs/mochi.md` for the shared code and for where this program and the shell get in each other's way. `ROADMAP.md` says what comes
next and `docs/decisions/` why things are as they are.

**What works now:** the rules (dwindle, master, monocle and scrolling layouts, workspaces, floating windows, focus by direction, gaps, window
rules, `tiles.toml`), tested; `plan`, which shows what would happen to the windows that are open; `render`, which draws the
layouts; the way back (`WayBack`, the keeper, `restore`), proven by `crash-test`; `start` and
`quit`, the program that stays and tiles what opens. Its shortcuts are in `[keys]`,
and it follows `tiles.toml` while it runs;
`why`, which says what decided about each window; workspaces, whose windows `mover.rs` hides; `run`, which has it do any command; `state` and `watch`; modes; dragging with Alt held; a scratchpad; groups with tabs; a picture of all workspaces; a list of the shortcuts; `install` and `uninstall`; `update`, for versions signed with a key; crash reports, which `crashes` lists.
Everything else is in the ROADMAP.

## Always give the windows back

This rule goes before every other one. A window manager that dies badly leaves people with windows they cannot find.

- **Before a window is hidden, moved or changed for the first time, what it was like is on the disk**: place, maximised or not, visible or
  not, top-most or not. Its border's colour cannot be read; it gets Windows' own back.
- **A second process, the keeper, watches the first** and puts everything back when it dies, however it dies.
- Both are `app/src/way_back.rs` (`docs/decisions/0003-way-back.md`). **Change only windows that `WayBack::take` returned**, and only what it was told, hide them
  only with `tiles_windows::hiding::Hiding`, and run `crash-test` after changing anything about it. A new kind of change to a window
  needs its undoing in `tiles_windows::state` and its place in the test.
- **`mochi-tiles restore` does it by hand**, from any terminal, without the program running. So does a shortcut that works while everything is
  paused, `tiles.quit`.
- Quitting puts everything back too.
- **Never close, end or activate a window the user did not ask for.** Never touch windows of programs that run as administrator, nor
  those a rule says to leave alone.
- **Trying it out moves the real windows of whoever is at the PC.** Use `plan` first. While developing, run it with
  `--only <exe>` (phase 0) on windows opened for the purpose, and never leave it running after a test.

## How it is built

What is there:

```
window events, `quit`, `why`, `run window.focus` on the pipe ──▶ resident.rs (Controller) ──▶ World ──▶ places ──▶ mover.rs (thread) ──▶ WayBack ──▶ windows
monitors, tasks ────────────────────▶ plan.rs ───────────────────▶ World ──▶ places ──▶ words or a picture
```

`found.rs` says for both what a window is. What it is to become (ROADMAP, phase 1):

```
window events, hotkeys, pipe ──News──▶ Controller ──▶ World (pure: screens ▸ workspaces ▸ windows)
                                            ▲                      │ the places wanted
        what Windows did instead ───────────┤                      ▼
                                            └───── Mover (thread): compares with what is, moves only what differs
        Keeper (second process) ◀── what to put back, on the disk ──┘
```

- **The world is pure.** `tiles-core` knows no Windows. A command changes the world; the world gives places; nothing else decides where a
  window goes. So every strange case can become a test.
- **Wanted against actual.** The Mover compares and moves only what differs. It never moves in answer to its own moves: each event is
  compared with what was asked for before it counts as the user's.
- **One pass for each change.** Events that arrive together (a program opening five windows, a screen going away) give one layout.
- **Windows is asked, not trusted.** Programs refuse sizes, move themselves back, hang and vanish between two lines. Every call on another
  program's window may fail, and that is ordinary.

| Path | What |
| --- | --- |
|`app/`|`mochi-tiles.exe`: arguments, `resident.rs` (`start`, `quit`), `shortcuts.rs`, `mover.rs`, `found.rs`, `plan`, `why`, `settings.rs`, `render`, `check`, `restore`, the keeper, `crash.rs` (reports), `update.rs` (new versions, in a process of its own), `release.rs` (signing them), `crash-test`, icon and manifest|
|`core/`|`tiles-core`: `tree.rs` (dwindle), `motion.rs` (gliding), `layout.rs` (layouts, the room there is, neighbours), `why.rs` (reasons in words), `workspace.rs`, `world.rs` (every screen and window), `command.rs` (names and default shortcuts), `sheet.rs` (the shortcuts in words), `config.rs`, `way_back.rs` (what is written down)|
|`windows/`|`tiles-windows`: this project's own Windows calls: `state.rs` (what a window is like, making it so again), `hiding.rs`, `cloak.rs`, `limits.rs` (the sizes a window takes), `moves.rs`, `paint.rs` (small windows in software)|
| `look/` | `mochi-look`: Mochi's theme, live |
| `mochi/`, `reference/` | From Mochi Shell. **Never edit**; see `docs/mochi.md` |
| `assets/` | `make.py` makes the icon. Never edit its output |

What the shell's crates and code have already:

| For | See |
| --- | --- |
| Moving a window by its seen edges, without waiting for its program | `mochi_windows::placement::place`, `frame` |
| Hearing that the user drags a window, and whether by an edge | `placement::MoveWatch`, `resizing` |
| Windows opening, closing, hiding, coming to the front | `mochi_windows::tasks::TaskWatcher`, `toplevel::ForegroundTracker` |
| Which windows count, whose they are | `tasks::switch_windows`, `tasks::identity` |
| Bringing a window to the front although Windows objects | `toplevel::force_to_front` |
| Shortcuts | `mochi_windows::hotkey`, `mochi_core::hotkey::Hotkey` |
| A click-through overlay with zones | `reference/surfaces/snap/` |
| A service that moves windows, with its second try after 120 ms | `reference/services/snap/mod.rs` |
| Commands with names, over a pipe | `reference/services/commands/`, `reference/app/src/roles/run.rs`, `mochi_core::command` |
| Putting things back when the program dies | `reference/app/src/roles/bounce.rs`, `reference/app/src/taskbar_guard.rs` |
| Virtual desktops | `mochi_windows::desktops`, `tasks::VirtualDesktops` |
| Fullscreen programs | `mochi_windows::appbar::fullscreen_on` |

## Commands

```powershell
cargo run -- plan [--layout master] [--picture plan.png]   # where the open windows would go; moves nothing
cargo run -- start --only mochi-tiles                      # tiles only the windows of that program; `dummies` opens six
cargo run -- quit                                          # puts every window back
cargo run -- why [program]                                 # what decided about each open window; asks the one that runs
cargo run -- check my.toml                                 # what is wrong with the settings
cargo run -- render --scale 150 [--light]                  # the layouts as PNGs in target\render
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p tiles-core -p tiles-windows -p mochi-tiles -p mochi-look
cargo run --release -- crash-test                          # 100 ends by force, on windows it opens itself; one minute
cargo run -- install --in <folder>                         # tries installing out, away from the real places; `uninstall` too
scripts/sync-mochi.ps1 -From <checkout of Mochi>           # the shared code
```

**Branches and releases** (`docs/decisions/0043-branches.md`). Work on `dev`, never on `main`. Every push to `main` that passes CI is published as the next
version, so merge `dev` into `main` only when the user asks for a release. A push to `dev` publishes a preview.

## Budgets

| What | Limit |
| --- | --- |
| From a shortcut to the last window being asked to move, 20 windows | 10 ms |
| From a shortcut to another workspace being seen | 50 ms |
| From a new window being seen to it being in its place | 100 ms |
| Memory, idle | 15 MB, with the watching process 20 MB |
| Processor, idle | 0.0% to one decimal: nothing polls |
| Program | 5 MB |

## Code conventions

The shell's, unchanged (`reference/mochi-guidelines.md` has them at length):

- Every file opens with a one-sentence `//!` doc that says what it is for. rustfmt with `rustfmt.toml`; clippy without a
  warning. Rust 1.88 or newer, edition 2024, MSVC, Cargo only.
- `unsafe` is forbidden in every crate but the Windows one, and WinRT calls count as Windows calls. See
  `docs/mochi.md` for where a new Windows call goes.
- **Pure where it decides, thin where it acts.** What to show and what a key means are plain functions and structs with
  tests. Windows, threads and files are at the edge.
- **The interface thread never waits**: no file, network, registry, process or COM call that can block. Work runs on a
  named thread, sends its news through a channel and wakes the window (`Waker`).
- A window handler that is busy gets no nested events. After `destroy()` call `window::quit()` yourself
  (`mochi/core/mochi-windows/src/window.rs`, `dispatch`).
- Dependencies: `windows`, `windows-core`, `windows-numerics`, `serde`, `toml`. Anything else needs a decision record that
  says what it costs in size, time to build and trust. No web view, no async runtime, no GPUI or other UI framework.
- Sizes are DIPs until they are drawn. Off means off.
- Comments say why, not what, in plain English. British spelling, in the code too (`colour`, `centre`, `minimise`).
- Tests guard behaviour someone would miss, with real cases and edges. None for wiring or for what a type already says.
- Commit subjects are written for users, since they become the release notes: "Folders open in the background with a
  middle click". Start one with `Internal: ` when users would not notice.

## A change is finished when

- it does one thing, and what it decides has tests;
- switched off, it creates no window, thread, timer or hook;
- it works at 100, 150 and 200% and on two screens with different scales;
- it works with the keyboard alone and with animations off;
- a new setting has a default, a check that names its line, a test, and its place with a description in `core/src/tiles.toml` (`TEMPLATE`) and in `docs/config.md`;
- whatever goes online or is stored is in `docs/privacy.md`, in the same change;
- no budget is broken, and the ROADMAP's box is ticked only for what was tried.
