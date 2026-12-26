# 0030: Crash reports stay on this PC

## Decision

- **Each process of Mochi Tiles that fails leaves a file** in `%LOCALAPPDATA%\MochiTiles\crashes`: the version, which part it was, Windows' build, the time, the error and where in the
  code it happened. The 20 newest are kept.
- **Nothing is sent.** The next start says once that there is one, in the terminal and by Mochi's Blob; `mochi-tiles crashes` lists them. An error may quote a window's title, and that is
  said there.
- **The report is written before the process ends**, by a panic hook and by the shell's `on_native_crash`. The keeper waits for the end as always, and does not depend on the report.
- **Release builds have a symbol file beside the program** (`mochi_tiles.pdb`, 7 MB, 512 bytes more in the program). `install` does not copy it. With it a backtrace has names and lines; without it
  only the place of the error itself is certain.

## Checked

In a release build, with windows of its own: a panic, a jump to a wrong address and a stack overflow. Each left a report, and the keeper had all six windows back 122 to 124 ms after the process had
ended. Windows' own error reporting held nothing up.

## Limits

- **A process that is ended from outside, or hangs, leaves no report.** A line in `keeper.log` without one means that.
- A native crash gives one address and no backtrace. Reading it needs the symbol file of that very build, so releases will have to keep theirs.
- There is no link that opens an issue, because the project has no public place for issues yet.
