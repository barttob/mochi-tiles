# 0016: Settings of a workspace

## Decision

- **`[workspace.<name>]` has `screen`, `layout`, `gaps` and `keep`.** Each may be left out, and is then as everywhere.
- **Screens have numbers: the main one is 1, the others follow from left to right** (`found::monitors`). A number can be written down without
  looking anything up, and `plan` shows it.
- **A number counts when the workspace is made, when the setting changes, and when a screen with that number comes that was not there before**
  (`Workspace::waits`). Otherwise a workspace stays on its screen, known by its monitor (0015): with the middle one of three unplugged, the last
  one becomes number 2, and nothing should move for that.
- **What the user does by hand comes first**: a workspace moved to another screen stays there, and a layout chosen with a shortcut stays, while the
  setting is the same.
- **A screen begins with a workspace that belongs to it**, and never takes a number that belongs to another one.
- **`keep` means there from the start**, not only once it was gone to, as Hyprland's `persistent`.

## Checked

- 20,000 random runs with three sets of settings that change meanwhile: every kept workspace is there, no window lost, the one in use stays in use,
  and unplugging and plugging in again still gives everything back.
- On the desktop with two screens and windows of its own: start, going to one from the other screen, taking a window along, gaps, layout and
  screen changed in the file while running, a mistake, and the table removed.

## Turned down

- **Screens by the name of their monitor.** It is long, has to be looked up, and two alike have the same. It can be added beside the numbers.

## Limits

- Another main screen, or screens placed otherwise in Windows, change the numbers. That is seen at the next start.
- Windows cannot be told their workspace by a rule yet (ROADMAP, phase 4).
