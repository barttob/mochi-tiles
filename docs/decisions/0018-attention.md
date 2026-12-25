# 0018: Windows that ask for attention

## Decision

- **A window is marked, and its workspace by that** (`World::urgent`). What asks is what flashes on the taskbar: the program does it, or Windows when it
  refuses to bring a window to the front.
- **The mark goes when the window has the keyboard, or closes.** Seeing its workspace is not enough, as on the taskbar.
- **The window in front is never marked.**
- **`window.urgent` (Mod+U) goes to the one that asked last**, on a hidden workspace or minimised; again, to the one before.
- **The Blob says once which program asks on which workspace**, if that is hidden and Mochi Tiles is not paused. It names the program, not the
  title, which may be a message. Nothing else shows it until the Bar shows workspaces (ROADMAP, phase 3).
- **Asking never shows a workspace by itself.** Only coming to the front does (0014).

## Checked

- 20,000 random runs: only windows that are open are marked.
- On the desktop with windows of its own: in front, in sight, hidden, minimised on a hidden workspace, three at once, paused, closed. One that
  flashed ten times a second for five seconds took no measurable processor time.

## Limits

- A program that stops flashing by itself leaves its mark until its window is gone to: Windows does not tell that apart from another title.
- One that goes on flashing after its window was in front is marked again when it is left.
- Marks are not kept when Mochi Tiles ends.
