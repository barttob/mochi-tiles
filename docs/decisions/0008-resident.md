# 0008: The program that stays

## Decision

- **`start` runs until `quit`**, `--only <program>` for the windows of one program. `quit` returns when every window is back, or says that
  some are not. `restore` asks a running one to quit first, and then does it itself if that did not work.
- **One for each Windows session:** whoever has the pipe (`tiles::pipe_name()`) runs. It knows only `quit` until phase 3.
- **Two threads.** The main one (`resident.rs`) hears, looks and decides. The Mover (`mover.rs`) owns the `WayBack`, so nothing can be moved
  that is not written down. It gets every place each time, takes only the newest, and moves what is not there.
- **What Windows tells is only "look at this again".** Callbacks take notes; all notes that are there together give one arrangement.
- **A window is asked three times at most** for a place, 120 ms apart. Then what its program made of it counts, until the place changes.
- **What the user does counts:**
  - Maximising a tile gives it the whole screen, and restoring takes that back.
  - A tile that is dragged goes back when it is let go, until phase 4 has something better for it. A floating window stays where it is put.
  - A window that is being held is not moved.
- **A program that moves its window out of its tile** is put back twice within 5 seconds of each other; the third time the window floats.
- **A window over a whole screen that was not put there** (a video, a game) is left alone, and while it is in front so are the others on its
  screen.
- **A window that Windows does not let us move floats.**
- **Screens are looked at half a second after Windows was last heard about them,** and after sleep.

## Checked

Release build, build 26300, two screens at 100%, on six to twelve windows of its own (`--only mochi-tiles`) beside a desk in use. The
other programs' windows were compared before and after each run; none was moved.

| Case | Result |
| --- | --- |
| A window opens | in its place 9 ms or less after it can be seen, 12 times |
| One closes, is minimised, comes back | the others share within 6 ms |
| Maximised, and restored | whole screen, then its tile |
| A real drag by the title | held where it is dragged, back 190 ms after |
| Its program moves it three times | back after 180 to 190 ms, twice, then it floats |
| One hangs | the others go on; it follows when it answers |
| One covers the whole screen | it and those behind it are left alone, until it is smaller |
| `quit` | every window back, 0.16 s |
| `quit` while one hangs | says so after 2.2 s; `restore` brings the rest later |
| Ended by force | tiles back in 10 ms, all in 122 ms |
| Ended with its keeper, then started again | tiles, and `quit` gives the places from before the first run |
| At rest for 10 s | no processor time; 2 MB, and 1.5 MB for the keeper |

## Limits

- **Tiles can be smaller than their windows.** With nine and more on one screen the test windows overlapped. Sitting in the middle of a
  tile is the next thing for that (ROADMAP).
- A window that goes to another virtual desktop is forgotten and gets a new tile when it is back.
- A window whose title comes late is tiled when it has one.
- Not tried: programs run as administrator, real games and videos, screens coming and going, sleep, screens with different scales, and a
  day of use on all programs.
- Mochi's Snap still moves windows on its own (`docs/mochi.md`); such a move counts as the program's.

## Turned down

- **One thread for all.** Writing to the disk and waiting for the keeper would hold up what is heard.
- **Moving a tile back while it is dragged.** It would pull the window out of the user's hand.
- **Arranging again on a timer.** Nothing polls.
