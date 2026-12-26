# 0028: The keyboard and the pointer follow each other

## Decision

- **Both are off by default.** `[mouse] focus` gives the keyboard to the window that the pointer comes to, `[mouse] follow` has the pointer go along when a command goes to
  another window. Neither needs the other.
- **Only a pointer that crosses from one window to another counts.** The hook looks at what is under it now and at what is now where it was a moment ago. When windows
  move under a pointer that lies still, or a shortcut goes elsewhere, a nudge of the mouse changes nothing.
- **It has to stay there for 40 ms**, so that windows on the way are left out.
- **Nothing happens with a button held, a menu open, or while Pop, Start and the like have the keyboard**, nor over what is under a scratchpad, which would go.
- **A tile that gets the keyboard so goes right behind the floating windows** (`state::put_behind`). Windows puts whatever gets it above everything, and a floating window
  would vanish as soon as the pointer leaves it. A click still brings a tile above them.
- **The pointer goes to the middle of the window**, unless it is in it already, or to the middle of an empty screen. Not after resizing or another layout, where
  the window in use stays the same, and not when the shell asks for a window: then somebody has just clicked.
- **Windows' own setting for this is not used** (`SPI_SETACTIVEWINDOWTRACKING`). It is for every window, and would have to be put back after a crash.

## Checked

On the desktop with windows of its own: from tile to tile, crossing quickly, a nudge after a shortcut, a floating window over a tile, a button held, a window's menu, Pop, a scratchpad,
each command that goes somewhere, an empty screen, both at once, and all off, when there is no hook. 1,000 movements a second for 4 seconds: 62 ms of processor time.

## Limits

- Menus that programs draw themselves, as browsers and newer apps do, are not known to Windows. They close when the pointer leaves them over another window.
- Only windows that Mochi Tiles arranges get the keyboard so.
