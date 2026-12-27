# 0003: The way back, and the keeper

## Decision

`app/src/way_back.rs`, after the shell's Bounce (`reference/docs/decisions/0005-taskbar-and-bounce.md`), in this order:

1. Put back what a run that died left in `%LOCALAPPDATA%\MochiTiles\windows.state`. If the process that wrote it (same id and
   start time) still runs, refuse to start.
2. Start the keeper (`mochi-tiles keeper --watch <pid>`, the same exe), detached and out of the job if allowed, and wait until it holds
   a handle on this process.
3. `WayBack::take` writes down what a window is like and only then says that it may be changed. One write for all windows given at
   once, to a temporary file that is renamed. A keeper that has died is replaced first.

Quitting puts the windows back and ends the keeper. When the program dies, the keeper does it, and notes it in `keeper.log`.
`mochi-tiles restore` does the same by hand.

- **Only what Mochi Tiles does is undone.** A window that is not visible is shown only if it has the mark that goes on before
  hiding (`mochi_windows::tiles::mark`); one that went to the tray by itself stays there. A window the user minimised stays minimised,
  and comes back in its old place when opened.
- **What was only given a border colour gets only that back** (0010).
- **A window counts as back when its program answers and its state is right**, looked at 120 ms or more after asking, and is asked at
  most four times in about a second. Requests of the run that died may still be waiting in a busy program.
- **One that does not come back stays written down**, for `restore` or the next start. The next run keeps what it was like at first.
- **A window whose screen is gone** goes where Windows puts it on one that is there.
- **A damaged line costs only itself.** The file is kept as `windows.broken` and the line is named.
- **`tiles-windows`** has the Windows calls for this, with `unsafe`, as `docs/mochi.md` describes.

## Results

`mochi-tiles crash-test` (release build): six windows of its own, one of them maximised and one on top, are moved, hidden, maximised, put on top and
given a border colour at random by a process that is ended by force after 0 to 700 ms. In every fourth run the keeper is ended as
well, and `restore` has to do it. A run is good when each window's place, size, maximised, visible and top-most are what they were, no mark is left
and the file is gone.

- **100 of 100** runs were good; in 96 the windows had been changed when the process died, and in 25 the keeper died too.
- The slowest was back 256 ms after the end. At least 120 ms of that is waiting to look again; the windows are asked at once.
- The window in front never changed while they were put back. That was luck: 0004 says when it did, and what was done about it.

By hand, on the same kind of windows:

| Case | What happened |
| --- | --- |
| Their program hangs while the other dies | the keeper gives up after 1.6 s and keeps the file; `restore` afterwards brings all six back |
| A second run beside the first | refuses, and names the process |
| Both processes die, then a new run starts and dies | all back as at first |
| Only the keeper dies | it is replaced before the next window is changed |
| A line of the file is damaged | the other windows are back; exit code 1 and the line's number |
| It ends by itself | all back, no file, no keeper |

The first version failed 8 of 12 runs; what it did not know is in `docs/windows.md` (a maximised window that is moved).

## Explorer away

Only Explorer takes a cloak off (0004). When it had crashed and this program ended before it was back, by force or by quitting, the keeper gave up after a
second and the windows of hidden workspaces stayed out of sight until `restore`. Now **the keeper goes on for ten minutes, once a second, with the
windows that are still cloaked**, and only those. It stops when `restore` or a new start has taken over.

Tried by ending Explorer for 3 to 15 seconds: the cloaks stay on without it, and windows of hidden workspaces stay hidden. Killed, or asked to quit, while it was
away: every window back about a second after it. Going to another workspace meanwhile shows nothing until it is back, and then the right windows.

## Limits

- Windows does not say which colour a border has. Putting back gives Windows' own, so a colour the program chose is lost, and the test
  cannot check it.
- A window snapped by Windows comes back in its place, but no longer counts as snapped.
- The order of windows from front to back is not kept.
- A program that hides its own window while it is hidden with a workspace gets it shown.
- Whoever ends the whole process tree ends the keeper too. `restore` or the next start then does it.
- Not tried: signing out, screens with different scales, a screen that goes away between (only simulated), and windows
  of programs run as administrator.

## Turned down

- **Writing down whether a window is hidden now, at each change of workspace.** It would write to the disk on every switch. The mark is on the
  window itself and outlives the process.
- **A keeper as a thread.** It dies with the process.
- **Counting a window as back without asking its program.** A hung one still has requests waiting that would move it afterwards.
