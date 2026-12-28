# 0045: Numbers of its own for each screen

## Decision

- **`separate = true` under `[workspaces]` gives every screen its own workspaces 1 to 9.** Mod+2 is then the second one of the screen in use, and never goes to
  another screen. Off as before, which is how Hyprland does it.
- **Inside, every name is still there once**: `2` is of screen 1, and `2:2` of screen 2. The arrangement on the disk, the way home of a workspace whose
  screen was unplugged and the settings of a workspace all go by that. Only a command turns a plain number into that of the screen in use (`World::named`).
- **`2:2` can be said anywhere**, `1:2` too. A script needs it, so `state` and `why` always say it in full. The Bar and the picture of all workspaces say the
  number alone where it is on its own screen.
- **A screen keeps its number while one of its workspaces waits for it.** With the main screen gone the other one would become number 1, and its workspaces would mix with
  those that wait. Once nothing waits, the numbers are those of `mochi-tiles plan` again.
- **A workspace moved to another screen gets a number there**, its own if that is free. So does each when the setting changes.
- **Names are for all screens.** `mail` twice would be two places to look for it.

## Checked

- 20,000 random runs with the setting switched on and off, screens coming and going, scratchpads and restarts: each window on one workspace, each name once, each number of its
  own screen's, and unplugging and plugging in again gives everything back.

## Turned down

- **A second field for the number** beside the name. Every place that goes by names would have to know both.
- **`screen` for a number** in `[workspace.<number>]`. Every screen has that number; `check` says what to write instead.

## Limits

- A version before this one cannot read an arrangement with separate numbers, and starts without it.
- A number used as a scratchpad keeps the name it was made with. Another workspace may have to take the next number for that when screens change.
