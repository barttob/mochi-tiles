<div align="center">
<img src="assets/icon.svg" alt="" width="112">

# Mochi Tiles

A calm tiling window manager for Windows 11, lit by your wallpaper.<br>
A companion to [Mochi Shell](https://github.com/barttob/mochi). It works without it too.
</div>

> [!NOTE]
> This is the beginning: Mochi Tiles can tile your windows and put them back, but it has no shortcuts yet.
> [ROADMAP.md](ROADMAP.md) says what comes next.

## Try it

You need Windows 11, [Rust](https://rustup.rs) 1.88 or newer and the MSVC build tools.

```powershell
cargo run --release -- plan                                   # where your open windows would go
cargo run --release -- plan --layout master --picture plan.png   # and as a picture
cargo run --release -- start --only notepad                   # tile the windows of one program
cargo run --release -- quit                                   # put every window back
```

Without `--only`, `start` tiles the windows of every program.

| Layout | What it does |
| --- | --- |
| `dwindle` | each window halves the one it opens beside |
| `master` | the first window large at the left, the others stacked at the right |
| `monocle` | every window as large as the screen |

Should a window ever get lost, `mochi-tiles restore` puts back every one that Mochi Tiles has changed.

Its settings are in `%APPDATA%\MochiTiles\tiles.toml` ([docs/config.md](docs/config.md)). Colours, corners and motion are Mochi
Shell's: change them there.

## For developers

Start with [AGENTS.md](AGENTS.md). It is written for people and coding agents alike.

MIT licence. Thanks to [Hyprland](https://hypr.land) for how tiling should feel and to
[GlazeWM](https://github.com/glzr-io/glazewm) for showing that Windows can do it.
