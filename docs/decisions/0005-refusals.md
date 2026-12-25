# 0005: What 22 programs do with the size they are given

## Decision

- **Windows without a frame to resize them by (`WS_THICKFRAME`) float**, unless a rule says otherwise. `limits::is_resizable` tells.
- **The smallest size is asked of the program** (`WM_GETMINMAXINFO`, `limits::smallest`), at most 50 ms. Every program kept
  exactly to what it answered, so whether a window fits its tile is known before it is moved.
- **The answer is not kept.** Zen says while it starts that it takes one size only, and a moment later that it takes nearly any.
  For the same reason a window whose smallest and largest size are equal does not float for that: a browser would, for good.
- **`plan` says which windows will not fit** ("stays 690×493"). Where they go then is for phase 1.
- **No list of troublemakers yet.** None of these needs a rule.

## Tried

Windows build 26300, screens of 3440×1440 and 1440×2560 at 100%. Each program was opened for this, browsers and VS Code with an empty profile, given
the place (20, 60) with 1100×900 as soon as its window had a title, watched for 4 seconds, then given ten more sizes from 1708×1388 to 200×150, odd ones and
the other screen among them. Sizes are as seen, without invisible borders.

| Program | Made with | Smallest size |
| --- | --- | --- |
| Edge | Chromium | 502×83 |
| Chrome | Chromium | 502×88 |
| Vivaldi | Chromium | 502×401 |
| Zen | Firefox | 502×496; one size only while it starts |
| Visual Studio Code | Electron | 402×271 |
| Windows Terminal | WinUI | 466×96 |
| Console (`conhost`) | Win32 | none met |
| File Explorer | Win32 and WinUI | 147×236 |
| Word | Office | none met |
| Excel | Office | 486×393; opens maximised |
| PowerPoint | Office | 146×113; opens maximised |
| Paint | WinUI | 690×493 |
| Calculator | Store app | 322×502 |
| Media Player | Store app | 502×330 |
| Snipping Tool | WinUI | 502×232 |
| KeePassXC | Qt | 802×532 |
| WinRAR | Win32 | none met |
| IDLE | Tk | none met |
| PowerShell ISE | WPF | none met |
| System Information | Win32 dialog | none met |
| Character Map | Win32 dialog | cannot be resized |
| Remote Desktop Connection | Win32 dialog | cannot be resized |

"None met" is down to 200×150, the smallest size tried. Where a number is smaller than that, it is what the program says.

- **None moved itself back** in the 4 seconds after its first place.
- **None had steps**, terminals included: `SetWindowPos` gives them any size. Only dragging by hand goes by whole letters.
- **Windows were in place 4 to 5 ms after being asked**, as a rule; the slowest took 68 ms (IDLE).
- All 20 that can be resized had the same invisible borders: 7 pixels left, right and below, none above.
- Windows accepted a border colour for all 20. Whether it can be seen on each was not looked at.

## What follows for phase 1

- Half of a 1440 pixel wide screen is 708 pixels: KeePassXC does not fit there, and Paint only just. A quarter of it is too little for most
  programs. Layouts should not go on halving below about 500 pixels.
- Maximised first windows (Excel, PowerPoint) have to be restored before they get their tile (`docs/windows.md`).

## Limits

- Each program was tried once, on one version, with its first window. Splash screens and later windows were not looked at.
- Not tried: programs run as administrator, a second screen with another scale, games, and programs that would have gone online with the
  user's account or are slow to start (Discord, Telegram, Spotify, Steam, Photoshop, Cubase, Visual Studio).
- The largest size is not read: no program had one once it was open.

## Turned down

- **Finding the smallest size by trying.** It moves the window twice and shows it.
- **A built-in list of smallest sizes.** It would be wrong with the next version, and the programs tell.
