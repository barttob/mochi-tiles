# 0044: A game gets the keys

## Decision

- **While a game has a whole screen, the shortcuts are let go of**, but for pausing and quitting. As soon as another window is in front they are back.
  Alt+Tab works as ever, so nobody is locked in.
- **Windows says what a game is**: the list that its Game Bar and Game Mode keep (`HKCU\System\GameConfigStore`, the full path of each program), or
  Direct3D's exclusive fullscreen. A video in a browser is neither, and there the shortcuts go on working.
- **It is looked up on a thread of its own** when a window comes to cover a screen, and once more after 5 seconds, since Windows adds a game only when it
  starts for the first time.
- `shortcuts = true` under `[games]` keeps them.

## Checked

With TUNIC in front, which covers its screen without exclusive fullscreen: started beside it, Mochi Tiles had Alt+H for 8 ms and then let go of all but pausing and
quitting. With `shortcuts = true` it kept them. The game stayed in front.

## Turned down

- **Every window that covers a screen.** With a video in fullscreen Alt+2 would do nothing, and nobody would know why.
- **A list of games of our own.** It would never be right.

## Limits

- The list is not documented. A game that is not on it, and has no exclusive fullscreen, keeps the shortcuts taken: Alt+Shift+P frees them.
- A game in a window is a window like any other.
