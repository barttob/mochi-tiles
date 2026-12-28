# Decisions

One file for each choice, numbered in the order made. Each says what was chosen, what was found or measured, its limits, and what
was turned down and why. Superseded ones stay; the newer one links back. Mochi Shell's own are in `reference/docs/decisions/`
and hold here too unless one here says otherwise.

| # | Decision | Status |
| --- | --- | --- |
| [0001](0001-foundation.md) | A program of its own on a copy of Mochi's shared crates, looking like the shell's settings say | Accepted |
| [0002](0002-layouts.md) | Layouts are pure; dwindle by default, whose splits keep their way once resized by hand; nothing moves before it can be undone | Accepted |
| [0003](0003-way-back.md) | What a window was like is on the disk before it is changed; a second process, the keeper, puts all back when the first dies | Accepted |
| [0004](0004-hiding.md) | Windows of hidden workspaces are cloaked by Explorer, or hidden with `SW_HIDE` where it refuses | Accepted |
| [0005](0005-refusals.md) | What 22 programs do with the size they are given; windows that cannot be resized float, and programs are asked for their smallest size | Accepted |
| [0006](0006-shortcuts.md) | Shortcuts with Alt by `RegisterHotKey`, directions on H, J, K and L, and a key that keeps menus shut and the layout as it is | Accepted |
| [0007](0007-world.md) | One world holds every screen and every window once, with the places of floating ones too | Accepted |
| [0008](0008-resident.md) | One thread decides, another moves; what the user does to a window counts, and a program that insists on its place gets to float | Accepted |
| [0009](0009-commands.md) | Commands with names and default shortcuts, which `[keys]` changes one by one; they act on the window in front, if it is ours | Accepted |
| [0010](0010-borders.md) | The window in use has the theme's accent as its border; what is only coloured is only uncoloured | Accepted |
| [0011](0011-room.md) | Layouts give each window the smallest size it takes; one without room floats, and what still does not fit is in the middle of its tile | Accepted |
| [0012](0012-settings.md) | tiles.toml is followed while running; only what changed for a window is done to it, and a mistake changes nothing | Accepted |
| [0013](0013-snap.md) | A tile that is snapped goes back, a floating window may be; one that comes to another screen stays there | Accepted |
| [0014](0014-workspaces.md) | Workspaces as in Hyprland; the Mover hides them, then brings the window in use to the front | Accepted |
| [0015](0015-screens.md) | Workspaces go to the main screen when theirs is gone and come back with it; what Windows does meanwhile does not count | Accepted |
| [0016](0016-workspace-settings.md) | A workspace can have a screen by number, a layout, gaps, and be kept; what is done by hand comes first | Accepted |
| [0017](0017-arrangement.md) | The arrangement is kept on the disk and is there again at the next start, for windows that are still open | Accepted |
| [0018](0018-attention.md) | A window that flashes is marked, and its workspace by that, until it has the keyboard; a shortcut goes there | Accepted |
| [0019](0019-virtual-desktops.md) | Each virtual desktop has its own workspaces, found as they were left; hidden windows stay hidden with a mark of their own | Accepted |
| [0020](0020-run.md) | `mochi-tiles run` does what a shortcut does and says whether anything came of it | Accepted |
| [0021](0021-state-and-watch.md) | `state` gives the whole picture of the workspaces, and `watch` gives it again after each change | Accepted |
| [0022](0022-bar.md) | `status.json` has the workspaces in few words for the shell's custom Bit, which is told when they change | Accepted |
| [0023](0023-modes.md) | A mode adds plain keys until Escape or 5 seconds without one; a pill drawn by another process shows it | Accepted |
| [0024](0024-dragging.md) | Mod and the mouse move and resize windows by any part of them, with a mouse hook that sends clicks on | Accepted |
| [0025](0025-landing.md) | The place a dragged tile would get lights up; an edge dragged by hand resizes the tiles on both sides | Accepted |
| [0026](0026-scratchpad.md) | A scratchpad is a workspace that drops in over another one, and goes when any other window is used | Accepted |
| [0027](0027-rules.md) | Rules also say on which workspace a window opens, how large, where, without the keyboard, or pinned; only as it opens | Accepted |
| [0028](0028-pointer.md) | The keyboard may follow the pointer, and the pointer the keyboard; both off by default | Accepted |
| [0029](0029-install.md) | The program installs itself for one user, and changes nothing before every window is back | Accepted |
| [0030](0030-crash-reports.md) | A process that fails leaves a report on this PC; nothing sends it | Accepted |
| [0031](0031-alone.md) | A window that is the only one to be seen can do without gaps and border, if wanted | Accepted |
| [0032](0032-master.md) | The master layout has one or more large windows, on any side or in the middle | Accepted |
| [0033](0033-scrolling.md) | The scrolling layout shows whole columns and hides the others | Accepted |
| [0034](0034-next-window.md) | A key lights up where the next window opens, side by side | Accepted |
| [0035](0035-groups.md) | A group is one tile: its other windows are hidden, and another process draws its tabs | Accepted; the drawing replaced by 0036 |
| [0036](0036-tabs-in-software.md) | The tabs are drawn in software in the program itself, which takes 8 MB and not 57 | Accepted |
| [0037](0037-gliding.md) | Windows may glide to another place, with their new size at once; off, until somebody likes it | On trial |
| [0038](0038-overview.md) | A picture of all workspaces is part of this program; finding a window stays with the shell's Spread | Accepted |
| [0039](0039-review.md) | What a review of the code that touches windows found, and what changed | Accepted |
| [0040](0040-releases.md) | A tag publishes a version; the C runtime is in the program | Accepted; the tag replaced by 0043 |
| [0041](0041-shortcut-list.md) | A shortcut shows the list of shortcuts, over the screen and without taking the keyboard | Accepted |
| [0042](0042-updates.md) | Updates are signed, looked for when asked, and installed after a click | Accepted |
| [0043](0043-branches.md) | Work is on `dev`; a push to `main` publishes the next version, one to `dev` a preview | Accepted |
| [0044](0044-games.md) | While a game has a whole screen it gets the keys; Windows' own list says what a game is | Accepted |
| [0045](0045-separate-numbers.md) | Every screen can have its own workspaces 1 to 9; off unless wanted | Accepted |
