# 0034: Where the next window opens can be chosen

## Decision

- **`layout.open next` (Mod+O) lights up the half of the tile used last where the next window will open**, and again the next side: right, below, left, above, then none. Sides without room are left out.
  `layout.open left` and the others choose one at once, and the same one again takes it back.
- One key and no mode: four directions with a modifier would need more keys than are free, and Ctrl+Alt with a letter is AltGr.
- **It is for one window**: the first that gets a tile, whatever screen Windows opens it on. One that floats or that a rule sends to a workspace does not use it up. It looks as the place of a dragged tile does.
- **After 30 seconds it is forgotten**, as also when its tile goes or changes to a layout that has no sides. Something chosen long ago would surprise.
- Nothing moves before the window opens. If it needs more room than the half has, it is put as if nothing had been chosen.
- Dwindle has four sides, scrolling two; master and monocle have none, and say so.
- It is `layout.open` and not `layout.next left`, as Hyprland's `preselect` was called in the plan: `layout.next` changes the layout.

## Checked

In the rules, with 20,000 random runs: whatever is lit is where a window goes. With windows of its own: all sides, off again, pausing, another program opening six windows, of which the first took the place, another layout, and being
forgotten after 30 seconds.

## Limits

- While it is lit, the process that draws it runs (0025), and Mochi's Pop lies under the light if it opens there.
- A program that first opens a small window for its start may use the place up with that, if the window is one that is tiled.
