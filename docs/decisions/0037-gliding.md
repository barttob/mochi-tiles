# 0037: Windows may glide to another place, for trial

## Decision

- **`[motion] windows = true` has tiled windows glide to another place** in 160 ms, quick at first, and never too far. **It is off** until somebody has said that it looks good: no animation is better than a poor
  one. It is taken out again otherwise.
- **A window has its new size at once, and only its place changes** for each frame. Moving alone every program followed; being resized for each frame not every one did (`docs/windows.md`).
- **It begins with one of its edges where that was**, so it covers nothing but what it covers before and after. One that only gets larger or smaller does not glide.
- **Only what a command moves.** At once in their places are windows that are new, that were hidden, that come from another screen, that share a tile with tabs, and all while one is dragged.
- Mochi's own `motion` in `[glaze]`, and Windows' setting for animations, switch it off too. The option is here and not there because it is about other programs' windows.
- **The Mover does it**, a step for each frame of the screen, and only while a window is on its way. Another job, or a new place for the window, is taken up between two frames. One that nobody arranges any more, as when
  pausing, is put to its place first.

## Checked

With windows of its own: changing places, growing, twelve moves in quick succession, pausing, quitting and an end by force in the middle, another workspace and screen, switched on while running. The path went one way only, in 28 to 38
steps, and was over 142 to 154 ms after the command was started. No processor time was used at rest.

## Limits

- **How it looks was not judged.** The contents of a window that changes its size may show it for a moment.
- Two windows that change places cover each other on the way.
- Workspaces do not slide, and a window that is let go after a drag is in its tile at once.
