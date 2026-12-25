# tiles.toml

`%APPDATA%\MochiTiles\tiles.toml`. Without it, the defaults apply. `mochi-tiles check` says what is wrong with it, and in which
line; `tiles_core::config::TEMPLATE` has every option at its default.

Colours, corners and motion are not here: they are Mochi Shell's `[glaze]`, in `%APPDATA%\MochiShell\mochi.toml` or Mochi Tune.

## [layout]

| Option | Default | Values |
| --- | --- | --- |
| `default` | `"dwindle"` | `dwindle`, `master` or `monocle` |
| `master` | `55` | 10 to 90: the first window's share in the master layout, percent |

## [gaps]

| Option | Default | Values |
| --- | --- | --- |
| `inner` | `8` | 0 to 64 DIPs between windows |
| `outer` | `8` | 0 to 64 DIPs to the edges of the screen, or to Mochi's Bar |

## [[rule]]

What to do with certain windows. The first rule that fits decides. Windows no rule fits are tiled, or float when they
stay above others or cannot be resized.

| Option | What it does |
| --- | --- |
| `exe` | the program's file name, without `.exe` |
| `title`, `class` | the window's |
| `do` | `"tile"`, `"float"` (it keeps its own place) or `"ignore"` (left alone altogether) |

At least one of `exe`, `title` and `class` is needed, and all that are given must fit. `*` stands for any text; case does not
matter.

```toml
[[rule]]
exe = "calculatorapp"
do = "float"

[[rule]]                # settings windows float, the editor itself tiles
exe = "code"
title = "*settings*"
do = "float"
```

## Planned

Names to use when their phase comes, so that they fit the rest. None of this is read yet, and using it is an error.

```toml
mod = "Alt"                       # phase 1: what "Mod" stands for in [keys]

[keys]                            # phase 1: command = shortcut, as in mochi.toml; "" switches one off
"window.focus left" = "Mod+H"     # and J down, K up, L right; the arrows would take Back from browsers
"window.move left" = "Mod+Shift+H"
"window.float" = "Mod+V"
"window.fullscreen" = "Mod+F"
"window.close" = "Mod+Q"
"layout.use master" = "Mod+M"
"tiles.pause" = "Mod+Shift+P"
"workspace.show 1" = "Mod+1"
"window.send 1" = "Mod+Shift+1"

[workspace.1]                     # phase 2
screen = 2
layout = "master"

[mode.resize]                     # phase 3
keys = { "window.grow left" = "Left", "window.grow right" = "Right" }
```
