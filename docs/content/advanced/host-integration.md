+++
title = "Your game's files and folders"
weight = 130
+++

## One Game, Thin Wrappers

Open the [Quick Start project](@/quick-start/_index.md#1-create-your-game).
Follow a picture from its source folder into a build. You'll be able to
tell whether a missing picture came from the launcher, the packaging
settings or the path in your game.

```text
my-game/
├── Cargo.toml
├── assets/          # images, sounds, fonts, levels
├── web/             # optional: your own index.html, styles and icons for the browser
└── src/
    ├── lib.rs       # your Game type, gameplay, helpers, engine::run!(Course)
    └── main.rs      # the program desktop and iOS run: engine::run!(my_game::Course)
```

### Which file starts the game?

The browser, Android and libretro load a compiled library. The last
line of the Quick Start's `src/lib.rs` gives them entry points for
the public game type `Course`. Leave that line in place when you add a
desktop launcher.

Desktop and iOS start an executable. This is the entire `src/main.rs`
for the Quick Start.

<!-- BEGIN COMPILED: layout-launcher -->

```rust
engine::run!(my_game::Course);
```
<!-- END COMPILED: layout-launcher -->

Cargo turns the package name `my-game` into `my_game` in Rust by default.
If you renamed the package, check that name first when the launcher
can't find the library. If you changed the game type, update both
macro calls and keep the type public.

### Which form does Cargo build?

Keep these sections from the [full manifest](@/quick-start/_index.md#1-create-your-game)
in `Cargo.toml`. Edit existing sections in place. The dependency is called
`engine` there.

```toml
[features]
native = ["engine/native"]
libretro = ["engine/libretro"]

[lib]
crate-type = ["cdylib", "rlib"]
```

The `rlib` lets the launcher link the game as a Rust library. The
`cdylib` gives an outside host a library to load. Features select the
host code for a particular build.

| Build | What Cargo needs |
| --- | --- |
| `cargo run --features native` | Desktop launcher and Rust library |
| `cargo rge ios` | Launcher and Rust library with `native` |
| `cargo rge apk` | Loadable library with `native` |
| `cargo rge web` | WebAssembly library, selected by the target |
| `cargo build --features libretro --lib` | Loadable library with `libretro` |

Keep the host features separate. For instance, making `native` a
default feature would also ask Cargo for it on a normal core build.
See [the command reference](@/advanced/cli.md) for output paths.

## Asset Paths

Your game names files by paths such as `assets/characters/beige_idle.png`, always with
`/`. The path is relative to the game's **content folder**, and each
platform decides where that is:

| Platform | Content folder |
|---|---|
| Desktop | The folder the game was started in, or the one given with `--content <folder>` (or the `RGE_CONTENT_DIR` environment variable) |
| Browser | The folder of the page, where `cargo rge web` copies the asset folders ([Browser games](@/advanced/web.md)) |
| Android | The APK's internal `assets/` folder |
| iOS | The app bundle, beside the executable |
| Libretro | The folder holding the `.rge` file for a content launch |
| PlayStation Vita (experimental) | The package, or a folder on the memory card that the game names ([PlayStation Vita](@/advanced/playstation-vita.md#files-the-player-copies)) |

Games usually keep their files in `assets/` next to `Cargo.toml`.
The [Quick Start](@/quick-start/_index.md) loads
`assets/characters/beige_idle.png` from the game's folder. `cargo rge` bundles
`assets/` for the browser, Android and iOS without being told; a game that
loads from other folders lists them in its `Cargo.toml`.

```toml
[package.metadata.rge]
assets = ["assets", "levels"]
```

Create both folders before building. The list replaces automatic
discovery. If you leave out `assets`, the game can still read the
picture from your working folder on desktop, but it won't travel with
the package.

### Check one file in the build

1. Run `cargo rge web` with the [browser tools](@/advanced/web.md)
   installed. Find the exported `asset-index.txt`. Look for the exact
   spelling of `assets/characters/beige_idle.png` after the byte count.
2. Open the exported `assets/characters/` folder and compare the file
   with your original. A missing index entry and a missing file point
   to the choice of folders. If both are present, compare the path in
   the game and check the [load error](@/concepts/assets-loading.md).
3. If you also build an APK, its ZIP listing should say
   `assets/assets/characters/beige_idle.png`. Android supplies the
   first `assets/`. Keep just one in the game.

### Move the content together

If you move both folders under `content/`, replace the metadata section
above with this one. Use `app-dir` only if you also have a separate
`interface/` folder beside `Cargo.toml` for files such as a menu font.

```toml
[package.metadata.rge]
content-root = "content"
assets = ["assets", "levels"]
app-dir = "interface"
```

The packager resolves `content-root` and `app-dir` from the manifest
folder. Only the entries in `assets` start at the content root.
`interface/menu.ttf` becomes `app://menu.ttf`. The packager reserves
`app/` for these files. Libretro and Vita have no `app://` source. Keep
files they need in the ordinary content folders.

The desktop launcher doesn't read those packaging settings. From the
game folder, give it the same roots explicitly.

```sh
cargo run --features native -- --content content --app-dir interface
```

Everything after the standalone `--` goes to the program.
When shipping the executable, include those folders and arrange for
the launcher to find them. See [file roots](@/concepts/asset-paths.md)
for the defaults.

`..` is allowed inside a path (`levels/../images/tile.png`) but cannot
climb above the content root. Absolute paths, URLs, drive letters, and
backslashes are rejected, because they would only work on one machine.
Files the player supplies use the `user://` prefix instead
([Data-driven games](@/advanced/content-driven-games.md#levels-players-add)).

## What To Commit

| Kind | Examples | Commit it? |
|---|---|---|
| Game source | `src/lib.rs`, `src/main.rs`, your loaders | Yes |
| Packaging settings | `Cargo.toml`, app names and icons, the web page template | Yes |
| Assets | Images, fonts, sounds, levels | Yes, with their licenses |
| Build output | `target/`, `.wasm` and generated JavaScript, APKs, `.app` bundles, `.so`/`.dll` cores | No: rebuild it from source |
| Test output | Screenshots, logs, recordings | No, unless a test compares against it |

Anyone with your game's source and the same tool versions should be able to
rebuild every platform's output. Commit `Cargo.lock` too: it fixes the
versions of the engine and every other dependency, including the
`wasm-bindgen` version the browser build needs.

## The Engine's Host Types

A **host** is the part of the engine that runs a game on one platform: it
opens the window, reads input, drives frames, plays audio, and reads files.
The engine ships hosts for desktop, browsers, Android, iOS, and libretro, and
games never deal with them: `engine::run!` picks the right one. The
[Reference](@/reference/_index.md) still lists host-only types, such as
those in `engine::host`, because the engine exports them for its own hosts.
Supporting a new platform means writing a new host as part of the engine,
which its
[contributor guide](https://github.com/jefersondaniel/retro-game-engine/blob/main/CONTRIBUTING.md#writing-a-host-for-a-new-platform)
covers. [Platforms](@/concepts/host-targets.md) describes what games can
rely on from every host.
