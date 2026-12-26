# 0021: What there is, for scripts

## Decision

- **`state` says what is on each workspace**, as text or with `--json`; `watch` prints that JSON as one line, now and whenever it has changed. Both
  are the same whole picture (`core/src/status.rs`), so whoever watches never has to put changes together.
- **The one that runs tells the one that watches.** `watch` opens a pipe of its own, `MochiTiles-<session>-watch-<pid>`, and asks to be told there. The
  pipe that everybody asks on takes one request at a time and could not be kept waiting. A thread for each watcher tells it, so a slow one
  holds up nobody and gets only the newest line.
- **`watch` ends with Mochi Tiles**, however that ends, and with the next change once nobody reads it any more.
- **Without a watcher nothing of it is worked out.**
- **No window titles**, only ids and programs: titles change all the time and may hold a message. `why` has them.

## Checked

On the desktop with windows of its own: 11 kinds of change, each one line, 5 to 10 ms after the command or window event; two at once, one of them killed; a reader that
goes away; Mochi Tiles quit and ended by force. No processor time at rest while watched.

## Turned down

- **Following a file.** Every change of focus would be written to the disk, also when nobody looks.
- **A line for each kind of event**, as in Hyprland. A script that misses one is wrong from then on.

## Limits

- Only the workspaces of the virtual desktop shown.
- Where windows are and how large is not told.
