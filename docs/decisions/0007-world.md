# 0007: The world

## Decision

- **`World` (`core/src/world.rs`) holds every screen, the workspace on it, and every window once.** News from Windows and commands
  change it; `World::places` says where every window in sight goes. `plan` uses it too, so there is one way to work that out.
- **One workspace for each screen for now.** More of them need hiding, and come in phase 2.
- **The places of floating windows are in it as well.** So a window can go back from the whole screen, float where its tile was, and come
  along when its screen goes away. The other side of that: **tell the world (`moved`) when a floating window was dragged**, or
  `places` puts it back.
- **Minimised windows keep their screen and whether they float**, but not their tile: they open beside the window used last.
- **The window in use can always be seen.** When a tiled window comes into use, another one that has the whole screen gives it up. Floating
  ones are above it and change nothing.
- **At the edge of a screen, focus and moves go on to the next one**, to the window on the same height, as if the screens were one. An
  empty screen can be gone to.
- **From a floating window any direction leads back to the tiled one used last.** In the monocle layout left and up go to the window
  before, right and down to the one after.
- **Windows of a screen that goes away go to the main one.** A list without any screen is ignored: Windows gives one while it looks for its
  screens.

## Checked

- 300 random runs of 150 steps in each test, and 60,000 once: windows opening, closing, minimised, dragged; focus, moves, floating, whole
  screen, sizes, layouts; screens coming, going and changing their order. After each step every window is there once and has one
  place, tiles are inside their screen and apart, and the one in use can be seen.
- They found two ways to end up with a window in use behind another one that had the whole screen. The rule is in one place now
  (`Workspace::keep_in_sight`).
- `plan` said and drew the same as before on a real desktop, in all three layouts.

## Limits

- When a screen comes back, its windows stay where they went. Going back is for phase 2.
- No direction leads to a floating window; only opening one or a click does.
- The smallest sizes of programs (0005) are not known here yet.
- The random runs have nine windows at most. With many more on one screen, tiles get as small as their gaps and then no longer fit.
