# 0002: Pure layouts, dwindle first, and nothing moves yet

## Decision

- **Everything that decides is in `tiles-core`, without Windows**: the tree, the layouts, which window is beside which, what a workspace
  remembers, and the rules. It takes and gives rectangles in pixels.
- **Dwindle is the default.** Each new window halves the one in use, and each split goes the way that leaves its halves closest to square.
  Nobody has to choose a direction.
- **All layouts share one tree.** Master and monocle use its order. So changing the layout and back loses nothing.
- **Splits keep their way after the first resize by hand.** Hyprland lets them follow their area's shape unless
  `preserve_split` is set. A test showed what that means: making the left window narrower made the area at the right wide enough to turn its two
  windows from above each other to beside each other. That is a surprise, so `Tree::resize` fixes every split first.
- **Focus goes to the nearest window in a direction, and between equally near ones to the one used last**, so going left and
  right again comes back.
- **Windows kept on top float unless a rule says otherwise.** The first `plan` on a real desktop gave a browser's picture in picture
  a quarter of the screen.
- **Rules use `*`, not regular expressions.** It covers what the usual rules need and saves a dependency.
- **The program does not move windows yet.** The first code that does comes with the watching process that can undo it (ROADMAP, phase 0).
  `plan` shows the whole path up to there on real windows.

## Limits

- Once resized, a split does not turn by itself any more, also when windows around it are gone. `Tree::turn` turns it.
- Windows that cannot be resized float since 0005.
- In the monocle layout no direction led anywhere, since every window has the same place. Since 0007 they go through its windows.
- Sizes a program refuses are not known to the layouts. `plan` says which windows will not fit (0005).

## Checked

`plan` on Windows build 26300 with a 3440×1440 screen and a 1440×2560 one at its left, both at 100%, beside a running Mochi Shell:
each window was given a place on its own screen, below Mochi's Bar and with even gaps, negative coordinates included.

Not tried: screens with different scales, virtual desktops, Store apps, windows of programs running as administrator.
