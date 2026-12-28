# tiles.toml

`%APPDATA%\MochiTiles\tiles.toml`. The first `mochi-tiles start` writes it, with every option at its default and switched off. Without
it, the defaults apply.

**Saved changes apply at once.** A mistake changes nothing: the settings before it stay in use, and the mistake is shown with its line, by
Mochi Shell's Blob if the shell runs, by `mochi-tiles why`, and by `mochi-tiles check` at any time. Only a start needs a file without one.

What a change does to the windows that are open:

- A window is tiled, floats or is let go only if the rules now say something else about it than before. One that you made float stays so
  when you change something else.
- One that is to be ignored goes back to where it was before it was tiled.
- Another `default` layout, `master`, `masters`, `side` or `columns` is for every screen. What you chose with a shortcut stays while the settings say the same.
- A workspace whose `screen` you change goes there, and you go along if it is the one in use.

Colours, corners and motion are not here: they are Mochi Shell's `[glaze]`, in `%APPDATA%\MochiShell\mochi.toml` or Mochi Tune.

## mod and [keys]

`mod` stands before every table: what `Mod` means in the shortcuts, `"Alt"` unless you change it. More than one is written as
`"Win+Alt"`. With Win alone most shortcuts are taken by Windows.

A line in `[keys]` changes the shortcut of one command; the others stay. `""` switches one off. A shortcut that you give to another
command is taken from the default that had it. Several for one command have commas between: `"Mod+H, Mod+Left"`. Keys are letters, digits, F1 to F24, `Left`, `Right`, `Up`, `Down`, `Space`, `Enter`, `Tab`,
`Escape`, `Backspace`, `Delete`, `Insert`, `Home`, `End`, `PageUp`, `PageDown`, `Comma`, `Period`, `Minus`, `Plus` and `Backtick`.

| Command | Default | What it does |
| --- | --- | --- |
| `window.focus left` (`down`, `up`, `right`) | Mod+H (J, K, L) | goes to the window that way, or on to the next screen |
| `window.focus floating` | Mod+Shift+V | goes to the next floating window of the workspace, and after the last one back to the tiles |
| `window.urgent` | Mod+U | goes to the window whose program asked for attention last, on whatever workspace; again, to the one before |
| `window.move left` (`down`, `up`, `right`) | Mod+Shift+H (J, K, L) | changes places with the window that way, or goes to the next screen |
| `window.grow right`, `window.grow left` | Mod+Plus, Mod+Minus | wider, narrower; hold it to go on. A floating window too, around its middle |
| `window.grow down`, `window.grow up` | Mod+Shift+Plus, Mod+Shift+Minus | taller, lower |
| `window.float` | Mod+V | takes the window out of its tile, to the middle of the screen and no larger than 60% of it; or puts it back into one. One that floats only because there was no room gets a tile by itself when another window closes or goes elsewhere, unless you moved it |
| `window.pin` | none | has the window float on every workspace, above others; again, and it is an ordinary one |
| `window.fullscreen` | Mod+F | the whole screen but for the taskbar and Mochi's Bar, or back |
| `window.close` | Mod+Q | closes it, as its own button does |
| `layout.turn` | Mod+T | the window and the one beside it go above each other, or back |
| `layout.open next` | Mod+O | lights up where the next window opens: the right half of the tile in use, and again below, left, above, and off. It is for one window, and forgotten after 30 seconds. For dwindle and scrolling |
| `layout.open left` (`down`, `up`, `right`) | none | that side at once; again, and it is off |
| `layout.next` | Mod+M | the next layout: dwindle, master, monocle, scrolling |
| `layout.use dwindle` (`master`, `monocle`, `scrolling`) | none | that layout |
| `layout.columns more` (`fewer`) | none | one more column of the scrolling layout in view, or one less |
| `layout.masters more` (`fewer`) | none | one more large window in the master layout, or one less |
| `layout.side centre` (`left`, `right`, `top`, `bottom`) | none | where the large windows of the master layout are |
| `workspace.show 1` (or any name) | Mod+1 to 9 | goes to that workspace, on the screen it belongs to; there is one as soon as you go to it, and it is gone once you leave it empty |
| `window.take 1` (or any name) | Mod+Shift+1 to 9 | goes there with the window |
| `window.send 1` (or any name) | none | sends the window there and stays |
| `workspace.toggle scratchpad` (or any name) | Mod+S | that workspace drops in over the one in use, smaller than the screen; again, or when you go to any other window, and it is gone |
| `window.send scratchpad` | Mod+Shift+S | sends the window there |
| `workspace.next`, `workspace.previous` | Mod+Period, Mod+Comma | goes round the workspaces of the screen in use |
| `workspace.last` | Mod+Backtick | the one in use before |
| `workspace.overview` | Mod+W | a picture of every workspace: arrows and Enter, a digit or a click go there, Escape goes back |
| `workspace.move left` (`down`, `up`, `right`) | none | the whole workspace goes to the screen that way |
| `group.toggle` | Mod+G | the window is a group: what opens while it is in use shares its tile, with tabs above. Again, and each window has a tile of its own |
| `group.next`, `group.previous` | Mod+N, Mod+Shift+N | the next tab, or the one before |
| `group.join left` (`down`, `up`, `right`) | none | the window shares the tile that way; `mode.start group` has keys for it |
| `group.leave` | none | the window gets a tile of its own |
| `mode.start group` | Mod+Shift+G | then an arrow or H, J, K, L joins the tile that way, and Space leaves the group |
| `mode.start resize` (or another mode) | Mod+R | its keys count, below; again, and it ends |
| `mode.end` | none | ends the mode, as Escape does |
| `tiles.shortcuts` | Mod+I | shows every shortcut in use, with yours and those of the modes; one that another program has is grey. Again, Escape, a click or any other shortcut, and the list is gone |
| `tiles.update` | none | looks for a new version, and asks whether to install it |
| `tiles.pause` | Mod+Shift+P | moves nothing and frees every other shortcut but the next, for a game or a program that needs them; again, and every window goes to its place |
| `tiles.quit` | Mod+Shift+E | puts every window back and ends, also while paused |

What is done to a window is done to the one in front, and only if Mochi Tiles tiles it or lets it float. From another program's window,
`window.focus` goes back to the tiles.

A program does not get these shortcuts any more while Mochi Tiles runs and is not paused. While Mochi's Pop is open, it keeps
Alt+1 to Alt+9 for its rows. To have the arrows, which take Back and Forward from
browsers:

```toml
[keys]
"window.focus left" = "Mod+Left"
"window.focus right" = "Mod+Right"
```

A shortcut that another program has does nothing here, and the others work. Mochi's Blob says so at the start, and `mochi-tiles why` at any time.

**Do not use Ctrl+Alt with a letter** if your keyboard has AltGr: it is the same to Windows, and letters such as ą or € are lost.

## [mode.<name>]

Keys that count only while the mode lasts, and need no modifier. The other shortcuts go on working. A pill at the bottom of the screen shows that it is on.

`resize` is there already: Mod+R, then the arrows or H, J, K and L. So is `group`: Mod+Shift+G, then the same keys to share the tile that way, or Space to leave it. A line in `keys` changes the keys of that command, as in `[keys]`. For a mode of your own:

```toml
[keys]
"mode.start go" = "Mod+G"

[mode.go]
keys = { "workspace.show mail" = "M", "workspace.show 1" = "1, W", "mode.end" = "Q" }
```

A mode ends with Escape, always, and by itself when none of its keys was pressed for 5 seconds, since programs do not get them meanwhile. It also ends
when Mochi's Pop opens and when Mochi Tiles is paused.

## Commands from scripts, Pop and the Bar

`mochi-tiles run <command>` does what the shortcut of that command does, and `mochi-tiles commands` lists them all. When nothing came of it,
it says why and ends with exit code 1. With `--json` it answers `{"ok":true}` or `{"ok":false,"error":"…"}`.

```powershell
mochi-tiles run workspace.show mail
mochi-tiles run --json window.focus left
```

- It acts on the window in front. From a terminal that is the terminal itself.
- PowerShell only waits for the exit code when the output goes somewhere: `mochi-tiles run layout.next | Out-Host`.
- `window.focus` also takes the id of a window, a number.

In Mochi's Pop, `tiles layout.next` with this in `mochi.toml` (with the full path if `mochi-tiles` is not on your PATH):

```toml
[pop.scripts]
tiles = "mochi-tiles run {args}"
```

### What is there

The README has the settings that show the workspaces on Mochi's Bar.

`mochi-tiles state` says what is on each workspace, and `mochi-tiles state --json` says it for scripts. `mochi-tiles watch` prints the same JSON on one
line, now and after each change, until Mochi Tiles ends.

```powershell
mochi-tiles watch | ForEach-Object {
    $now = $_ | ConvertFrom-Json
    ($now.workspaces | Where-Object in_use).name
}
```

| Field | What it is |
| --- | --- |
| `paused` | whether `tiles.pause` is on |
| `mode` | the name of the mode that is on, else `null` |
| `focused` | the id of the window with the keyboard; `null` when that is none of these |
| `workspaces` | those of the virtual desktop shown: numbers first, then names |

| Of a workspace | |
| --- | --- |
| `name`, `layout` | |
| `screen` | its number, as `screen` in `[workspace.<name>]` |
| `shown`, `in_use` | each screen shows one, and one of those is in use |
| `scratchpad` | it drops in over others |
| `urgent` | one of its windows asks for attention |
| `windows` | the one used last first, minimised ones at the end; each with `id`, `program`, `floating`, `fullscreen`, `minimised`, `scrolled` (in a column out of view, or behind another tab), `group` (the same number for all of one, else `null`), `pinned` and `urgent` |

## [layout]

| Option | Default | Values |
| --- | --- | --- |
| `default` | `"dwindle"` | `dwindle`, `master`, `monocle` or `scrolling` |
| `master` | `55` | 10 to 90: the large windows' share of the width in the master layout, percent; at the top or the bottom, of the height |
| `masters` | `1` | 1 to 9: how many of the first windows are large in the master layout |
| `side` | `"left"` | where they are: `left`, `right`, `top`, `bottom` or `centre`, with the others at both sides |
| `columns` | `2` | 1 to 9: how many columns of the scrolling layout are in view |

In the scrolling layout each window has a column, and those that do not fit are hidden at the left and the right. Go there with `window.focus left` and `right`, or by Alt+Tab. A window opens at the right of the one
used last.

For a very wide screen, with an upright one beside it:

```toml
[layout]
default = "master"
side = "centre"
master = 50

[workspace.2]                 # on the upright one
screen = 2
side = "top"
```

## [gaps]

| Option | Default | Values |
| --- | --- | --- |
| `inner` | `8` | 0 to 64 DIPs between windows |
| `outer` | `8` | 0 to 64 DIPs to the edges of the screen, or to Mochi's Bar |
| `alone` | `true` | `false`: a tiled window that is the only one to be seen has neither gaps nor a border. In the monocle layout that is every one; on a scratchpad none |

## [mouse]

| Option | Default | What it does |
| --- | --- | --- |
| `drag` | `true` | with `Mod` held, anywhere in a window: the left button moves it, the right one resizes it |
| `focus` | `false` | `true`: the window that the pointer comes to gets the keyboard, without a click |
| `follow` | `false` | `true`: the pointer goes along when a shortcut goes to another window, workspace or screen |

Let go of a tile in the middle of another one and they change places; near one of its sides, and it gets that half; on the tabs of a group, and it joins that. On another screen it is
tiled there. The place it would get lights up. Dragging a tile by its title does the same, and dragging an edge between two tiles resizes both, whatever `drag`
is. Resizing moves the edges nearest to the pointer.

A click with `Mod` held still goes to the program, but a drag does not. Set `drag = false` if you need that, for painting for example.

## [motion]

| Option | Default | What it does |
| --- | --- | --- |
| `windows` | `false` | `true`: tiled windows glide to another place. On trial. Without `motion` in Mochi Shell's `[glaze]`, or with animations off in Windows, they do not |

## [games]

| Option | Default | What it does |
| --- | --- | --- |
| `shortcuts` | `false` | `true`: the shortcuts work also while a game has the whole screen. Otherwise the game gets the keys, and only `tiles.pause` and `tiles.quit` stay |

What a game is, Windows says. A video in a browser is none. For a game that Windows does not know, pause with Mod+Shift+P.

## [updates]

| Key | Default | What it does |
| --- | --- | --- |
| `daily` | `false` | looks at github.com once a day for a new version, and says so on Mochi's Blob. It installs nothing: `mochi-tiles update --install` or `tiles.update` does |

## [workspaces]

| Option | Default | What it does |
| --- | --- | --- |
| `separate` | `false` | `true`: every screen has its own workspaces 1 to 9. Mod+2 goes to the second one of the screen in use, and never to another screen |

With separate numbers:

- `2` in a shortcut or in `mochi-tiles run` is that of the screen in use. `2:3` is workspace 3 of screen 2, wherever you are: `"window.take 2:1" = "Mod+Shift+F2"`.
- In a table or a rule there is no screen in use: `[workspace.3]` is of screen 1, and `[workspace."2:3"]` of screen 2. Neither takes `screen`.
- Names such as `mail` are there once, for all screens, as without it.
- A workspace that you move to another screen gets its number there, or the lowest free one. So does each when you turn this on or off while Mochi Tiles runs.
- While a screen is not plugged in, its workspaces are on another one, as `2:1` and so on, and go back with it.
- `mochi-tiles state` and `why` always say `2:1`; Mochi's Bar and the picture of all workspaces say `1` on the screen it belongs to.

## [workspace.<name>]

What is different about one workspace, with a table for each, such as `[workspace.1]` or `[workspace.mail]`. What is not given is as
everywhere.

| Option | Default | What it does |
| --- | --- | --- |
| `screen` | the one in use | the screen it belongs to: 1 is the main one, the others follow from left to right. `mochi-tiles plan` shows the numbers |
| `layout` | `default` of `[layout]` | the layout it begins with: `dwindle`, `master`, `monocle` or `scrolling` |
| `masters`, `side` | those of `[layout]` | the large windows of its master layout |
| `columns` | that of `[layout]` | the columns in view of its scrolling layout |
| `gaps` | `[gaps]` | `{ inner = 0, outer = 0, alone = false }`, or only some of them |
| `keep` | `false` | `true`: it is there from the start and stays without a window, on the main screen if `screen` is not given |

```toml
[workspace.mail]
screen = 2
layout = "master"
keep = true

[keys]
"workspace.show mail" = "Mod+Y"
"window.take mail" = "Mod+Shift+Y"
```

- A screen begins with the first workspace that belongs to it: numbers first, then names. Without any it takes the lowest number that belongs
  to no other screen.
- While its screen is not plugged in, a workspace is on another one, and goes there once it is.
- One that you move to another screen with `workspace.move` stays there, until it is made anew or you change its `screen`.

## [[rule]]

`mochi-tiles why` says for each open window which rule decided, with its line, or what else did.

What to do with certain windows. The first rule that fits decides. Windows no rule fits are tiled, or float when they
stay above others or cannot be resized.

| Option | What it does |
| --- | --- |
| `exe` | the program's file name, without `.exe` |
| `title`, `class` | the window's |
| `do` | `"tile"`, `"float"` (it keeps its own place) or `"ignore"` (left alone altogether). Without it, as if no rule fitted |
| `workspace` | it opens there, and you go along |
| `focus` | `false`: the keyboard stays where it is, and so does the workspace shown |
| `size` | `[900, 600]`, DIPs. It floats, as with the next two |
| `place` | `"centre"`, `"left"`, `"right"`, `"top"`, `"bottom"`, `"top-left"`, `"top-right"`, `"bottom-left"` or `"bottom-right"` of its screen |
| `pinned` | `true`: it is on every workspace, above other windows |

All but `do` count once, when the window opens.

At least one of `exe`, `title` and `class` is needed, and all that are given must fit. `*` stands for any text; case does not
matter.

```toml
[[rule]]
exe = "calculatorapp"
do = "float"

[[rule]]                # starts in the background
exe = "thunderbird"
workspace = "mail"
focus = false

[[rule]]                # a small video in the corner, wherever you go
title = "Picture-in-Picture"
pinned = true
place = "bottom-right"

[[rule]]                # settings windows float, the editor itself tiles
exe = "code"
title = "*settings*"
do = "float"
```
