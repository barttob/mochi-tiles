# 0010: Border colours

## Decision

- **The window in use has the theme's `accent` as its border, every other window of the world `border`**, floating ones too. Windows draws
  them (`DWMWA_BORDER_COLOR`), so they cost nothing. Its borders are opaque: `border`, which lets the surface show through, is
  mixed with it first.
- **While another program's window or the desktop is in front, no window is in use.** A dialog counts for its window.
- **The colours come from `look/`** and follow `mochi.toml`, Windows' colours and the wallpaper while the program runs. There is no setting
  here (`docs/design.md`).
- **Paused, every window has Windows' own border again**, so that a pause can be seen.
- **Only the border of a window may have been changed, and then only that is undone.** `WayBack::take` is told what is going to be
  changed. A window written down as `border-only` keeps the place its user gave it meanwhile, and when more is to be changed later, what it is
  like then is what it was like. Without this, quitting moved floating windows that nobody had tiled.
- The Mover does the colouring, since it has the `WayBack`.

## Checked

By reading the pixels at the edges of test windows: the accent on the one in use, after Mod+L on the next; none while another program is
in front or while paused; the new colours 0.33 s after `mochi.toml` changed; the last ones when it had a mistake. After `quit` the borders are
Windows' own, and a floating window that was dragged stays where it was put. Going to another window still takes 5 ms; at rest there
is no processor time and 2.6 MB, with the wallpaper read.

## Limits

- The accent is chosen to stand out on Mochi's surface, not on a desktop. With a fixed colour in `[glaze]` it can be darker than the border of
  the others.
- A colour that a program gave its own border is lost (0003). Programs that draw their own frame may show none.
- The border is one pixel or so; Windows offers no other width.
