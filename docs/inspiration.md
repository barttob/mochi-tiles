# What others do well

Read on 2026-12-25.

## Licences come first

| Project | Licence | What that means here |
| --- | --- | --- |
| [Hyprland](https://github.com/hyprwm/Hyprland) | BSD-3-Clause | Code may be used with its copyright line and licence in `THIRD-PARTY-NOTICES.md`. It is C++ for Wayland, so in practice: behaviour, not code. [Its wiki](https://wiki.hypr.land) describes that well |
| [GlazeWM](https://github.com/glzr-io/glazewm) | GPL-3.0 | **Ideas only. Do not copy or translate its code**, or this program would have to be GPL too. Do not paste its files into a coding agent as a model to follow. Read its README, its sample settings and its issues, which are a list of what goes wrong on Windows |

## From Hyprland: how it should feel

| Hyprland | Here | Phase |
| --- | --- | --- |
| Dwindle: each window halves the one in use; the split follows the shape of its area | done. One difference: after the first resize by hand, splits keep their way (`preserve_split`), so nothing turns over by surprise | 0 |
| `togglesplit`, `swapsplit`, `preselect`, `splitratio`, `movetoroot` | `layout.turn` (done in the rules), `layout.swap`, `layout.open left` (done), `window.grow`, later the rest | 1, 5 |
| Master: `mfact` 0.55, new windows on the stack, orientation, centred master | done, all but the first as options | 5 |
| Monocle | done in the rules | 1 |
| Scrolling: columns on an endless strip | a layout of its own; the best one for very wide screens | 5 |
| Workspaces by number or name, made when gone to, gone when left empty | the same | 2 |
| A workspace belongs to a screen; going to one shown elsewhere moves the focus there | the same | 2 |
| Special workspace: a scratchpad that drops in over the others | `workspace.toggle notes` | 4 |
| Groups: several windows in one tile, with tabs | done, with tabs drawn in Mochi's look | 6 |
| Submaps: another set of shortcuts until Escape | modes, shown in an overlay; the other shortcuts stay | 3 |
| Window rules: float, workspace, size, centred, without focus, pinned | `[[rule]]`, growing | 1 to 4 |
| Workspace rules: gaps, layout, screen | `[workspace.<name>]` | 2 |
| Animations: windows slide and pop in, workspaces slide | with Mochi's springs, where Windows lets them be good; see `docs/windows.md` | 6 |
| Gaps inside and outside, borders with the colour of the one in use | gaps done; borders are Windows' own, coloured | 0, 1 |
| Super and the mouse: drag to move, right-drag to resize, anywhere in a window | Alt and the mouse | 4 |
| `hyprctl`: every command and all state from a terminal, as JSON; a stream of events | `mochi-tiles run`, `state --json`, `watch` | 3 |
| Pseudo-tiling: a window keeps its size within its tile | for programs that refuse sizes this comes by itself | 1 |

What Windows cannot give: blur behind other programs' windows, rounded corners of any radius, shadows of one's own, a window drawn anywhere
but by its program. Do not try to force these.

## From GlazeWM: how Windows has to be handled

| Idea | Phase |
| --- | --- |
| Hidden workspaces by cloaking, with `SW_HIDE` where that fails | 0, done |
| A process that watches and puts windows back when the manager dies | 0 |
| Rules by program, class and title, with a list of known troublemakers in the default settings | 1 |
| Focus, move and resize by direction with Alt and hjkl (or arrows, if wanted); Alt+Shift moves | 1 |
| A pause that lets go of everything, shortcuts included, until pressed again | 1 |
| Workspaces bound to a screen, kept when empty if wanted | 2 |
| Modes for shortcuts, such as one for resizing | 3 |
| Border colours for the window in use and the others | 1 |
| The pointer goes along when the focus changes screens, if wanted | 4 |

## What to do better

- **Useful at once.** Good defaults without a settings file: layouts by themselves, borders and gaps from the user's theme.
  GlazeWM asks its users to choose the direction of each split by hand; dwindle does it for them.
- **Safe to try.** `plan` shows what would happen before anything does. Everything goes back on quitting.
- **One with the desktop.** Workspaces on the Bar, modes in the Blob, commands in Pop, the look from `[glaze]`.
- **Shortcuts that cannot get stuck**, since there is no keyboard hook.
- **It says why.** `mochi-tiles why` tells for each open window which rule decided, and what refused.

## What not to build

- A bar, a launcher, a wallpaper program: Mochi Shell is all of that.
- A settings language with programs in it (Hyprland uses Lua). Commands over the pipe do for scripts.
- Title bars taken away from other programs' windows: too many break.
