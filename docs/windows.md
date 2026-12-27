# Other programs' windows: what goes wrong

What to know before moving windows on Windows. Points marked **check** are how Windows is known to behave but were not tried in this
project; try them before relying on them, and write down what you find. Points marked (shell) were found by Mochi Shell, with the number of its
decision in `reference/docs/decisions/`.

## Which windows

- `tasks::switch_windows(None)` lists the ordinary ones: visible, not owned (dialogs), no tool windows, not cloaked, with a title. Its rules
  are the taskbar's, so users find them natural.
- Float by default: windows kept on top (a browser's picture in picture was the first thing `plan` got wrong), dialogs, and windows that
  cannot be resized (no `WS_THICKFRAME`). Not those whose smallest size is their largest: Zen says so while it starts (0005).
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
- **Programs refuse sizes**, 13 of 22, most of them a width below about 500 pixels and one below 802 (0005). `tiles_windows::limits::smallest` asks them beforehand, and all kept to
  their answer; it changes while they start. The layouts
  know the answer (0011). After moving, read back all the same. If it differs, accept it and centre the window in its tile; **never ask
  in a loop**. No program had steps, terminals included.
- Programs may move themselves, on starting above all, to where they last were. None of 22 did (0005). Put them back once or twice, then
  let them float and say so in `why`.
- Move the windows that get smaller first, then the others, so they do not cover each other on the way. `DeferWindowPos` moves several at once, but
  its use across processes with asynchronous moves is doubtful (**check**).
- Never `SWP_NOZORDER` alone for a window that is to come forward, nor a changed order for one that is not.
- **A window that Windows snapped stays snapped for Windows when it is moved** (`IsWindowArranged`), until `SetWindowPlacement` puts it
  somewhere. After snapping, Explorer brings a `ForegroundStaging` window to the front and some 30 ms later the windows to pick from,
  so everything that is done when the front changes happens in the middle of a snap (0013).
- **A maximised window that is moved stays maximised for Windows, at the size of a tile** (0003). Restore it first, and never take
  `showCmd` alone as proof that a window fills its screen.
- `ShowWindowAsync` and `SWP_ASYNCWINDOWPOS` wait in the program's queue, in the order asked, also after the process that asked
  has died (0003).
- **Windows ignores `HWND_TOPMOST` for some windows of programs in the background, though it reports success**, however often it is
  asked: always for the first of four windows a new process opened, never for one that was alone. Why is not known. On, off
  and on again held every time (15 of 15), which is what `tiles_windows::state::set_topmost` does.
- `SW_MAXIMIZE` brings the window to the front if this process may choose the one in front, or if its program is in front with
  another window. `SW_SHOWMINNOACTIVE` with `WPF_RESTORETOMAXIMIZED`, then `SW_SHOWNOACTIVATE`, maximises without that.

## Hiding a workspace

Windows are cloaked, and hidden with `SW_HIDE` where Explorer refuses; what was measured and turned down is in decision 0004. Use
`tiles_windows::hiding::Hiding`, which marks them as well, on a thread that may wait for Explorer.

- **A cloaked window keeps the keyboard.** Give it to another window, or keys go where nobody sees them.
- `SetForegroundWindow` of a cloaked window may be refused or may **take the cloak off** (0014): look at each arrangement whether what was hidden
  is. Restoring a minimised one takes its cloak off, without anyone asking.
- Programs do not notice being cloaked, so they go on drawing: Edge at 180 frames a second.
- Cloaks outlive Explorer, and without it none can be taken off (0003).
- **Never believe that a cloak is off without looking** (`is_cloaked`), above all of a window that was hidden with `SW_HIDE` too (0004).
- A window's dialogs are cloaked with it. `SW_HIDE` leaves them standing.
- `DWMWA_CLOAKED` is 2 for our cloak and for the one of another virtual desktop alike. Only the marks tell them apart
  (`hiding::is_marked`). They are apart all the same: ours can be put on and taken off while another desktop is shown.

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
- `tiles_windows::moves::LocationWatch` hears that a window moved, whoever moved it. It is called for every step of every
  window: filter by window at once, and do nothing else there. Look at the window once it has been still for a while (0008).
- **A callback of one of these can come while the thread is busy**, since COM lets them in, and a window's own message is dropped then
  (`window.rs`, `dispatch`). Only take notes in a callback, and look at the notes again before going back to sleep.
- Events come late, in odd order, and for windows that are gone. Treat one as "look at this window again", never as the truth.
- `DisplayChanged` comes several times while screens are being found, and Windows moves windows itself in between. Wait until 500 ms have been
  quiet. `Monitor::name` is an output's and can be
  another monitor's after plugging in; `tiles_windows::screens::key` is the monitor's own (0015).
- By default Windows 11 minimises the windows of a screen that goes, and restores and moves them when it comes back (**check** when exactly).
  Do not take that for the user's doing.
- After sleep, unlocking or a remote session: look at everything again.

## Shortcuts

- `RegisterHotKey`, not a hook; why is in `docs/mochi.md`. It gives a press, not a release. Every letter and digit is free with Alt and
  with Alt+Shift beside the shell (0006).
- **Send an unassigned key (`0xE8`) as soon as a shortcut arrives.** Otherwise letting go of Alt before the letter opens the program's
  menu, and with Alt+Shift it changes the keyboard layout.
- **After that key `MOD_NOREPEAT` no longer holds repeats back.** Look at the pressed key every 15 ms until it is up, and take what
  arrives before as repeats.
- A mode registers its keys when it begins, plain letters too, and unregisters them when it ends. `Hotkey::parse` refuses plain
  letters, rightly for the shell; `Config::hotkeys` reads them for modes. A mode ends with Escape, always, and by itself when nothing is
  pressed for a while (0023).
- Alt+letter is a menu's shortcut in many programs. It is still the best default; make changing the modifier one line in the settings
  (`mod = "Alt"`). Alt+Left and Alt+Right are Back and Forward, so directions are H, J, K and L.
- With layouts that have AltGr (Polish, German), AltGr is Ctrl+Alt: a shortcut with Ctrl+Alt+letter takes letters away from people
  (tried: `ą` was gone). Never have one by default. Those with Alt alone leave AltGr's letters be.
- Dragging with Alt held needs a low-level mouse hook, on a thread of its own that never waits (0024). **Never call `SendInput` from inside a
  hook of the same kind**: it waits for that hook, 300 ms for each event.

## Fullscreen

- A game or video in fullscreen is not to be touched, nor are the others on its screen while it is there.
  `appbar::fullscreen_on` tells.
- Windows keeps a list of the games it has seen, `HKCU\System\GameConfigStore\Children`, with `MatchedExeFullPath` (0044). TUNIC, which covers its screen without
  exclusive fullscreen, is told by that only.
- "Fullscreen" as a command here means: the window over the whole work area, its tile kept for it.

## Looks

- `DWMWA_BORDER_COLOR` colours the border of any window from Windows 11 on, and `DWMWA_COLOR_DEFAULT` gives it back. It is 1 pixel or so,
  follows the corners, and costs nothing. Some programs that draw their own frame show none. It cannot be read: `DwmGetWindowAttribute`
  answers `E_INVALIDARG` (0003).
- `DWMWA_WINDOW_CORNER_PREFERENCE` chooses between Windows' corners and none; no radius of one's own.
- Overlays (tabs of a group, a mode's name, where a dragged window will land) are windows of this program:
  `WindowKind::Overlay` with `set_click_through`, made when shown and dropped after, like the shell's Snap. **In a process of their own**: the
  graphics device leaves 20 MB behind (0023).
- **Moving a window smoothly means asking its program to draw itself anew for each step**, and many cannot at 60 a second. Two ways to try
  in phase 6: `SetWindowPos` for each frame, only the place and not the size; or a live preview (`thumbnails`) that glides in an overlay
  while the window itself jumps underneath. **Measured** for the first, for 160 ms at 30 frames, with Paint, a page in Edge and windows of this program's own: moved without
  changing size, every window was where it should be in every frame, and no program fell behind. Resized for each frame, a page in Edge kept up too; Paint was late in 2 to 17 of the 30 frames, and windows that had not been resized
  before in nearly all of the first time. Whether what is in them looks right while they change was not measured: that takes eyes.
  Off when `theme.motion` is false. If neither is good, no animation is better than a poor one.

## Testing

- What decides is tested in `tiles-core`, with random runs of open, close, move and resize: no window lost, none twice, none
  overlapping, none outside.
- What moves is tested on windows this program opens itself (as `reference/app/src/roles/dummy.rs` does), never on
  the user's.
- By hand, in each phase: a browser, an editor built on Electron, a terminal, Explorer, an Office program, a Store app, Task Manager, a game, an
  installer; with two screens of different scales; with a program that hangs.
