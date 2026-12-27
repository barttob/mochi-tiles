# 0009: Commands and their shortcuts

## Decision

- **Every action is a `Command`** (`core/src/command.rs`) with a name, an argument and a default shortcut. The pipe and scripts are to use the
  same names in phase 3.
- **A line in `[keys]` changes one shortcut; the others stay.** In mochi.toml the table replaces them all. Here there are nineteen, and nobody
  should copy them to change one. A user's shortcut takes its keys from the default that had them; two of the user's own on the same
  keys are a mistake with its line.
- **What is done to a window is done to the one in front, and only if it is one of the world's.** Without that, Mod+Q in another
  program's window would close the tile used last. From such a window `window.focus` goes back to the tiles. `window.close` asks the window in
  front itself, so it closes a dialog and not the window behind it.
- **On an empty screen the desktop gets the keyboard**, so that keys do not go on to the window before.
- **Masking and holding as 0006 found** (`app/src/shortcuts.rs`). Only `window.grow` goes on while its keys are held.
- **Growing is on Mod+Plus and Mod+Minus**, 5% of what the window divides with the one beside it. Ctrl would make Ctrl+Alt, which is
  AltGr. The mode for it is on Mod+R (0023).
- **`layout.next` on Mod+M** instead of one key for each layout: Mod+D is a browser's address bar.
- **A shortcut that is taken is named, and the rest work.**
- **`tiles.pause` lets go of everything but itself and `tiles.quit`**, and moves nothing. The world goes on hearing what opens, closes and
  floats elsewhere, so that going on is one arrangement. The windows stay where they are when it begins: putting them back is what
  `tiles.quit` is for, which works while paused too.
- **The shell's Blob says that it is paused**, if the shell runs. The borders show it too (0010).

## Checked

Release build, build 26300, beside a running Mochi Shell, on five tiles and a floating window of its own, with keys sent by `SendInput`.

- Each command with its default shortcut, on the edge of the screens and over it, onto an empty screen and back.
- From the key to all windows in place: 5 to 6 ms, of 8. From the key to the other window in front: 5 ms, of 8.
- Alt+M held counted once; Alt+Plus held went on.
- With a window of another program in front, Mod+Q, F, V, T, Plus and Mod+Shift+L did nothing, and Mod+L went to the tiles.
- Alt, or Alt and Shift, let go before the letter: no menu, and the keyboard layout stayed Polish.
- With Alt+T held by another program: said so, and the others worked. After `quit` the shortcuts were free.
- Settings that change one shortcut and switch one off.
- Paused: the keys were free for others; windows dragged, maximised and moved by their program stayed so; one that opened was left alone.
  Going on, all were tiled within the usual time and the floating one stayed where it had been put. Pause held down counted once.
  `tiles.quit` and an end by force while paused put every window back.

## Limits

- What is said about a taken shortcut goes to the terminal only. Someone who starts it otherwise does not see it.
- In a game in fullscreen the shortcuts are still taken until someone pauses.
- No direction goes to a floating window; `window.focus floating` goes round them.
- The times are for five windows, not for the twenty of the budget.
- Not tried: a person at the keyboard for a day, and another layout than Polish and US.
