# 0001: A program of its own, on a copy of Mochi's shared crates

## Decision

- **Mochi Tiles is its own repository and process**, with its own releases, settings and name. A mistake in it cannot take the
  shell down, and it can be used without the shell.
- **Mochi's shared crates are copied in** (`mochi/`) by `scripts/sync-mochi.ps1`, never edited here, with the commit they came from in
  `mochi/REVISION`. The build needs nothing but this folder and crates.io.
- **The look is the shell's, read from the shell's own file.** `look/` reads `[glaze]`, the flavour and the profiles from
  `mochi.toml` and gives the same `Theme`. This program has no settings for its looks.
- **Code and decisions of the shell come along as reading matter** (`reference/`), so that whoever works here, person or coding agent,
  sees how the family does things without another checkout.

## Limits

- A shell newer than this program may have options in `mochi.toml` that the copied parser does not know. Then only the parts about
  looks are read, without profiles. An unknown option inside `[glaze]` itself still costs the look until the next sync; the last one
  that worked stays while the program runs.
- The shell does not tell anyone when it changes profiles. The look follows when the file or a Windows setting changes, or when
  `LookWatch::refresh` is called.
- The program carries code of the shared crates that it does not use. The linker leaves it out: the release build of the foundation is 1.05 MB.
- `look/src/lib.rs`, `docs/design.md`, `assets/make.py` and the sync script are the same in Mochi Files and Mochi Tiles and have to be
  changed in both.

## Turned down

- **A Git dependency on the shell's repository.** Every build would need the network or a filled cache, a push there could break this
  program unnoticed, and the crates take versions from their workspace, so they would be harder to read here.
- **A Git submodule.** It brings the whole shell, and a clone without `--recursive` does not build.
- **Publishing the shared crates.** They change daily and would need stable interfaces.
- **A part of the shell.** It would grow for people who do not want this, and share its crashes.
