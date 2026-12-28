# 0024: Dragging windows by any part of them

## Decision

- **With `Mod` held the left button moves the window under the pointer and the right one resizes it**, as in Hyprland. `[mouse] drag = false` switches it off.
- **A tile that is let go over another one** changes places with it in the middle, and gets the half it is let go at within a quarter of a side. Only
  the dwindle layout has halves. On another screen it is tiled there; anywhere else it goes back. Its own tile stays empty meanwhile. The same goes for a
  tile dragged by its title, unless Windows or Snap has given it another size (0013).
- **Resizing moves the edges nearest to the pointer**, both ways at once. A tile's edge that is the screen's cannot move; then the one opposite does. The edge is
  put where the pointer is (`set_edge`), not moved in steps, so it does not drift where a window cannot get smaller.
- **A low-level mouse hook**, since the press must not reach the program. It hears no keys. Hearing Alt first, to have the hook only while it is down, would need
  a keyboard hook, which `docs/mochi.md` rules out.
- **No hook while it is of no use**: switched off, paused, and beside a game or video that covers a screen.
- **A click without a movement is sent on**, for Alt and a click means something in many programs, such as a second cursor in VS Code. It arrives when the
  button is let go.
- **Only presses with exactly `Mod` on a window of ours are taken.** Everything else goes on at once.
- **The Mover moves**, as ever, so nothing is moved that is not written down.

## Checked

On the desktop with windows of its own and a mouse sent by `SendInput`: swapping, halves, the other screen, floating windows, resizing both, by the title, another `mod`,
pausing, switching off, quitting and ending by force in the middle of a drag. 20,000 random runs of the rules.

| 1,000 movements a second for 4 seconds, 8 windows | Processor time |
| --- | --- |
| without a drag | 16 ms |
| moving a tile | 312 ms |
| resizing | 125 ms |

**While a window is dragged only the drag is looked at.** The virtual desktops are read again only when Windows says that they changed, and the Bar, the
saved arrangement and `watch` are told at the end. With 12 windows and 220 movements a second that takes 9 to 18% less processor time, and 52 to 57% less
while something watches. Most of what is left is Windows moving the windows and calling the hooks.

A click with Alt arrives in 3 to 8 ms, as without Mochi Tiles. **The first version took 300 to 600**: `SendInput` from inside the hook waits for the hook itself. What
the hook sends goes through its thread's message loop now.

## Limits

- What a program does with Alt and a drag is lost on tiled windows, such as picking a colour while painting.
- No arrow is shown for resizing.
- Not tried: a person at a real mouse, swapped buttons, a touchpad, games in a window, programs that run as administrator in front.
- Windows drops a hook that is too slow without saying so. This one does next to nothing, and starts anew with every pause.
