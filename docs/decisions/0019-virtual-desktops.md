# 0019: Workspaces for each virtual desktop

## Decision

- **Each virtual desktop of Windows has a world of its own**: its workspaces, layouts and what is in use. It is made when the desktop is first shown.
  With one desktop nothing is different.
- **Only the windows of the desktop shown are moved.** Those of others keep their places, and are found as they were left.
- **Windows of hidden workspaces stay cloaked while their desktop is away.** Our cloak and that of the desktop are apart, so nothing flashes when the desktop
  is shown again.
- **They have a mark of our own meanwhile** (`MochiTiles.Away`) instead of the shell's, which would list them with the windows of the desktop shown. One of the
  marks is always there, or nobody could bring the window back after a crash.
- **Neither events nor the registry are believed alone.** Explorer covers the windows of a desktop up to a few milliseconds before the registry names the
  new one. A window that is covered for no reason is looked at again after 100 ms before it counts as gone.
- **A window that is moved to another desktop is new there.** So are those of a desktop that is closed, which Windows moves to the one beside it.
- **A window shown on all desktops is left alone.** Its user wants it always in sight, and a workspace could hide it.
- **`window.urgent` and Flip reach windows of other desktops**: Windows shows the desktop, and the workspace follows.
- **The arrangement of every desktop is kept** (0017), by the desktop's id.

## Checked

On the desktop with a second one made for it and windows of its own: going there and back, eight times in a row within two seconds, a hidden window of the
other desktop brought to the front, one that flashes, moved over, shown on all, closed there, other rules, the desktop closed, quit and started
again on either. Ended by force on either desktop: all back in about 150 ms. 200 runs of `crash-test`, which now uses both marks.

The first version of this left the keeper crashing after it had brought the windows back, before it forgot them: COM was closed before the last object was let
go of. The order of the fields in `Hiding` matters.

## Limits

- When the window used last on a desktop was moved away or closed meanwhile, Windows itself may bring a hidden one to the front there, and its workspace
  is shown. It does not say who chose.
- When a rule changes for a window of another desktop, that window is new when its desktop is shown.
- `why` and `plan` show the windows of the desktop shown.
- Not tried: a PC that never had a second desktop until Mochi Tiles runs, and a screen unplugged with several desktops.
