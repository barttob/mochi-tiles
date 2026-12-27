# 0026: A scratchpad

## Decision

- **A scratchpad is a workspace that drops in over the one in use.** `workspace.toggle <name>` has it come and go, `window.send <name>` puts the window in use on
  it. Any name will do, and there can be several, one at a time. `scratchpad` is on Mod+S and Mod+Shift+S.
- **It leaves a tenth of the screen free on each side**, and its windows are tiled in what is left. What is under it stays where it is, in sight.
- **It goes as soon as another window gets the keyboard**, by a click, a shortcut or Alt+Tab, and when its last window closes. In Hyprland it stays and keeps
  the keyboard. Windows has no layers: a window under it that is clicked would come up through it.
- **It is a scratchpad from the start if a shortcut toggles it** (0027).
- **It comes to the screen in use.** It is none of those that `workspace.next` goes through. `workspace.show <name>` shows it as any other, and then it is one until it
  is toggled again.
- **A window that opens while it is there is on it**, which is how an empty one is filled.
- **Going to a hidden window of it, by Flip or the taskbar, has it drop in** instead of taking the screen for itself.
- **For 100 ms after that the window from before cannot send it away again.** A switcher that closes has Windows bring that one back, 5 ms after the
  scratchpad came in two of three tries with Flip. The window asked for is put in front again then, once, and not while a mouse button is down. Having Flip
  close first was tried: then Tiles heard of the old window while it changed the workspace, and stayed on the old one in 6 of 25.
- **The Mover puts its windows right behind the one in front** (`state::put_behind`): shown again, they would be behind those of the workspace under it.
- **The next start begins without it**, unless one of its windows is in front, and remembers its windows.

## Checked

20,000 random runs. On the desktop with windows of its own: coming and going (6 ms), which windows are above by asking Windows, over an empty workspace, on the other screen, a tile under
it activated, a hidden window of it activated, all its windows closed, other settings, pausing, quitting and ending by force while it was there.

## Limits

- It appears at once, without sliding in (ROADMAP, phase 6).
- Its size cannot be set, but its `gaps` and `layout` can, by `[workspace.scratchpad]`.
- The Blob says nothing when it comes with windows on it.
