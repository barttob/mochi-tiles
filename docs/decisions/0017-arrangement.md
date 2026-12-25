# 0017: The arrangement is there again after a restart

## Decision

- **The world is written to `%LOCALAPPDATA%\MochiTiles\arrangement.state`** (`tiles_core::arrangement`): workspaces, trees with their shares, floating
  places, layouts, what is minimised, which one each screen shows, and what waits for a screen that is away. It is written a second after
  the last change and when quitting, on a thread of its own, and only when it differs.
- **A window is known by its handle, its process and when that started**, as on the way back (0003). So it works when Mochi Tiles is
  quit, updated or crashes. **After a restart of Windows all windows are new**: then only the workspace each screen shows and its layout come
  back. For more, programs and titles would have to be stored.
- **Only what was chosen by hand is written of layouts and shares.** The rest is as `tiles.toml` says at the next start, and a rule that says something
  else about a window by then is done.
- **The saved screens are taken first, and then changed to those there are** (`World::set_screens`), so a screen that came or went meanwhile is the
  same case as unplugging it (0015).
- **The workspace of the window in front is shown**, also if it was a hidden one. What one looks at must not vanish at the start.
- **A file with anything wrong in it is not used at all**, and the start says so.
- **`start --only` has a file of its own**, so that trying something out does not cost the others their places.
- **`plan` and `why` go by the same file** when Mochi Tiles does not run. `plan --layout` does not, for that asks about another layout.

## Checked

- 20,000 random runs, written and read again every ten steps: no window lost, doubled or out of place.
- The file cut off at each word, and with each word missing: refused, or a world that works.
- On the desktop with two screens and windows of its own: quit and started again, ended by force and started again, a window minimised
  meanwhile, a window of a hidden workspace in front, other rules, a damaged file. Nothing is written at rest.

## Limits

- A floating window that was moved while Mochi Tiles was not running goes back to where it floated before.
- What changed in the last second before a crash may be lost.
- Not tried: a real restart of Windows, and an arrangement of all programs of a day.
