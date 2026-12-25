# 0014: Workspaces

## Decision

- **As in Hyprland.** A workspace has a name, belongs to a screen, is made when it is gone to, and is gone when it is left empty. Each screen
  always shows one; a new screen gets the lowest number that is free. Going to a workspace that another screen shows goes to that screen.
- **`window.take` goes along with the window, `window.send` stays.** Mod+Shift and a digit takes along, as Hyprland's own does.
  `workspace.next` and `previous` go round those of the screen in use, numbers first.
- **The windows of a screen that goes away keep their workspaces**, which go to the main screen. The one that was in use is shown there.
- **The Mover hides and shows**, since that waits for Explorer. In this order: move, uncover those that come, hide those that go, and only
  then bring the window in use to the front, which Windows refuses for a hidden one. With nothing in use the desktop gets the keyboard.
- **Until the Mover has said that this is done, Windows' window in front does not count** (`turning`). It is still the one just hidden, and
  would lead straight back.
- **A hidden window that comes to the front shows its workspace**, whoever brought it: its program, Mochi's Flip and taskbar by `run
  window.focus <id>` on the pipe, or the taskbar for a minimised one. Also while paused.
- **The Mover looks each time whether a hidden window still is hidden.** Windows takes the cloak off when somebody activates the window, as Mochi's
  Flip does with the one before when it closes: it stood there over the workspace gone to, in 1 of 2 tries. With the look, right in
  14 of 14.
- **While Mochi's Pop is open, Alt+1 to Alt+9 are free**, as it has them for its rows. Its window is known by its title.
- **The Blob names the workspace gone to.** Nothing else shows it until phase 3 puts workspaces on the Bar.

## Checked

- 20,000 random runs of 150 steps with every command of workspaces: each window on one workspace, each name once, no hidden one empty.
- On the desktop beside Mochi Shell, two screens, windows of its own: show, take, send, next, previous, last, moving a workspace to the other
  screen and back; a program that brings its hidden window to the front or only flashes; minimised and restored, also
  on a hidden workspace; paused; closing the one in use, after which Windows chose no hidden window; Alt+Tab to a hidden one; Pop.
- Ended by force with windows hidden: all in sight and in place again. 100 runs of `crash-test` too.
- **From the shortcut to all windows being changed and the right one in front:** 3 to 6 ms with 4 windows, 10 to 21 ms with 20. The budget is 50.
  Nine changes 50 ms apart ended right.

## Limits

- **A window that cannot be hidden stays in sight on every workspace**: those of programs that run as administrator.
- Minimised windows are not hidden with their workspace. Their taskbar button brings it back.
- A program that hides its own window while it is on a hidden workspace has it shown again with the workspace.
- When a screen comes back, its workspaces do not go back to it yet (ROADMAP).
- A program that asks for attention does not mark its workspace yet (ROADMAP).
- Pop in another language would need its title looked at again. It has the same in all today.

## Turned down

- **Merging the windows of a screen that is gone into the workspace shown**, as before. The arrangement would be lost each time a laptop is taken off
  its dock.
- **Bringing the window to the front from the main thread.** It would have to wait for Explorer.
