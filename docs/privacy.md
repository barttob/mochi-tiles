# Privacy

Mochi Tiles has no account, no telemetry and no ads. **It goes online only to look for a new version, and only if you ask for that.** This page lists everything that could change that; if
something is not listed here, Mochi Tiles does not do it.

## What it reads

| What | Why |
| --- | --- |
| The titles, programs and places of open windows, when you run `plan`, `why` or `start` | to say or decide where they go. `plan` and `why` print them; those of `plan` are drawn into the picture if you ask for one (program names only), and kept nowhere |
| The titles of windows in a group, while its tabs can be seen | to write them on the tabs. Kept nowhere |
| `%APPDATA%\MochiTiles\tiles.toml` | your settings; read again whenever it changes while `start` runs |
| The movements and buttons of the mouse, while `start` runs and `[mouse] drag` or `focus` is on | to move and resize windows with Alt held, and to know which one the pointer comes to. Kept nowhere; the keyboard is not listened to |
| Mochi Shell's `mochi.toml`, your wallpaper, Windows' dark mode and accent colour | to look the same |

## When it goes online

| When | What for |
| --- | --- |
| You run `mochi-tiles update` or the command `tiles.update`, or once a day if you set `daily = true` under `[updates]`, which is off by default | to read from github.com which version is the latest. GitHub sees your internet address, as with any page you open; nothing about you or your PC is added |
| You say yes to a new version, or run `mochi-tiles update --install` | to download its setup program from there |

## What it keeps

| What | Why |
| --- | --- |
| `%LOCALAPPDATA%\MochiTiles\windows.state`: for each window it has changed, a number, its process and when that started, its place, whether it was visible, maximised or on top, and whether only its border was changed. No titles, no program names | to put the windows back if it crashes. Deleted when they are back |
| `arrangement.state` beside it: for each window it tiles or lets float, a number, its process and when that started, its tile or place, and what decided that; the names of your workspaces, the numbers Windows gives your virtual desktops, and the names of your monitors as Windows has them (model and socket). No window titles, no program names | to have every window in its place again at the next start. It stays after quitting; deleting it does no harm |
| `arrangement-<program>.state`, after `start --only <program>` | the same for that program |
| `status.json` beside it: the names of your workspaces, which are shown and which ask for attention | for Mochi's Bar. It stays after quitting, without them |
| `keeper.log` beside it: a line for each crash, with how many windows came back | to find out what went wrong |
| `crashes\` beside it: a report for each time Mochi Tiles itself fails, with its version, which part it was, Windows' build, the time, the error and where in the code it happened. An error may quote what was being worked on, such as a window's title, so read one before you pass it on. The 20 newest are kept | to find out what went wrong. Nothing sends them; `mochi-tiles crashes` lists them |
| `update-looked.txt` beside it: when it last looked for a new version; and `update\` with the setup program, until the next start | to look once a day at most, and to install it |
| `windows.broken` beside it, if `windows.state` was damaged | the same |

`install` keeps the program in `%LOCALAPPDATA%\Programs\MochiTiles`, and tells Windows about it: the Start menu, the list of apps, your PATH, and what starts at sign-in if you want
that. `uninstall` takes all of it back; with `--everything` also your settings and what is in the table above.

Only `start` changes windows, and so writes these. The first one also writes `tiles.toml`, with every option in it and all switched off. `crash-test` keeps its own in the temporary folder and deletes them. Beyond that
it writes only the pictures you ask for.
