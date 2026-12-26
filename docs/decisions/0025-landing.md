# 0025: Showing where a tile lands, and edges between tiles

## Decision

- **While a tile is moved, the place it would get lights up**, in the accent as Snap's zones are, whether it is dragged with `Mod` or by its title. It is where the
  tile really goes: the rules let it go on a copy of the world and say where it ends (`World::landing`). Nothing lit means that it goes back.
- **One window over all screens, in a process of its own**, as for modes (0023). It is told each place by a line on its input, and is gone when the tile is let go.
- **Dragging an edge of a tile by hand resizes the tiles beside it too, while it moves.** Windows moves the edge; the world follows it (`set_edge`) and the others
  with it. Escape brings all of them back. At the edge of the screen there is nothing to share with, and the tile goes back.
- **With Shift held nothing lights up and the tile stays where it belongs**: that is how Mochi's Snap is asked for its zones (0013).

## Checked

On the desktop with windows of its own and a mouse sent by `SendInput`: places in the middle, at the sides and on the other screen; by the title; edges and corners;
Escape; edges of the screen; Shift with Mochi's Snap; snapping to the screen's edge; six drags in a row; ended by force in the middle of one.

| 1,000 movements a second for 4 seconds, 8 windows | Processor time |
| --- | --- |
| moving a tile over the others | 328 ms |
| an edge by hand | 297 ms |

## Limits

- The place lights up 250 ms after the drag began, for the process has to start. A quicker drag shows nothing.
- A program that draws slowly lags behind while its tile is resized, as it does alone.
