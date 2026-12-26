# 0033: The scrolling layout shows whole columns

## Decision

- **`scrolling`: a column for each window**, side by side in the order of the tree, of which `columns` are in view (2 unless changed, from 1 to 9; `[layout]` and `[workspace.<name>]`). New windows open at the right
  of the one used last.
- **Only whole columns are shown.** In niri and Hyprland the next column peeks in at the edge. Windows cannot cut a window off at the edge of its screen: what sticks out is seen on the next
  one. So the columns in view fill the screen, and the others are hidden.
- **The view follows the tiled window used last**, and goes no further than it must. Moving, closing and minimising keep to that; there is no command that only scrolls.
- **Hidden is hidden, whatever for**: a column out of view takes the way of a window on a hidden workspace (`World::hidden`), with its marks for the shell, its way back and its `window.focus`. So Alt+Tab, the
  taskbar and `window.urgent` find it, and the view goes there.
- **Widths** are kept for each window beside the others, so a wide column stays wide when the view moves. `window.grow` and dragging an edge change them. Columns that need more room than there is are fewer in view.
- `alone = false` counts what is seen: with one column in view it has the whole screen.
- What was scrolled, the widths and the number of columns come back after a restart.

## Checked

In the rules, with 20,000 random runs. They found that going to a window out of view on a hidden workspace showed the workspace and not the window. With five windows of its own on two screens: going through the strip, moving, growing,
more and fewer columns, activating a window that is out of view as Alt+Tab does, also from another workspace, minimising, a restart, an end by force, pausing. A window out of view was seen and in front 11 to 23 ms after
`mochi-tiles run` was started.

## Limits

- One window in each column. Several above each other are for groups (ROADMAP, phase 6).
- Nothing moves smoothly: columns come and go at once.
- Dragging the edge between two columns was tried in the rules only.
