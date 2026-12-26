# 0039: What a review found

Three readers went through the code that touches windows, each through a part of it, looking for a sequence of events that ends badly. They found 23 faults, all of which held when checked against the
code. All are mended; this says what changed in how things are done.

## Decision

- **Quitting puts windows back from memory**, not from the file, which may be gone, locked or damaged. The keeper is ended only when all are back.
- **The keeper tries for three seconds to read the file**, and logs when it cannot.
- **A release that does not succeed is tried again**, as showing hidden windows is, and so is what an earlier run left hidden. An arrangement that was wanted before a release does not take its windows again.
- **A request says how long it is good for** (`until <ms> run …`, one second). Who asked is told that nothing came of it when there is no answer, and it must not happen afterwards. `quit` has no such time, so that
  older versions understand it; neither have the shell's requests.
- **A command goes to the window its user was in**, also when that is none of ours: with Pop in front it was the tile used last, which could be another one.
- **`window.focus <id>` fails when Windows refuses.** It said "ok", and the next command acted on whatever was in front. That is the likely cause of the window that stayed where it was (0038).
- **What comes to the front is numbered**, so the news of an earlier one does not count for the one under way.
- Windows are put behind each other only among those that stay on top, or only among those that do not: otherwise Windows changes that.
- A floating window goes along to another screen unless the middle of its title is on it: a few pixels were enough before.

## Checked

Seven of the rules' faults have tests that fail with the code from before. With windows of its own: the state file deleted before quitting, and locked while the program was ended; a window closed on a hidden workspace; thirty times two
quick changes of workspace; a program that hides its window, is ignored meanwhile, and shows it again; windows that stay on top on a scratchpad; the program held up while it was asked to close a window. The first try to mend that last
one was not enough, which only this showed.

## Not tried

Pop in front of a window that is not ours, a release while Explorer is away, Windows' picker after snapping without gaps, a drag to a screen with another scale (in the rules only), and the settings of the mouse changed during a drag.
