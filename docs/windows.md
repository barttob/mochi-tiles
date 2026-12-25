# Other programs' windows: what goes wrong

What to know before moving windows on Windows. Points marked **check** are how Windows is known to behave but were not tried in this
project; try them before relying on them, and write down what you find. Points marked (shell) were found by Mochi Shell, with the number of its
decision in `reference/docs/decisions/`.

## Which windows

- `tasks::switch_windows(None)` lists the ordinary ones: visible, not owned (dialogs), no tool windows, not cloaked, with a title. Its rules
  are the taskbar's, so users find them natural.
- Float by default: windows kept on top (done; a browser's picture in picture was the first thing `plan` got wrong), dialogs, windows that cannot be
  resized (no `WS_THICKFRAME`), and ones with a largest size.
- Some windows show before they are finished: without a title, at a first size, cloaked. Wait for `EVENT_OBJECT_UNCLOAKED`,
  or a title, or 200 ms, whichever comes first. Splash screens go before that.
- Store apps live in a frame of `ApplicationFrameHost.exe`. `tasks::identity` finds whose it is, and `settled` says whether it is
  known yet.
- Handles are used again after a window is gone. Know a window by its handle, process id and `process::start_time` together, above all in
  what is kept on the disk.
- Elevated windows (Task Manager, installers) refuse to be moved, though they can be seen and brought to the front (shell, 0004). Find out
  with the first refusal, float it, and say so in `why`. Shortcuts do not arrive while one is in front.

## Moving

- **A window is larger than it looks**: 7 or so invisible pixels at its left, right and bottom. `placement::place` takes the edges
  that are seen and allows for the rest, measured on the window itself, never assumed.
- `SWP_ASYNCWINDOWPOS` always, or a hung program holds this one up. It also means the window is **not** there yet when the call returns.
- **Restore before moving** a maximised or minimised window. `ShowWindow(SW_RESTORE)` runs an animation and moves it twice;
  `SetWindowPlacement` with the place wanted does it in one.
- **Two scales, two tries.** A window that gets to a screen with another scale resizes itself afterwards. Ask again after 120 ms
  (shell, 0026).
- **Programs refuse sizes.** A smallest size (`WM_GETMINMAXINFO`, which must not be asked of a hung window: use
  `SendMessageTimeout`), steps (terminals), a fixed shape. After moving, read back. If it differs, accept it, centre the window in its tile, and
  remember; **never ask in a loop**.
- Programs move themselves, on starting above all, to where they last were. Put them back once or twice, then let them float and say
  so in `why`.
- Move the windows that get smaller first, then the others, so they do not cover each other on the way. `DeferWindowPos` moves several at once, but
  its use across processes with asynchronous moves is doubtful (**check**).
- Never `SWP_NOZORDER` alone for a window that is to come forward, nor a changed order for one that is not.

## Hiding a workspace

Decide in phase 0, with a record. What is known:

| Way | For | Against |
| --- | --- | --- |
| Cloaking (`IApplicationView::SetCloak`) | instant; programs do not notice; it is how Windows hides other desktops | undocumented; the interface has to be right for each Windows build. The documented `DWMWA_CLOAK` works for one's own windows only. Flip and Tasks list the window only while it is marked (`docs/mochi.md`), and after a crash the shell cannot undo it |
| `ShowWindow(SW_HIDE)` | documented | programs notice, and some break; **a window left hidden after a crash is lost to its user**, unless it is marked and the shell runs. Flip and Tasks list it only while it is marked, perhaps without a preview |
| Out of sight, a pixel in a corner of the screen | documented; Flip, Tasks and previews keep working | the taskbar shows everything; programs may move back; visible on some arrangements of screens |
| Minimising | documented, understood by all | animated; programs stop playing or drawing; what the user minimised looks the same |

Whatever is chosen: the shell's undocumented calls run in a helper process, so that a changed interface crashes the helper and not the program (shell,
0025). That is too slow for this one. Read the build number, know which builds the interface is right for, and fall back to a
documented way on others.

## Focus

- `SetForegroundWindow` is refused unless this process had the last input. A shortcut from `RegisterHotKey` counts as input; a command from
  the pipe does not. `toplevel::force_to_front` handles both.
- On an empty workspace the focus goes to the desktop, or keys keep going to a window that is hidden.
- When the window in use closes, Windows picks one by itself, possibly on another workspace. Correct it, but do not follow
  it there.
- When a program brings its hidden window to the front (a link opens in a browser elsewhere), go to its workspace. When it only flashes, mark the
  workspace.
- Focus that follows the pointer: `SPI_SETACTIVEWINDOWTRACKING` does it in Windows itself, without a hook (**check**). It is the
  user's setting: put it back.

## Hearing of changes

- `TaskWatcher` hears windows open, close, hide, uncloak, minimise and come to the front. `MoveWatch` hears drags begin and end. Both use
  `WINEVENT_OUTOFCONTEXT`, which loads nothing into other programs, and need a message loop on their thread.
- Still needed, in `tiles-windows`: `EVENT_OBJECT_LOCATIONCHANGE`, to see that a program moved itself. It is called for every
  movement of every window, the pointer included: filter by window at once, and do nothing else there.
- Events come late, in odd order, and for windows that are gone. Treat one as "look at this window again", never as the truth.
- `DisplayChanged` comes several times while screens are being found, and Windows moves windows itself in between. Wait until 500 ms have been
  quiet. Remember which workspace was on which screen by `Monitor::name`, so that docking brings everything back.
- After sleep, unlocking or a remote session: look at everything again.

## Shortcuts

- `RegisterHotKey`, not a hook; why is in `docs/mochi.md`. It gives a press, not a release, and repeats unless `MOD_NOREPEAT` is set.
- A mode registers its keys when it begins, plain letters too, and unregisters them when it ends. **`Hotkey::parse` refuses plain
  letters**, rightly for the shell; modes need a parser of their own. A mode ends with Escape, always, and by itself when nothing is
  pressed for a while.
- Alt+letter is a menu's shortcut in many programs. It is still the best default; make changing the modifier one line in the settings
  (`mod = "Alt"`).
- With layouts that have AltGr (Polish, German), AltGr is Ctrl+Alt: a shortcut with Ctrl+Alt+letter would take letters away
  from people. Never have one by default.
- Dragging with Alt held needs a low-level mouse hook, only while Alt is down, on a thread of its own that never waits.

## Fullscreen

- A game or video in fullscreen is not to be touched, nor are the others on its screen while it is there.
  `appbar::fullscreen_on` tells.
- "Fullscreen" as a command here means: the window over the whole work area, its tile kept for it.

## Looks

- `DWMWA_BORDER_COLOR` colours the border of any window from Windows 11 on, and `DWMWA_COLOR_DEFAULT` gives it back. It is 1 pixel or so,
  follows the corners, and costs nothing. Some programs that draw their own frame show none.
- `DWMWA_WINDOW_CORNER_PREFERENCE` chooses between Windows' corners and none; no radius of one's own.
- Overlays (tabs of a group, a mode's name, where a dragged window will land) are windows of this program:
  `WindowKind::Overlay` with `set_click_through`, made when shown and dropped after, like the shell's Snap.
- **Moving a window smoothly means asking its program to draw itself anew for each step**, and many cannot at 60 a second. Two ways to try
  in phase 6: `SetWindowPos` for each frame, only the place and not the size; or a live preview (`thumbnails`) that glides in an overlay
  while the window itself jumps underneath. Off when `theme.motion` is false. If neither is good, no animation is better than a poor one.

## Testing

- What decides is tested in `tiles-core`, with random runs of open, close, move and resize: no window lost, none twice, none
  overlapping, none outside.
- What moves is tested on windows this program opens itself (as `reference/app/src/roles/dummy.rs` does), never on
  the user's.
- By hand, in each phase: a browser, an editor built on Electron, a terminal, Explorer, an Office program, a Store app, Task Manager, a game, an
  installer; with two screens of different scales; with a program that hangs.
