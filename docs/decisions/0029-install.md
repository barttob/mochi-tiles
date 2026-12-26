# 0029: Installing for one user

## Decision

- **The program installs itself**, as Mochi Shell does: `mochi-tiles install`, or a copy named `MochiTilesSetup.exe` started with a double click, which asks first.
- **For one user, without administrator rights**: `%LOCALAPPDATA%\Programs\MochiTiles`, a shortcut in the Start menu that runs `start`, an entry in Windows' list of apps,
  the program's folder at the end of the account's PATH, and, if wanted, a start at sign-in. Uninstalling removes exactly these.
- **Every window is back before anything is replaced or removed.** One that does not come back, because its program hangs, stops both, and nothing has changed. An update
  starts the new version if the old one ran.
- **PATH is read and written as it is**, `%USERPROFILE%` and the like unresolved, and not at all when it is no text.
- **Settings stay when uninstalling**, unless `--everything` or the answer in the box says otherwise.
- **The installed program is started by its shortcut.** Started directly it would keep the output of `install` open, and whoever reads that would wait for as long as it runs.
- **Where there is no terminal, a box says what went wrong**: `start` from the Start menu or at sign-in, for example with a mistake in `tiles.toml`.
- **`--in <folder>` has everything in that folder** and in a registry key of its own (`Software\MochiTilesTest`), to try it out.

## Checked

With `--in` and folders of its own for settings: installing; an update while it runs, which put the windows back, took over and tiled them again in 0.9 s; uninstalling by the installed program
itself; PATH unchanged afterwards; a program that hangs; each box and its answers. The user's own registry, Start menu and settings were compared before and after: nothing changed.

## Limits

- **Not tried: signing in with it switched on.** CI tries the real places on another account since 0040.
- The boxes are Windows' own, not in Mochi's look.
- The setup program is not signed, so SmartScreen may warn.
- Updates have to be fetched by hand. Signed ones, and reports of crashes, are to come (ROADMAP).
