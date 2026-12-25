# 0015: Screens that go away and come back

## Decision

- **A screen is known by its monitor's own path** (`tiles_windows::screens::key`: the model and where it is plugged in), not by `\\.\DISPLAY1`, which
  is the name of an output and may be another monitor's after plugging in.
- **When a screen goes, its workspaces go to the main one, hidden, and remember where they belong.** When it comes back so do they, it shows
  what it showed, and floating windows that nobody moved meanwhile are where they were. The same goes for sleep, when all
  screens go and Windows makes one up.
- **What one looks at stays in sight.** The workspace in use is shown on the main screen when its own goes, and goes along when it comes back.
- **A workspace moved to another screen by command stays there.** The user wanted it.
- **Nothing is moved while the screens change**, until Windows has been quiet for 500 ms. For 3 seconds after that, moves count only if the
  user makes them by hand: Windows still puts windows where it thinks they belong.
- **A window that Windows minimised because its screen went is not minimised for the world** (`swept`). Its tile is kept, and it is restored when its
  workspace is shown. Windows 11 does that unless it is switched off in its display settings.
- **The screens are looked at, not only heard of.** The notice comes after windows were already moved.

## Checked

- 20,000 random runs: whatever happened before, taking screens away and giving them back leaves every workspace, window and place as it was,
  and the same workspace in use.
- On the desktop, with a build made for it that was told a screen was gone, windows of its own, and a script that did what Windows does:
  minimise, push over, and tell 200 ms late. With the main screen in use, with the other one in use, and going to its workspace meanwhile.
  Nothing differed afterwards. Ended by force meanwhile, everything was in sight again.
- **Not with a cable.** What Windows does, and in which order, is from its settings and documentation, not from having seen it. The ROADMAP's box stays open until a
  real screen has been unplugged, docked and slept with.

## Limits

- A monitor plugged into another socket is another screen.
- What is away is forgotten when Mochi Tiles ends (ROADMAP: coming back after a restart).
- A window the user minimises in the 3 seconds after its screen went away counts as minimised by Windows.

## Turned down

- **Knowing a screen by its size and place.** Two alike would be mixed up, and a new resolution would be another screen.
- **Asking Windows not to minimise windows.** It is the user's setting.
