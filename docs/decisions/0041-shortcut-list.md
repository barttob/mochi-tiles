# 0041: A shortcut shows the list of shortcuts, without taking the keyboard

## Decision

- **`tiles.shortcuts` (Mod+I) shows every shortcut in use**, in the middle of the screen in use. It is made from the settings, not written by hand: the user's own keys, their modes, and dragging with the mouse are in it, and what is
  switched off is not. A shortcut that another program has is grey and says so.
- **What belongs together is one line**: `Alt+H, J, K, L`, `Alt+1 to 9`. `core/src/sheet.rs` decides that, with a test that no command can be left out.
- **The window in use keeps the keyboard.** So a shortcut pressed while the list is there does what it says, to that window, and the list goes. The picture of workspaces (0038) takes the keyboard, since it is chosen from; a
  list is only read.
- It goes with Escape, the same shortcut, a click anywhere on its screen, any other command, and when another window comes to the front. **Escape is taken from other programs only while it is there**, as with a mode (0023), but it does not
  end by itself: reading takes time.
- **Mod+I**, for information. The shared code has no name for the key with `?`, and Alt+F1 is NVIDIA's.
- A process of its own draws it, as with a mode. If that ends, Escape is given back.
- The panel is solid: words on glass over windows are hard to read. Where there is no room for it, it is drawn smaller as a whole.

## Checked

Drawn dark and light. In tests: nothing cut off or on something else on four screens, down to a small laptop at 150%. With windows of its own and real keys and clicks: every way to close it, that Escape is free again each time, on both screens, changed
settings, pausing, quitting with it open, and an end by force of its process. It shows after 220 to 270 ms.

## Limits

- While it is there the program in use does not get Escape.
- On a small screen, or with very many shortcuts, the words are small; it does not scroll.
