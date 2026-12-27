# 0004: Hidden workspaces are cloaked, by Explorer

## Decision

- **A window hidden with its workspace is cloaked** (`tiles_windows::hiding::Hiding`), through Explorer's `IApplicationView::SetCloak`, as
  Windows does with the windows of other virtual desktops. The interface is not documented.
- **It is asked for by its id.** Windows gives an interface a new id when its methods change, so a changed one is refused and not called
  wrongly. After the call the window is asked whether it is cloaked. There is no list of Windows builds to keep up.
- **Where that fails the window is hidden with `SW_HIDE`**, window by window, so that one kind that Explorer does not know does not cost the others.
- **The mark comes first** (`tiles::mark`). A window that cannot be marked is not hidden.
- **The calls run in this program**, on a thread that may wait for Explorer, not in a helper as the shell's do: that would take longer than
  the change of workspace may. If a changed interface does crash the program, the keeper brings the windows back.
- **Putting back** gives all windows their places first and uncovers them last, so they appear where they belong, and an
  Explorer that hangs holds up no window that is not cloaked.

## Measured

Windows build 26300, two screens at 100%, beside a running Mochi Shell, release build, 20 plain windows of one program, median of 20 times:

| | Cloaked | `SW_HIDE` | A pixel in the corner |
| --- | --- | --- | --- |
| Out of sight | 8 ms | 26 ms | 12 ms |
| In sight again | 11 ms | 52 ms | 14 ms |
| This program waits for | 8 to 11 ms (Explorer) | 3 to 4 ms | 1 to 2 ms |

The first call to Explorer took 7 ms.

| | Cloaked | `SW_HIDE` | A pixel in the corner |
| --- | --- | --- | --- |
| Messages the program gets | none | `WM_SHOWWINDOW`, position, paint | position, move, paint |
| Edge, with a page that counts its frames | noticed nothing, **went on at 180 a second** | stopped drawing, lost the focus | went on at 180 a second |
| Dialogs of the window | go with it | stay | stay |
| A program that hangs | at once | when it answers | when it answers |
| Flip and Tasks, unmarked | left out | left out | listed as in sight |
| Flip and Tasks, marked | listed with the workspace | listed with the workspace | listed as in sight, so nothing asks to show it |
| Live preview | yes | yes, of a plain window | yes |
| After the process that did it has ended | stays cloaked | stays hidden | stays there |

A Store app (Calculator) can be hidden and shown all three ways.

`mochi-tiles crash-test`, now with windows hidden both ways and with both at once, and with the test's own windows in front: **100 of 100**
runs good, 25 of them with the keeper ended too, the slowest back after 275 ms.

The test found two mistakes on the way. A window both cloaked and hidden did not come back (19 of 20 runs), since Explorer does
not know it until it is shown. And a window that was maximised again took the keyboard from another one of the same program
(21 of 100 runs); it is now minimised and shown without being activated, which gives a maximised window too.

## What follows for the next phases

- **The keyboard stays with a cloaked window.** Give it to a window of the workspace shown, or to the desktop.
- **A cloaked window cannot be brought to the front** (`SetForegroundWindow` refuses). Show its workspace first.
- **A minimised window that is restored loses its cloak** and stands there with its mark on: go to its workspace or cloak it again.
- **A cloaked window can be moved**, so a workspace can be laid out before it is shown.
- **Explorer does not know a window that is not visible**, and cannot take its cloak off. `Hiding` shows it first and tries again.
- **Neither Explorer nor "visible" can be believed right after asking.** Explorer says that a cloak is off and does nothing, when the window
  was hidden as well and is only just being shown. And a window that is about to be hidden is still visible. `Hiding::show` believed
  both and took the mark off, and then nothing knew that the window was ours to show. The crash test lost one window in 2 of some 1000
  ends for the first reason and in 1 of 300 for the second; hiding and showing without a pause made it 10 of 250.
- **So it asks always, looks afterwards, and keeps the mark until the window is in sight.** `Hiding::show` can fail for that reason: whoever
  calls it tries again a moment later. After that none was lost in 500 ends with the documented way, 400 with both mixed and 1000 ordinary ones.

## Limits

- **Programs do not know that nobody sees them, and go on drawing.** That costs power with a video or a game on a hidden workspace. If it
  matters in daily use, a rule can choose `SW_HIDE` for a program.
- With `SW_HIDE` the dialogs of a window have to be hidden one by one. Workspaces have to do that (phase 2).
- In 1 of the last 160 runs another window of the same program came to the front while they were put back. It may have been a last
  request of the process that died, which the program answered only then; that is not proven.
- Without Explorer nothing cloaked can be shown; what happens then is in 0003.
- Not tried: other Windows builds, windows of programs run as administrator, other
  virtual desktops, and previews of hidden windows that draw with the graphics card.

## Turned down

- **`SW_HIDE` for all.** Three to five times slower, and programs notice. It stays as the way that is always there.
- **A pixel in the corner.** The window is still in sight for the taskbar, Flip and Alt+Tab; which corner is free depends on the screens; and
  it saves no power either.
- **Minimising.** It is animated, and what the user minimised would look the same.
