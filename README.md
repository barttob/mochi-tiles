<div align="center">
<img src="assets/icon.svg" alt="" width="112">

# Mochi Tiles

A calm tiling window manager for Windows 11, lit by your wallpaper.<br>
A companion to [Mochi Shell](https://github.com/barttob/mochi). It works without it too.<br>
**[Website](https://barttob.github.io/mochi-suite/#tiles)**
</div>

> [!NOTE]
> This is an alpha: expect rough edges. `mochi-tiles restore` brings every window back, whatever happens.
> [ROADMAP.md](ROADMAP.md) says what comes next.

## Install

You need Windows 11. Download `MochiTilesSetup.exe` from the [latest release](https://github.com/barttob/mochi-tiles/releases/latest) and run it. The program is not
signed, so Windows may warn: choose *More info*, then *Run anyway*.

It goes into your account only, without administrator rights: the Start menu has it then, and terminals and Mochi's Pop find `mochi-tiles`. Do the same again for a newer version.
`mochi-tiles install --sign-in off`, or `on`, changes whether it starts when you sign in.

`mochi-tiles uninstall`, or Windows' list of apps, puts every window back and removes it. Your settings stay, unless you say `--everything`.

Want Mochi Shell and Mochi Files too? The [Mochi Suite installer](https://github.com/barttob/mochi-suite#install) installs whichever of the three you choose, all at once:
[`MochiSuiteSetup.exe`](https://github.com/barttob/mochi-suite/releases/latest/download/MochiSuiteSetup.exe).

### Build it yourself

You need [Rust](https://rustup.rs) 1.88 or newer and the MSVC build tools.

```powershell
cargo run --release -- plan                                   # where your open windows would go
cargo run --release -- plan --layout master --picture plan.png   # and as a picture
cargo run --release -- start --only notepad                   # tile the windows of one program
cargo run --release -- why                                    # why each window is tiled, floats or is left alone
cargo run --release -- quit                                   # put every window back
```

Without `--only`, `start` tiles the windows of every program.

`target\release\mochi-tiles.exe install` installs what you built.

### Shortcuts

| Shortcut | What it does |
| --- | --- |
| Alt+H, J, K, L | go to the window at the left, below, above, at the right, or on to the next screen |
| Alt+Shift+H, J, K, L | move the window that way |
| Alt+Plus, Alt+Minus | wider, narrower; with Shift taller, lower |
| Alt and the left button | move the window under the pointer: onto another one to change places, onto its side to share its tile |
| Alt and the right button | resize it |
| Alt+R | resize with the arrows or H, J, K, L, until Escape |
| Alt+V, Alt+F, Alt+Q | let it float, give it the whole screen, close it |
| Alt+Shift+V | go to the next floating window, and after the last one back to the tiles |
| Alt+T, Alt+M | turn the split, next layout |
| Alt+G | make the window a group: what opens next shares its tile, with tabs; again, and each has its own |
| Alt+N, Alt+Shift+N | the next tab, the one before |
| Alt+Shift+G | then an arrow: share the tile that way; Space: leave the group |
| Alt+O | choose where the next window opens: the place lights up; again, the next side |
| Alt+1 to 9 | go to that workspace; with Shift, take the window along |
| Alt+Period, Alt+Comma, Alt+Backtick | next workspace, the one before it, the one used last |
| Alt+W | a picture of every workspace, to choose one: arrows and Enter, a digit, or a click |
| Alt+S | the scratchpad: windows that drop in over the others, and go again; with Shift, send the window there |
| Alt+U | the window whose program asked for attention last |
| **Alt+I** | **show every shortcut**, as your settings have them; again, Escape or a click, and the list is gone |
| Alt+Shift+P | pause, for a program that needs these keys; again to go on. A game with the whole screen gets them by itself |
| Alt+Shift+E | put every window back and quit |

[docs/config.md](docs/config.md#mod-and-keys) says how to change them. Scripts and Mochi's Pop can do the same with `mochi-tiles run workspace.show 2`;
`mochi-tiles commands` lists what there is, and `mochi-tiles state` says what is on each workspace.

### Layouts

| `dwindle` | `master` | `monocle` |
| --- | --- | --- |
| <picture><source media="(prefers-color-scheme: dark)" srcset="assets/pictures/dwindle-dark.png"><img src="assets/pictures/dwindle-light.png" alt="Six windows, each half as large as the one before it" width="270"></picture> | <picture><source media="(prefers-color-scheme: dark)" srcset="assets/pictures/master-dark.png"><img src="assets/pictures/master-light.png" alt="One large window at the left, five in a column at the right" width="270"></picture> | <picture><source media="(prefers-color-scheme: dark)" srcset="assets/pictures/monocle-dark.png"><img src="assets/pictures/monocle-light.png" alt="One window over the whole screen" width="270"></picture> |
| each window halves the one it opens beside | the first window large, the others stacked. [Settings](docs/config.md#layout) put it on another side or in the middle, or have several | every window as large as the screen |

A fourth one, `scrolling`, has a column for each window and shows two of them, or as many as you like. Alt+H and Alt+L go through the others.

Mochi Tiles drew these itself, with `mochi-tiles render`. The window in use has the accent of your wallpaper.

### Workspaces

A workspace belongs to a screen. There is one as soon as you go to it, and it is gone once you leave it empty. Alt+Tab and Mochi's taskbar find
the windows of all of them, and go there. With Mochi Shell that takes a build from after 25 December 2026; an older one leaves them out, and
Alt+W and the shortcuts still find them. When a screen is unplugged its workspaces wait on the main one, and they go back with it. Quit and start again, and every window that is still open is in its place.

Each virtual desktop of Windows has its own workspaces. A window that you show on all desktops is left alone.

### Dragging

Drag a tile by its title and the place it would get lights up. Drag the edge between two tiles and both change.

Snapping, by Windows or by Mochi's Snap, is for floating windows: a tile goes back to its place. Taken to another screen, it stays there.

### On Mochi's Bar

Put this into Mochi Shell's `mochi.toml`, with your own two paths, and add `"workspaces"` to `left` of your Bar:

```toml
[bit.workspaces]                  # the name has to be this one
type = "custom"
file = 'C:\Users\me\AppData\Local\MochiTiles\status.json'
text = "{text}"
tooltip = "{tip}"
on_wheel_up = 'C:\path\to\mochi-tiles.exe run workspace.previous'
on_wheel_down = 'C:\path\to\mochi-tiles.exe run workspace.next'
```

It shows `1 [2] 3! · (4)`: you are on 2, a window on 3 asks for attention, and the other screen shows 4. The wheel goes through the workspaces of the screen in use.

### Settings

They are in `%APPDATA%\MochiTiles\tiles.toml` ([docs/config.md](docs/config.md)), and what you save there applies at once. Rules there say which windows float, are left
alone, open on a workspace of their own or stay in sight on all of them. Colours, corners and motion are Mochi Shell's: change them there.

### Updates

`mochi-tiles update` looks for a new version and `mochi-tiles update --install` installs it: your windows go back, and are tiled again a moment later. The command `tiles.update` asks in a box,
for a [shortcut](docs/config.md#mod-and-keys) or Mochi's Pop. To be told of new versions, put `daily = true` under `[updates]` in `tiles.toml`.

## When something goes wrong

**A window is gone, or everything is in the wrong place:**

```powershell
mochi-tiles restore
```

It puts back every window that Mochi Tiles has changed and ends it, also after a crash. One that hangs cannot be asked to end: the windows come back, and you
end it in Task Manager. Alt+Shift+E does the same as long as it works. Without installing it, write
`cargo run --release -- restore` in this folder.

| What you see | What to do |
| --- | --- |
| `restore` says that some did not come back | their program hangs or runs as administrator. Wait for it or end it, then try again |
| Mochi Tiles hangs, and you have no terminal | end `mochi-tiles.exe` in Task Manager, the one with the most memory if there are two: the other one puts the windows back |
| A program does not get along with being tiled | `mochi-tiles why <program>` says what decided about it. Alt+V lets the window float; a [rule](docs/config.md#rule) with `do = "float"` or `"ignore"` does so for good |
| A window is not tiled | `mochi-tiles why` says why. Windows of programs that run as administrator are always left alone |
| A shortcut does nothing | another program may have it. The first line of `mochi-tiles why` names each one that is taken. [Give the command another one](docs/config.md#mod-and-keys) |
| A game or a program needs these keys | Alt+Shift+P pauses, and again goes on |
| It does not start, or a change does nothing | `mochi-tiles check` names the mistake in `tiles.toml` and its line |
| It should not start at sign-in any more | `mochi-tiles install --sign-in off` |
| It crashed | the windows come back by themselves. `mochi-tiles crashes` lists the reports, which stay on your PC |

[docs/privacy.md](docs/privacy.md) lists everything it reads and keeps. It goes online only to look for a new version, and only if you ask for that.

## For developers

Start with [AGENTS.md](AGENTS.md). It is written for people and coding agents alike.

MIT licence; the fonts in the program are under the [SIL Open Font License](mochi/assets/fonts). Thanks to [Hyprland](https://hypr.land) for how tiling should feel and to
[GlazeWM](https://github.com/glzr-io/glazewm) for showing that Windows can do it.
