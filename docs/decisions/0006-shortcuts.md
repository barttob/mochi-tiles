# 0006: Shortcuts with Alt, by `RegisterHotKey`, with a key that masks them

## Decision

- **Alt is the default modifier, and `RegisterHotKey` is enough.** No change in the shell and no hook.
- **Directions are H, J, K and L by default, not the arrows.** Alt+Left and Alt+Right are Back and Forward in browsers and File Explorer, and
  `RegisterHotKey` takes a shortcut from every program at once. Whoever wants the arrows writes `"window.focus left" = "Mod+Left"`.
- **As soon as a shortcut arrives, an unassigned key is sent** (`0xE8`, down and up; the shell's `keys::vk::MASK`). Without it a program's menu opens, or
  the keyboard layout changes, when the modifiers are let go before the letter.
- **Repeats are told apart here, not by `MOD_NOREPEAT`,** which the masking key breaks. After a press, look at that key every 15 ms
  (`GetAsyncKeyState`) until it is up, and take what arrives before as repeats. A command that is good to repeat, such as
  `window.grow`, may use them. Nothing is looked at while no shortcut is held.
- **No default with Ctrl+Alt and a letter:** AltGr is Ctrl+Alt, and the letter is lost.

This is for phase 1 to build; the experiment's own code is gone.

## Which are taken

Windows build 26300, beside Mochi Shell and the programs of one real desktop (Stream Deck, Steam, Proton VPN, MSI Center and others), 74 keys: letters, digits, F1
to F12, arrows, punctuation and named keys.

| With | Taken | Which |
| --- | --- | --- |
| Alt | 6 | Space (Mochi's Pop), Tab, F4, End, PageUp, PageDown |
| Alt+Shift | 4 | Tab, End, PageUp, PageDown |
| Ctrl+Alt | 2 | Tab, Delete |
| Win | 50 | all but J, Y and some others |
| Win+Shift | 25 | |
| Win+Alt | 26 | |
| Win+Ctrl | 30 | |

**Every letter and digit is free with Alt and with Alt+Shift.** Windows does not say who has a shortcut; End, PageUp and PageDown are not Mochi's.

## What happens when one is pressed

Keys were sent with `SendInput` to a window of the test's own with a menu, beside the shell's running keyboard hook.

| Case | Without the masking key | With it |
| --- | --- | --- |
| Alt+H, H let go first | works | works |
| Alt+H, **Alt let go first** | works, and **the menu opens** | works |
| Alt+Shift+H, H let go first | works | works |
| Alt+Shift+H, **modifiers let go first** | works, and **the keyboard layout changes** | works |
| The same while the focus goes to another window | works; that window gets a lone Alt | works |
| Alt+H held, 8 repeats | arrives once | arrives 8 times |

- With the 15 ms look: a second of holding counted once out of 30, and five quick taps of 30 ms counted five.
- From the press to this program: 0.9 ms, 1.3 at most, of 50.
- AltGr+A and AltGr+Shift+L on a Polish layout still write `ą` and `Ł` while Alt+A and Alt+Shift+L are taken. With Ctrl+Alt+A taken, `ą` was gone.
- On a US layout the right Alt works as the left one.
- Plain letters and Escape can be registered, as modes need (phase 3).
- A shortcut is free again as soon as the program that had it is ended by force.

## Limits

- **Pop loses Alt+1 to Alt+9** to `workspace.show`, which it uses for its first nine rows. To be solved with workspaces (`docs/mochi.md`).
- Held shortcuts with Alt that programs have themselves are gone while this one runs: Alt+F for a menu, Alt+D for a browser's address. Alt
  pressed alone and then a letter still works, so Office's ribbon does.
- The layout changes with Alt+Shift where Windows is set so, which it is unless the user changed it, and there is a second layout.
- Not tried: a person at a real keyboard, programs run as administrator in front (the shell found that keys do not arrive, its 0004), games,
  remote desktops.

## Turned down

- **Win as the modifier.** Two thirds are taken, most by Windows, and the rest would need the shell's hook.
- **The arrows by default.** They are easier to guess, but Back in the browser would stop working on the first day.
- **`MOD_NOREPEAT` without the masking key.** The layout would change under the user's fingers whenever the letter is let go last.
- **Listening to all keys** (raw input) to hear a key let go. This program has no business with them.
