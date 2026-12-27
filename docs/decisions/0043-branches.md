# 0043: Every merge to main is a release

Replaces what [0040](0040-releases.md) says of tags. The same as Mochi Shell (its 0034), so that nobody has to remember two ways.

## Decision

- **Work happens on `dev`; `main` holds what is released.** A push to `main` that passes the checks publishes the next version
  (`.github/workflows/ci.yml`). A push to `dev` publishes a preview and removes the one before.
- **Versions count themselves** (`scripts/version.ps1`): `Cargo.toml` names the series, the tags say what is out. After 0.1.3 comes 0.1.4. A new
  series starts by changing `Cargo.toml`, for example to 0.2.0. CI writes the version into its own copy and commits nothing back.
- **Previews are `0.1.4-preview.<run>`**, before 0.1.4. Whoever runs one is offered the release that follows it. Updates never offer a preview.
- **Commit subjects are the release notes**, the first three also in what `mochi-tiles update` says. One that starts with `Internal: ` is left out.
- **The `release` environment has to allow the branch `main`**, and only that: it holds the key that updates are signed with (0042).

## Limits

- Whoever gets code into `main` can publish an update that installed copies trust.
- When several merges come while a release runs, GitHub keeps only the newest waiting; one release then holds them all.

## Turned down

- **Notes written by hand**, as up to 0.1.3. They read better, but each merge would wait for them.
