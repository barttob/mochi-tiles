# 0036: The tabs are drawn in software, in the program itself

Replaces how 0035 has them drawn. What they do stays.

## Decision

- **`tiles_windows::paint` draws small, still windows in software** (Direct2D's software target, shown with `UpdateLayeredWindow`). The shared painter needs a graphics device, whose driver took 51 to 58 MB on the PC it was
  measured on, for as long as the process lived. A process of its own only hid that.
- **So the tabs are windows of the program itself.** The process for them, and the lines it was told and answered with, are gone. The pill of a mode and the place where a tile lands stay in theirs (0023, 0025): they are
  there for a moment, and move or are glass.
- **What draws is kept while there is any group**, also on a hidden workspace, and gone with the last one.
- **The tabs are solid, not glass**: blur needs the graphics device. The light on them is the same.
- The drawing repeats some of the shared painter, and Mochi's text font is in the program a second time (226 KB), since the shared crate offers neither. Once Mochi Shell's crate can draw a list into memory in software, this file
  can use that.

## Checked

| Memory of its own, MB | before | now |
| --- | --- | --- |
| the program, with a group in sight | 3.5 | 9 to 11 |
| the process that drew | 57 | none |
| the watching process | 1.6 | 1.6 |

It stayed at 11 MB over 800 changes of workspace with a group. At first it grew from 12.3 to 14.5 over 300, when the painter was made anew each time. Tabs by click, wheel, command and as Alt+Tab does, the whole screen, and an end by
force were tried again.

## Limits

- 5 MB stay after the last group is gone.
