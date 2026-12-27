# 0040: A tag makes a release

## Decision

- **A tag `v<version>` publishes that version**, built and checked on GitHub: `MochiTilesSetup.exe`, its SHA-256, the licences of what is in it, and the symbol file for crash
  reports. The tag has to be the version in `Cargo.toml`. Mochi Shell publishes at every push to main; here a version is published when somebody says so.
- **What is new is written by hand**, in `docs/releases/v<version>.md`, for people who have not seen the commits.
- **The C runtime is in the program** (`.cargo/config.toml`). Without that it needs `VCRUNTIME140.dll`, which comes with other programs and not with Windows: it ran
  on every PC that builds it and would not have started on a new one. CI looks for it.
- **CI installs and uninstalls it in the real places** at each push: the program's folder, the Start menu, the list of apps, PATH and the start at sign-in.

## To make one

1. Set `version` in `Cargo.toml` and write `docs/releases/v<version>.md`.
2. Push that, and wait until CI is green.
3. `git tag -a v<version> -m "Mochi Tiles <version>"`, then `git push origin v<version>`.

## Limits

- **The program is not signed**, so SmartScreen may warn. A certificate costs money every year.
- The first line of the notes is shown to those who update, so it has to say what is new without the rest ([0042](0042-updates.md)).
