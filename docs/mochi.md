# Mochi Tiles and Mochi Shell

Mochi Tiles is a program of its own: its own repository, releases, settings and process. It works without Mochi Shell and
never needs it. With it, the two behave as one.

## What comes from the shell

| Here | What | Edited here? |
| --- | --- | --- |
| `mochi/` | The shell's shared crates, fonts and brand, compiled as they are | **Never** |
| `look/src/theme.rs` | How `[glaze]` becomes a theme | **Never** |
| `reference/` | The shell's own code, decisions and screenshots, to learn from; not compiled | **Never** |
| `look/src/lib.rs`, `docs/design.md`, `assets/make.py`, `scripts/sync-mochi.ps1` | The same in Mochi Files and Mochi Tiles | Yes, in both |

`mochi/REVISION` says which commit they are from. To take the shell's newer ones:

```powershell
scripts/sync-mochi.ps1 -From D:\DEV\mochi     # a checkout; without -From, the dev branch from GitHub
cargo clippy --workspace --all-targets -- -D warnings
```

`scripts/reference.txt` lists what goes into `reference/`. The shared crates take their dependencies' versions from this
workspace; the script says when the shell's differ.

### Something is missing in the shared crates

1. Is it only for Mochi Tiles? Put it in a crate of this project. A Windows call goes into `tiles-windows` (`windows/`),
   modelled on `mochi-windows`: the only one with `unsafe`, a safe function around each call,
   a `// SAFETY:` note wherever a pointer is followed, `unsafe_op_in_unsafe_fn` denied.
2. Would the shell use it too, or is it a mistake in a shared crate? Change it **in the shell's repository** first, test it
   there, then sync. A change made in `mochi/` is lost at the next sync.

`WindowId::from_raw` and `raw` carry window handles between the two Windows crates.

## Names that must not collide

| | Mochi Shell | Mochi Tiles |
| --- | --- | --- |
| Program | `mochi.exe` | `mochi-tiles.exe` |
| Settings | `%APPDATA%\MochiShell\mochi.toml` | `%APPDATA%\MochiTiles\` |
| State | `%LOCALAPPDATA%\MochiShell` | `%LOCALAPPDATA%\MochiTiles` |
| Pipe | `\\.\pipe\MochiShell-<session>` | `\\.\pipe\MochiTiles-<session>` |
| Program folder | `%LOCALAPPDATA%\Programs\MochiShell` | `%LOCALAPPDATA%\Programs\MochiTiles` |

`%APPDATA%\MochiShell` and `%LOCALAPPDATA%\MochiShell` belong to the shell: read `mochi.toml`, write nothing there. The
shell's uninstaller may delete both folders. `mochi_windows::pipe::name()` is the shell's pipe; for your own, use
`pipe::name().replace("MochiShell", "MochiTiles")` with `PipeServer::start_at` and `pipe::send_to`.

`tasks::is_mochi` means "of this process". The shell's windows are another program's here, and this program's are to the
shell.

## Talking to the shell

One request line and one answer line on its pipe (`reference/docs/decisions/0036-poke.md`):

```rust
let reply = poke::read_reply(&pipe::send("run blob.peek Copied 3 files", Duration::from_millis(300))?);
```

- Always from a thread that may wait, never the interface thread. No answer means the shell is not running: carry on
  without it, and say nothing.
- `mochi_core::command::BUILT_IN` lists every command. A shell older or newer than this program may not know one: it
  answers `error: …`, which is as good as no answer.
- Only offer what has a use without the shell too. Nothing may depend on it.


### What fits together

| With the shell | How | Needs a change in the shell |
| --- | --- | --- |
| **The same look, live** | `look/` | no, done |
| Tiles keep clear of the Bar | the Bar is an app bar, so `Monitor::work` leaves it out already | no |
| Workspaces on the Bar | the custom Bit below | no; a Bit of its own later |
| Changes of layout or mode shown for a moment (pause does it) | `run blob.peek <text>` | no |
| Pop runs this program's commands | `tiles = "mochi-tiles run {args}"` in `[pop.scripts]` of mochi.toml | no; a source of its own later |
| Spread finds a window, `workspace.overview` shows workspaces | two different things (`docs/decisions/0038-overview.md`) | no |
| Flip, Tasks and Spread know windows on hidden workspaces | `mochi_windows::tiles`: mark what is hidden, answer `window.focus`; see below | no, done on both sides |

Workspaces on the Bar, from the status file this program writes (`docs/decisions/0022-bar.md`). The README has the settings.

| Field | What it is |
| --- | --- |
| `text` | all screens' workspaces: `1 [2] 3! · (4)` |
| `tip` | the workspace in use and its layout |
| `shown`, `layout`, `paused` | of the workspace in use |
| `screens.0.text`, `screens.0.shown` | of one screen, the main one first |

### Where the two get in each other's way

These are certain to come up. Solve each in the phase the ROADMAP names, and write down what was chosen.

1. **Snap.** Solved (`docs/decisions/0013-snap.md`): Snap moves floating windows, and a tile goes back to its place, or floats when it is
   snapped again and again. Over the edge of a screen it is tiled on the next one. Windows' own snapping is treated the same. The
   shell's profiles can put saved windows in place too (`snap.open`): tiles go back from that as well.
2. **Hidden workspaces would disappear from Flip and Tasks**, which leave out windows that are cloaked or not visible. The
   shell lists them when this program marks them, and asks this program to show one that is chosen. Done (0014, 0019)
   (`reference/docs/decisions/0042-tiles-workspaces.md`, `mochi_windows::tiles`). This program's part:
   - `tiles::mark(id, workspace)` before hiding a window, `tiles::unmark(id)` after showing it, in that order, or its
     taskbar button goes and comes back.
   - Mark only windows of the virtual desktop shown. Those of others have `MochiTiles.Away` instead, which is not for the shell.
   - Unmark every window on quitting. The watching process and `restore` do it too.
   - Serve `tiles::pipe_name()` and answer `run window.focus <id>` within half a second: show the workspace, unmark the
     window, then `toplevel::force_to_front`. Never `tiles::switch_to` or `tiles::show` here: they ask this program.
   - Without an answer the shell shows the window itself. It cannot do that for a cloaked one, so after a crash only the
     watching process brings those back.
   - `tasks::switch_windows` and `task_windows` list this program's hidden windows too, with their `workspace`.
3. **Two keyboard hooks.** The shell has a low-level hook for Win, Alt+Tab and Win+Tab, and installs it afresh every
   30 seconds, so which of two programs' hooks sees a key first keeps changing. A hook here that swallows a Win key leaves
   the shell believing Win is still held. **So: no hook. Use `RegisterHotKey`** (`mochi_windows::hotkey`), and Alt as the
   default modifier. If Win shortcuts turn out to be a must, the shell's hook should take them for this program (a new
   part of `KeyPolicy`, sent over the pipe), and a hook of its own runs only while the shell does not.
4. **Shortcuts already taken.** The shell has Alt+Space, Alt+Tab, Ctrl+Alt+Tab, Win, Win+Tab, Win+1 to 9, Win+Alt+Z,
   Win+Alt+O and Win+Ctrl+Alt+arrows by default. `RegisterHotKey` fails for one that is taken: name it, and go on. The
   other way round, **Pop uses Alt+1 to Alt+9 for its rows while it is open** and would not get them any more
   (`docs/decisions/0006-shortcuts.md`): solved in 0014: they are let go of while Pop is open.
5. **Virtual desktops.** Spread shows Windows' desktops; workspaces are not those. Only windows of the desktop shown
   are tiled, and each desktop has its own workspaces (`docs/decisions/0019-virtual-desktops.md`).
6. **The shell's own windows.** Its Bar, Blob, Pop and the like are tool windows and are never offered to this program.
   Mochi Tune and Mochi Files are ordinary windows and tile like any other. Tune should float by default.
7. **The Bar comes and goes** (fullscreen programs, `reserve = false`, a restart). The work area changes and
   `WM_SETTINGCHANGE` says so: lay out again, once, after things have settled.

## Licences

Mochi Shell and this project are under the MIT licence, and so is everything in `mochi/` and `reference/`. The fonts are
under the SIL Open Font License, whose texts are beside them. For other projects' code see `docs/inspiration.md`: some of it
must not be copied.
