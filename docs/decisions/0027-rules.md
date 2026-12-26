# 0027: What rules say of a window that opens

## Decision

- **The first rule that fits decides, with all it says.** Beside `do` it may say `workspace`, `size`, `place`, `focus` and `pinned`. `do` can be left
  out: then it is as if no rule had said it, but `size`, `place` and `pinned` have a window float.
- **All but `do` count when the window opens, and once.** Later its user decides. Of a window that was open before Mochi Tiles only `workspace` and `pinned`
  count, and nothing is shown for it: its user has put it where it is.
- **`workspace` goes along with the window, `focus = false` stays.** With both, a program starts in the background. For a scratchpad, that drops in.
- **A window that is not to have the keyboard may take it all the same**, as Windows lets programs. For a second after it opened, it is given back to the
  window that had it.
- **A pinned window goes to whatever workspace its screen shows**, and stays above other windows, for which Windows has its own flag (written down first, and
  taken back on quitting). It never is on a scratchpad, or it would go with that. Tiled, or sent to a workspace, it is an ordinary one again. `window.pin` does it
  by hand.
- **A workspace with a shortcut for `workspace.toggle` is a scratchpad from the start**, also when a rule fills it first.
- **A rule that makes no sense is a mistake with its line**: nothing to do, `pinned` for a tile, anything for a window that is ignored.

## Checked

20,000 random runs with all of it. On the desktop with windows of its own: each option, windows that take the keyboard 0.1 to 0.6 s after opening, a pinned one over
tiles, on other workspaces and over a scratchpad, pausing, quitting, starting again, a first start with all of them open, and ended by force. 60 runs of `crash-test`.

## Limits

- A program that puts its window where it was last time, a moment after it opened, wins over `size` and `place`.
- One that takes the keyboard later than a second after it opened keeps it.
- A window that is on the wrong workspace because its title came late is not moved: rules look once.
- While paused, pinned windows are not above others.
