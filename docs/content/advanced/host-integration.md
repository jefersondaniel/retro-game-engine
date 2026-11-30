+++
title = "Project Layout And Custom Hosts"
weight = 130
+++

## One Game, Thin Wrappers

A game made with the engine is one Rust crate. Everything the game does is
in its library; each platform only wraps it:

```text
my-game/
├── Cargo.toml
├── assets/          # images, sounds, fonts, levels
├── web/             # optional: your own index.html, styles and icons for the browser
└── src/
    ├── lib.rs       # your Game type, gameplay, helpers, engine::run!(MyGame)
    └── main.rs      # desktop only: engine::run!(my_game::MyGame)
```

`lib.rs` starts with `use engine::prelude::*;` and contains no
platform-specific code. The `engine::run!` line in it creates the entry
points the browser, Android, iOS, and RetroArch call; `main.rs` gives desktop
its `main` function. The web page, the Android app, and the iOS app are
packaging around that same library, which `cargo rge` (from
[`rge-cli`](https://crates.io/crates/rge-cli)) builds from the game's folder:
`cargo rge web`, `cargo rge apk` and `cargo rge ios`. Its settings live in the
game's `Cargo.toml`, under `[package.metadata.rge]`.

[Portable games](@/advanced/portability.md) lists the habits that keep the
library working everywhere.

## Asset Paths

Your game names files by paths such as `images/player.png`, always with
`/`. The path is relative to the game's **content folder**, and each
platform decides where that is:

| Platform | Content folder |
|---|---|
| Desktop | The folder the game was started in, or the one given with `--content <folder>` (or the `RGE_CONTENT_DIR` environment variable) |
| Browser | The folder of the page, where `cargo rge web` copies the asset folders ([Browser games](@/advanced/web.md)) |
| Android | The game's folder: `cargo rge apk` packs its asset folders into the APK at the same paths |
| iOS | The game's folder: `cargo rge ios` packs its asset folders into the app bundle at the same paths |
| RetroArch | The folder holding the `.rge` file |

Games usually keep their files in `assets/` next to `Cargo.toml` and load
`assets/images/player.png` when run with `cargo run` from the game's folder,
as the [quick start](@/quick-start/_index.md) does. `cargo rge` bundles
`assets/` for the browser, Android and iOS without being told; a game that
loads from other folders lists them:

```toml
[package.metadata.rge]
assets = ["assets", "levels"]
```

A shipped desktop game starts with its content folder as the working folder,
or uses `--content`.

`..` is allowed inside a path (`levels/../images/tile.png`) but cannot
climb out of the assets folder. Absolute paths, URLs, drive letters, and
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

## Writing A Host For A New Platform

Games never need this section. A **host** is the part of the engine that
runs a game on one platform: it opens the window or surface, reads input,
drives frames, plays audio, and reads files. The engine ships hosts for
desktop, browsers, Android, iOS, and libretro. Supporting another platform
means writing a new host crate next to them, using the pieces in
`engine_core::host`; the game's `Game` code stays unchanged.

A host's main jobs, each with a building block in `engine_core::host`:

| Job | Building block |
|---|---|
| Create the game's renderer, audio, and assets | `RuntimeBuilder`: each part is taken once (`take_assets`, `take_renderer`, `take_audio_with_backend`) and stays on the game thread |
| Read files | Answer the asset requests with the platform's file access |
| Saved data | `StorageDriver`: finish its first load before creating the game, `pump` it after every frame, finish it on exit |
| Workers | `Workers::new(WorkerRegistry::for_game::<G>(), executor)`; `thread_workers::<G>()` gives one thread per worker. `pump` before every frame, `shutdown` on exit |
| Requests from the game | Apply each `HostEffect` (quit, fullscreen, window title) or ignore it if the platform cannot |

```rust
let mut runtime = engine_core::host::RuntimeBuilder::new()?;
let mut assets = runtime.take_assets()?;
let mut renderer = runtime.take_renderer(renderer_config)?;
let mut audio = runtime.take_audio_with_backend(audio_config, backend)?;
```

The engine's own hosts are the best reference: the `rge-native`, `rge-wasm`
and `rge-libretro` crates, whose source is on crates.io and in the engine's
[repository](https://github.com/jefersondaniel/retro-game-engine). A new host
is done when a game is seen and heard running on the platform, with input,
file loading, pausing in the background, and graphics resets all checked:
compiling for it does not show any of that.

[Platforms](@/concepts/host-targets.md) describes what games can rely on from
every host.
