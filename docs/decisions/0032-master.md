# 0032: The master layout with several large windows, on any side

## Decision

- **`masters`** says how many of the first windows are large, from 1 to 9, and **`side`** where they are: `left`, `right`, `top`, `bottom` or `centre`. Both are in `[layout]` for everywhere and in
  `[workspace.<name>]` for one, since an upright screen wants another side than a wide one. `master` is their share of the width, at the top and the bottom of the height.
- **In the centre the others go to both sides**, the first at the right, the next at the left. A single other window goes to the right and the large one to the left, so that no side is empty.
- **One layout, not five**: `layout.next` still goes through three. `layout.masters more` (`fewer`) and `layout.side` change it while running, without a default shortcut. They refuse in another layout, and more
  large windows than there are windows.
- **What was chosen stays** over a restart, until the settings say something else than before, as with the layout itself.
- The places are worked out as if the large windows were at the left, then turned or mirrored. So the smallest sizes, the gaps and the rounding are the same on every side.
- **Dragging an edge of a large window** resizes it, and in the centre both its edges move, since it stays in the middle.

## Checked

In the rules: each side with one and with two large windows, every edge dragged, and 20,000 random runs with sizes that windows refuse to go below. With five windows of its own on two screens: every side, more and
fewer, growing, a restart, settings changed while running. Dragging an edge was tried in the rules only.

## Limits

- When the windows at one side need more room than those at the other, the large ones are not quite in the middle.
- As with every change of layout, windows that need more room than their new tiles have can overlap.
- The windows that are not large cannot be made higher or lower.
