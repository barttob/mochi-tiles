# 0042: Updates are signed, looked for when asked, and installed after a click

## Decision

- **`mochi-tiles update` looks for a new version**, `--install` installs it, and the command `tiles.update` asks in a box. `daily = true` under `[updates]` looks once a day and only says so. **It is off by default**, so that without being
  asked Mochi Tiles still goes online for nothing.
- **A process of its own looks, asks and downloads.** The one that tiles starts it and never goes online, waits for nothing and keeps its size.
- **What counts is signed.** Each release has `mochi-tiles-update.txt` (version, address, size, SHA-256, one line of what is new) and `.sig`, an ECDSA P-256 signature. The public half of the key is in the program. Only a newer version is
  offered, only one from this repository's releases, and only a download with that size and checksum is started. So whoever gets into the GitHub account, but not to the key, cannot send anybody a program.
- **The setup program does the rest**, as when it is started by hand (0029): windows back, program replaced, going on if it ran. If installing fails, the old one goes on.
- Only the installed program replaces itself. A copy from somewhere else says where the new one is.
- **The key is not Mochi Shell's.** `mochi-tiles release keygen` makes it in `%USERPROFILE%\.mochi-tiles-release`, encrypted for that Windows user; GitHub has it as the secret `MOCHI_TILES_UPDATE_KEY` of the environment `release`. Without it a tag publishes nothing.

## The key, once

1. `mochi-tiles release keygen` prints the public half, 128 digits. It goes into `PUBLIC_KEY` in `app/src/update.rs`.
2. With a build that has it, `mochi-tiles release copy-key` puts the key on the clipboard, for the secret on GitHub.
3. Keep a copy of the key somewhere safe. **If it is lost, installed copies accept no update any more**, and everybody has to download the next version by hand.

## Turned down

- Installing without asking: windows would move while somebody works.
- Looking daily by default: nothing goes online that nobody asked for (`docs/privacy.md`).

## Checked

With two builds, 0.1.2 and 0.1.3, a key and a server for the test, and windows of its own: by command and by the box, in 2 to 3 seconds, with every tile as before; refused were a changed text, another key, another program, another address and an older version, and
the one that ran went on. Daily looks once, and saying no, no network and an install that fails were tried too.

From GitHub: a build that called itself 0.1.2 replaced itself with the published 0.1.3 in 1.5 seconds, in a folder for the test.

## Limits

- 0.1.2 and older cannot look for updates; the first version that can is installed by hand.
- Nothing is seen while it downloads.
