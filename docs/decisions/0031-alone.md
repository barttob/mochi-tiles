# 0031: A window that is alone needs no gaps

## Decision

- **`alone = false` in `[gaps]`**, or in the gaps of one workspace, gives a tiled window that is the only one to be seen all the room there is, and no border. It is `true` unless changed.
- **Seen, not open, is what counts**: in the monocle layout every tile is alone. A floating window above it changes nothing, since it is not beside it.
- **Not on a scratchpad**, which is smaller than the screen and lies on others.
- The layout decides it (`Layout::places`), from the windows it lays out at that moment, so that gaps and borders cannot disagree with it.

## Checked

In the rules, with tests; and with windows of its own on two screens: one tile and a floating window above it, the option switched on and off while running, for one workspace only, monocle, and a screen
without a taskbar, where such a window covers all of it and is not taken for a video. The crash test takes borders away too.

## Limits

- With one such window on each of two screens, no border says which one is in use.
- Windows rounds the corners of a window, and leaves the line where its border was see-through, one pixel wide. Changing the corners would be another change to people's windows, to be undone too.
