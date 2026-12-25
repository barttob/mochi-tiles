# 0012: Settings are followed while running

## Decision

- **`start` follows its file**: `%APPDATA%\MochiTiles\tiles.toml`, or that of `--config`. The file is read on the watch's thread
  (`settings::follow`), never on the main one, and tried again while an editor still holds it.
- **The first start writes the template** where there is no file. `plan`, `why` and `check` write nothing, and nor does `--config`.
- **A mistake changes nothing.** The settings before it stay, and it is told once: in the terminal, in the shell's Blob, and by `why` until it is
  right. A start with a mistake fails: with the defaults instead, windows would be tiled that a rule wants left alone.
- **Rules are compared for each window, old against new** (`config::is_news`). Only where they say something else is it done. A new rule
  counts also when it says what would have been done anyway, for the window may float for want of room.
- **A window that is to be ignored goes back to where it was** (`WayBack::release`) and is no longer written down. If only its border was ours,
  it stays where its user put it.
- **A minimised window is new when it comes back**, if the rules changed for it.
- **A new `default` or `master` is for every screen**; one that is the same leaves the layout that was chosen with a shortcut.

## Checked

On the desktop with windows of its own: gaps, layout, `master`, `[keys]`, rules that tile, float and ignore, a rule for a minimised window, a
mistake, a deleted file, and a rule while paused. A change is seen in 160 ms, of which the watch waits 150 for the editor to finish.
Then 200 forced ends of `crash-test`, since the way back changed.

## Turned down

- **Doing every rule anew after each change.** It would undo what the user did by hand because of a line about another window.
- **Starting with the defaults when the file has a mistake.** See above.

## Limits

- Rules look at a window's title when it opens and when the rules change, not when the title changes.
- The Mover waits while a window is put back: 120 ms as a rule, about a second when its program hangs.
