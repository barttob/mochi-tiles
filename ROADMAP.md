# Mochi Tiles roadmap

What to build, in which order, and how to tell that each phase is finished. A box is ticked when it was tried, not when it was
written. What a finished change needs is in [AGENTS.md](AGENTS.md#a-change-is-finished-when).

| Phase | Builds | Release |
| --- | --- | --- |
| 0 | The rules, and proof that windows always come back | none |
| 1 | One workspace on each screen, by keyboard | none |
| 2 | Workspaces | 0.1.0 |
| 3 | Commands, modes, and Mochi's Bar | 0.1.0 |
| 4 | The mouse, the scratchpad, rules | 0.1.0 |
| 5 | More layouts | 0.1.0 |
| 6 | Groups and motion | 0.1.0, first public alpha; what is left of it, a beta |
| 7 | Finish | 1.0 |

## Phase 0: the rules and the way back

**Goal:** find out whether the hard parts work before building on them. Code of the experiments may be thrown away.

- [x] A workspace with Mochi's shared crates, and a script that brings them up to date
- [x] Mochi's look from `mochi.toml`, the flavour and the wallpaper
- [x] Dwindle, master and monocle; gaps; focus by direction and last use; floating windows; tested without Windows
- [x] `tiles.toml` with rules, and mistakes with their line
- [x] `plan`: the open windows on every screen, with rules, scale and Mochi's Bar taken into account; moves nothing
- [x] CI has run on GitHub

### Experiments, in this order
1. [x] `tiles-windows`, the crate for this project's own Windows calls
2. [x] **The way back:** what each window was like, on the disk; `restore`; the watching process. On windows the program opens
   itself (`crash-test`, [0003](docs/decisions/0003-way-back.md))
3. [x] **Hiding:** cloaking, `SW_HIDE`, a corner. Measure how quick each is, what programs notice, what Flip and Tasks show, what is left
   after a crash. Choose, with a decision record: cloaking ([0004](docs/decisions/0004-hiding.md))
4. [x] **Refusals:** a list of 20 common programs, with smallest sizes, steps, and those that move themselves back
   ([0005](docs/decisions/0005-refusals.md))
5. [x] **Shortcuts:** `RegisterHotKey` with Alt beside a running Mochi Shell; which are taken
   ([0006](docs/decisions/0006-shortcuts.md))

### Done when
- [x] 100 ends by force (`Stop-Process -Force`) at random moments leave every window visible and where it was
- [x] The same after Explorer restarts, and with the watching process ended as well (then with `restore`)
- [ ] The same after signing out and in
- [x] Every limit found is in `docs/windows.md` or a decision record

| If this fails | Then |
| --- | --- |
| Windows do not always come back | Do not hide windows: no workspaces, only tiling of what is seen |
| Cloaking cannot be relied on | A corner of the screen, and say so in the README |
| Alt shortcuts clash too much | Ask the shell's hook for Win shortcuts (a change in the shell) |

## Phase 1: one workspace on each screen

**Goal:** useful every day, on one workspace.

- [x] `World` in `tiles-core`: screens, their workspaces, every window once; with tests of random runs
      ([0007](docs/decisions/0007-world.md))
- [x] The resident program: controller, Mover, `TaskWatcher`, one at a time for each session, quitting puts everything back
- [x] `--only <exe>` for trying it out without touching other windows
- [x] New windows get their tile; closed, minimised and restored ones as well ([0008](docs/decisions/0008-resident.md))
- [x] `[keys]` and `mod`: focus, move, float, fullscreen, close, layout, turn, grow ([0009](docs/decisions/0009-commands.md))
- [x] A shortcut that is taken is named, and the others work; none opens a menu or changes the keyboard layout (0006)
- [x] Pause, which lets go of every shortcut but its own and the one that puts every window back
- [x] Focus and moves go on to the next screen at the edge
- [x] Border colours: `accent` for the window in use, `border` for the others, from the theme, live
      ([0010](docs/decisions/0010-borders.md))
- [x] Programs that refuse a size sit in the middle of their tile, and layouts give each the room it needs
      ([0011](docs/decisions/0011-room.md))
- [x] `why`: what decided about each open window, the one in front first
- [x] Snap (the shell's) and Windows' own snapping do not fight with it ([0013](docs/decisions/0013-snap.md))
- [x] `tiles.toml` is followed while running, with a template written on the first start
      ([0012](docs/decisions/0012-settings.md))

### Done when
- [ ] The 20 programs of phase 0 behave, on two screens with different scales
- [ ] Budgets are met with 20 windows
- [ ] You have used it for a week

## Phase 2: workspaces

- [x] Show, send a window to, next, previous, last used; made when gone to and gone when left empty
      ([0014](docs/decisions/0014-workspaces.md))
- [x] Each belongs to a screen; moving one to another screen
- [x] A window that is brought to the front shows its workspace
- [x] A program that asks for attention marks its workspace, and a shortcut goes there ([0018](docs/decisions/0018-attention.md))
- [ ] Unplugging and plugging in screens, docking, sleep: everything is back where it was. Built and tried with a screen that
      was only said to be gone ([0015](docs/decisions/0015-screens.md)); a real cable, dock and sleep are still to be tried
- [x] A set of workspaces for each virtual desktop of Windows ([0019](docs/decisions/0019-virtual-desktops.md))
- [x] `[workspace.<name>]`: screen, layout, gaps, kept when empty ([0016](docs/decisions/0016-workspace-settings.md))
- [x] Numbers of its own for each screen, for who wants them ([0045](docs/decisions/0045-separate-numbers.md))
- [x] Pop keeps Alt+1 to Alt+9 for its rows while it is open (`docs/mochi.md`)
- [x] The shell's Flip and taskbar find windows on hidden workspaces: marks and `window.focus` on the pipe (`docs/mochi.md`; the
      shell's part is done)
- [x] Layouts and workspaces come back after a restart of Mochi Tiles, for the windows that are still open
      ([0017](docs/decisions/0017-arrangement.md))

**Done when** a week with six workspaces on two screens needs neither the taskbar nor `restore`.

## Phase 3: commands, modes, the Bar

- [x] Every action has a name; shortcuts, `mochi-tiles run` and scripts use the same ones, on a pipe of its own (the shell's Poke is the
      model: same answers, `--json`, the signed-in user only) ([0020](docs/decisions/0020-run.md))
- [x] `state --json`, and `watch`, which writes a line for each change ([0021](docs/decisions/0021-state-and-watch.md))
- [x] `status.json` for Mochi's custom Bit, and the settings for it in the README ([0022](docs/decisions/0022-bar.md)); not seen on
      a Bar yet
- [x] Modes, shown while they last ([0023](docs/decisions/0023-modes.md))
- [x] In the shell: a Bit for workspaces, with dots and icons, and `tiles.run` for Pop

## Phase 4: the mouse and the scratchpad

- [x] Dragging a tile shows where it would land, as Snap's zones look; letting go swaps or splits ([0025](docs/decisions/0025-landing.md))
- [x] Dragging an edge between tiles resizes both
- [x] Alt and the left button moves, Alt and the right one resizes, anywhere in a window ([0024](docs/decisions/0024-dragging.md))
- [x] A scratchpad: a workspace that drops in over the one shown and goes again ([0026](docs/decisions/0026-scratchpad.md))
- [x] Rules for the workspace, size and place of a window, without focus, pinned to every workspace ([0027](docs/decisions/0027-rules.md))
- [x] The focus follows the pointer, and the pointer the focus; both off by default ([0028](docs/decisions/0028-pointer.md))
- [ ] A list of rules for known troublemakers, in the program, that the user's rules come before

### Before others get it
- [x] Installer and uninstaller for one user ([0029](docs/decisions/0029-install.md)); CI tries it in the real places
- [ ] Start at sign-in: written, to be tried
- [x] Local crash reports ([0030](docs/decisions/0030-crash-reports.md))
- [x] Signed updates after a click ([0042](docs/decisions/0042-updates.md)) (from `reference/tools/fresh/`, with this program's own names and **its own signing key**)
- [ ] Releases from `main` (to be tried) and previews from `dev`, each with its symbol file ([0043](docs/decisions/0043-branches.md))
- [x] Uninstalling and updating put every window back first
- [x] README with pictures of the layouts, drawn by `render`, and what to do when something goes wrong, `restore` first
- [ ] A real picture of a desktop in the README, taken by whoever's desktop it is

## Phase 5: layouts

- [x] Scrolling: columns on a strip wider than the screen, whole ones only ([0033](docs/decisions/0033-scrolling.md))
- [x] Master with several masters, on any side, and centred for very wide screens ([0032](docs/decisions/0032-master.md))
- [x] `layout.open`: where the next window goes, shown before it opens ([0034](docs/decisions/0034-next-window.md))
- [x] A layout for each workspace, changed while running ([0016](docs/decisions/0016-workspace-settings.md))
- [x] No gaps or borders around a window that is alone, if wanted ([0031](docs/decisions/0031-alone.md))

## Phase 6: groups and motion

- [x] Groups: several windows in one tile, with tabs in Mochi's look ([0035](docs/decisions/0035-groups.md))
- [x] The tabs cost less than the budget for memory ([0036](docs/decisions/0036-tabs-in-software.md))
- [x] Measured whether windows can be moved for each frame (`docs/windows.md`)
- [ ] Windows glide to another place: built and off by default; to be judged, then kept or taken out ([0037](docs/decisions/0037-gliding.md))
- [ ] Workspaces move with Mochi's springs, if the experiments in `docs/windows.md` are good enough
- [x] `tiles.shortcuts`: a list of the shortcuts in use ([0041](docs/decisions/0041-shortcut-list.md))
- [x] A picture of all workspaces, here and not in the shell's Spread ([0038](docs/decisions/0038-overview.md))

## Phase 7: 1.0

- [ ] A section in Mochi Tune, or a window of its own: decide with a record
- [ ] Ten people use it for two weeks, and nobody has to look for a window
- [ ] Tried on Windows Insider builds before each release, cloaking above all
- [ ] Every budget is met on an old laptop
