# 0023: Modes

## Decision

- **A mode adds keys, and the other shortcuts stay.** `[mode.<name>]` has its keys, which need no modifier; `mode.start <name>` starts it. In
  Hyprland a submap replaces everything; here one can still go to another window while resizing. A key that both have is the mode's.
- **`resize` is there without settings**, on Mod+R: arrows, and H, J, K and L.
- **It ends with Escape, with its own shortcut, or by itself after 5 seconds without a key.** Plain letters are taken from every program meanwhile,
  so nobody is to be left in one unawares. Escape cannot be given to anything else. Pausing, other settings and Mochi's Pop end it too: Pop is typed into.
- **A command may have several keys**, with commas between, in a mode and in `[keys]`.
- **A pill at the bottom of the screen in use shows it while it lasts**, with its keys, in Mochi's look (`view::pill`). Not the Blob, which shows words
  only for a moment, and which is not there without the shell.
- **A process of its own draws the pill** (`overlay.rs`), told by one line on its input and gone when that closes, also when Mochi Tiles is ended by force.
  Drawn in this process, 23 MB stayed after the first mode and 78 after sixteen, where 15 are allowed.

## Checked

On the desktop with windows of its own, keys sent by `SendInput`: starting, resizing, a key held, each way of ending, a mode of one's own, going to the other screen and
back, 15 modes in a row, ended by force. Memory was the same 3.3 MB afterwards. The pill is there 170 ms after the shortcut, 250 ms the first time with a new
program file; the keys count at once.

In 2 of 14 starts of a mode a window of Mochi's (it has the class of all of them, so which one is not known) was in front instead of the test's, and the first key
did nothing. Twelve further tries to see it again, the same way, did not.

## Limits

- Until the mode ends, no program gets its keys.
- The pill has the fonts of `[glaze]`, but not those that a profile of the shell changes.
