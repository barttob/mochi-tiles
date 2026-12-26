# 0038: A picture of all workspaces is part of this program, and finding a window part of the shell's Spread

## Decision

- **`workspace.overview` (Mod+W) shows every workspace of the virtual desktop**, those of all screens, as it would look if it were shown, with live previews of its windows. Arrows, Tab and Enter, a digit, or a click on a
  workspace or a window go there. Escape, a click beside them, or the same shortcut goes back.
- **Here and not in the shell's Spread.** Spread (Win+Tab) lists all windows already, those on hidden workspaces with their names, and finds one by typing. How a workspace is laid out only this program knows, and
  it has to work without the shell. So the two do not do the same: Spread is for a window, this for a workspace.
- **A process of its own shows it**, as a mode's pill (0023): it needs the graphics device, 57 MB while it is on show. It is told the places, no titles, and answers with one line. Windows draws the previews; no program here has the
  pixels.
- It is a picture of the moment it was opened. Any other command closes it, and so does a window that comes to the front.
- A pointer that rests does not choose, or it would undo what the keys did.
- The ground is solid, as Spread's nearly is: windows on glass cannot be told apart.

## Checked

In the rules and with tests of the drawing, the keys and what the two processes tell each other. With windows of its own on two screens: opening (170 to 184 ms), every way to choose and to close, windows hidden with their workspace, and an end
by force while it was open. Keys and clicks were sent to its window; no real mouse was used.

## Limits

- **A window that its hidden workspace has not shown since it was sent there has its old size**, and its preview does not fill its tile.
- Windows out of view (scrolled, behind a tab, minimised) are not in the picture.
- Windows cannot be dragged from one workspace to another in it.
- Once in seven tries a window that was sent to a workspace just after the start stayed where it was. `window.send` is for the window in front, which may have been another one for a moment; it did not happen
  again. The likely cause is mended since (0039).
