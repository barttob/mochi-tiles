# 0035: A group is one tile, and hides its other windows

## Decision

- **A group has one window in the layout**, the one whose tab is shown. When another tab is, that one takes its place in the tree. So no layout knows of groups, and moving, resizing, scrolling and going by direction
  work with them as with any tile.
- **The others are hidden as those of a hidden workspace are** (`World::hidden`), with their marks and their way back. Alt+Tab, the taskbar and `window.urgent` find them, and their tab is shown.
- **Mod+G makes the window in use a group, and what opens while it is in use joins it**; again, and each has a tile of its own. Existing windows join with Mod+Shift+G and a direction, a mode like the one for resizing, or when they
  are dropped on the tabs. `group.next` and `group.previous` are Mod+N and Mod+Shift+N.
- **The last one left needs no tabs**: a group ends when all others have left it.
- A window too large for the tile of the group gets its own. One that floats, is sent elsewhere or is minimised leaves the group.
- **The tabs are 28 DIP above the window**, in a window of their own behind it: whatever covers the window covers them, unlike the other overlays, which are above everything. They never take the keyboard. A click goes to a window, the
  wheel goes through them, a dot marks one that asks for attention.
- (Until 0036) **Another process draws them** (0023, 0025), and only while a group is in sight. It is told places and titles over its input, says on its output what was pressed, and keeps nothing.

## Checked

In the rules, with 20,000 random runs. With windows of its own: joining and leaving, going through the tabs by command, click, wheel and as Alt+Tab does, another workspace, the whole screen, pausing, a
restart, an end by force, another program opening windows into a group. The clicks were sent to the tabs' window; no real mouse was used. The dropping on tabs was tried in the rules only.

## Limits

- (Until 0036) **The process that draws takes 51 to 58 MB** on the PC it was measured on, which is the graphics driver's, and no processor time at rest. With a group in sight that is more than the budget for memory at rest.
- A window that was minimised comes back into a tile of its own.
- Tabs cannot be moved, and have no icons and no button to close.
