# Look, feel and words

What makes something Mochi's. This file is the same in Mochi Files and Mochi Tiles; change it in both. Where it and
Mochi Shell disagree, the shell is right: look at `reference/`, then correct this file.

**The test:** put a screenshot beside Mochi Tune, Pop and the Bar (`reference/docs/screenshots/`). If a stranger can tell
that it is a different program, something is off.

## Principles

1. **Lit, not painted.** Surfaces are almost black (or almost white). Colour is light: the wallpaper's two main colours
   shine in from two corners. Controls use one clear, pale accent of the same hue. There is no second accent.
2. **Shape before outlines.** Round corners and a slightly brighter fill separate things. Borders are off by default.
3. **Quiet until needed.** One thing is highlighted at a time. Nothing blinks, bounces twice, or asks for attention by
   itself.
4. **Nothing waits.** What is asked for shows at once or says that it is coming. A spinner is a failure of design.
5. **Everything has a key.** Whatever the mouse does, the keyboard does too.
6. **Off means off.** What is switched off has no window, thread, timer or hook.

## One theme for everything

Colours, corners, gaps, fonts, text size, border and motion come from `mochi_glaze::Theme`. It is made by `look/`, from
the user's `[glaze]` in Mochi Shell's own `mochi.toml`, the flavour and profiles in use, Windows' dark mode and accent,
and the wallpaper. So a change in Mochi Tune changes this program too, while it runs.

- **Never write a colour in the code.** Take it from `theme.palette`. The one exception is Windows' red under the Close
  button, `#c42b1c`, which the shell has too.
- **Never add a setting for how things look** to this program's own file. The place for it is `[glaze]`, in the shell.
- Without Mochi Shell installed, the defaults apply: the same look, lit by the wallpaper.
- `mochi_look::quick()` gives the theme for a first frame. `LookWatch` brings the wallpaper's colours a moment later and
  every change after that. Call `refresh()` on `WindowEvent::SettingChanged` and when a window comes to the front.

### Palette

| Name | For | With the sample wallpaper, dark |
| --- | --- | --- |
| `surface` | the panel; make it opaque with `.with_alpha(255)` unless it is glass | `#0e1019` |
| `raised` | laid over the surface; choose its strength with `.with_alpha(n)`, below | white |
| `text`, `text_muted` | what matters, and what only helps | white, a readable grey |
| `accent`, `on_accent` | the chosen thing and folders; text on a filled accent | pale blue, near black |
| `focus` | the ring of the keyboard | the accent |
| `warning` | something went wrong or needs care | amber |
| `border` | lines between parts, 1 DIP | white at 18% |

Every text colour has a contrast of at least 4.5 on the surface; the palette sees to it. For a colour from outside, such
as a tag's, use `palette.on_surface(colour)`.

| State | Fill |
| --- | --- |
| Sidebar behind its rows | `raised` at alpha 10 |
| Under the pointer | `raised` at 16 to 18 (28 for the window's own buttons) |
| Chosen, a row | `accent` at 34, with a 3 DIP bar in the accent at its left, half the row tall |
| Chosen, a tile or preview | `accent` at 40, with a 2 DIP ring in `focus` |
| The keyboard is here | a 2 DIP ring in `focus`, 1 DIP inside. A list whose chosen row shows it already needs none |
| Cannot be used | the same place, its text at alpha 90; never removed, so nothing jumps |
| Dragged over a target | the target as chosen; what is dragged follows the pointer, lifted (`mochi_ui::preview::item`) |

### Light

Draw `DrawOp::wash(bounds, radius, theme)` first, under everything else on a panel. It gives nothing when the theme has
none. Large windows are solid with the wash on them; small things that float over the desktop (menus, pop-ups, overlays)
are glass: `Fill::panel(theme, scale)`.

## Type

| Use | Font | Size |
| --- | --- | --- |
| Names of pages, panels and their parts | `Font::heading` (Fredoka) | Title 20, Subtitle 15 |
| Everything else | `theme.font` (Nunito Sans) | Body 13 |
| Details: dates, sizes, headings of columns, footers | `theme.font`, mostly `text_muted` | Caption 11 |
| Icons | `theme.icon_font` (Segoe Fluent Icons), names in `mochi_ui::glyph` | 13 to 18, 28 and more when alone |

Always go through `theme.text_size(…)`: users change the size. **Never use the heading font for numbers that change or
for the user's own words**: its digits differ in width and it lacks many letters. Both fonts are inside the program.

## Sizes, in DIPs

Everything is laid out in DIPs and multiplied by `Monitor::scale()` or `dpi / 96` once, when it is drawn.

| What | Size |
| --- | --- |
| Rows with one line | 32 |
| Rows with two lines | 48, icon 28 |
| Space at the edge of a window's part | 12 (8 in a small panel) |
| Inside a row, before its icon and after its last word | 10 |
| Between an icon and its text | 10 to 12 |
| Sidebar | about 200, and left out of narrow windows |
| Title strip of a window | 32, its three buttons 46 wide each |
| Corners | `theme.radius` (16) for panels, 0.8 of it for rows in small panels, 0.6 in large windows |
| Lines | 1, in `border` |

An `App` window keeps its smallest size (`Window::set_min_size`), and at that size nothing overlaps or is cut off except
long names, which end in "…". A layout test checks it.

## Motion

- Windows runs every animation (`composition::Morph`, `Layer::reveal`, `Layer::conceal`), so an animation costs this program
  nothing per frame. `Motion::MOCHI` is for small panels; `Motion::BLOB`, calmer, for large ones.
- Opening may overshoot a little and settle. Closing never does, and is quicker.
- Pop-ups fade in over 120 ms while sliding a few pixels into place.
- A reaction to a key or click starts in the next frame. Never delay what the user asked for to show an animation.
- With `theme.motion` false (mochi.toml or Windows' own setting) everything is where it ends, at once.

## Keyboard

- Tab goes between parts, arrows within one, Enter opens, Escape closes or goes back one step, typing filters or finds.
- Ctrl+K lists what can be done with the chosen thing, as in Pop. Ctrl+F searches, F2 renames, Ctrl+, opens settings.
- What has the keyboard always shows it. After something is deleted, the keyboard goes to what took its place.
- Text fields: `mochi_ui::edit::Editor` with `Window::text_mouse`. Never edit typed text by hand.
- A surface that took the keyboard gives it back to the window it came from (`toplevel::give_back`).

## Words

Plain, short and calm, in British English ("colour", "minimise"), like a person who knows and does not show off.

- Say what happened and what to do: "This folder is gone", "Windows does not let you look into this folder".
  Never "An error occurred", never an error code alone, never "Oops".
- Buttons say what they do: "Delete 3 files", not "OK". Sentence case, no full stop on buttons and labels.
- No exclamation marks, no emoji, no "please", no "successfully".
- One thing has one name, in the window, the settings, the documents and the code.
- Names of parts are short, soft words (Pop, Flip, Puff, Pocket). A new one needs a reason: ordinary things keep
  ordinary names.

## Icon

`assets/make.py` draws it: the shell's character on something of this program's own, with the shell's three colours
(`#12131c`, `#ffffff`, `#82a5ff`) and line widths. At 24 pixels and less the face has eyes only. Run it with
`uv run assets/make.py`; never edit its output.

## Before showing anything

1. `render` it with sample data, dark and light, at 100, 150 and 200%, and look at the pictures.
2. Try it on the real desktop: with the keyboard alone, with a pale and a dark wallpaper, with animations off.
3. Try it with a long name, an empty list, 100,000 of it, and when it fails.
