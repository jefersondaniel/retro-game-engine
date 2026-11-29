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
└── src/
    ├── lib.rs       # your Game type, gameplay, helpers, engine::run!(MyGame)
    └── main.rs      # desktop only: engine::run!(my_game::MyGame)
```

`lib.rs` starts with `use engine::prelude::*;` and contains no
platform-specific code. The `engine::run!` line in it creates the entry
points the browser, Android, iOS, and RetroArch call; `main.rs` gives desktop
its `main` function. The web page, the Android project, and the iOS app are
packaging around that same library, built by the engine's scripts.

[Portable games](@/advanced/portability.md) lists the habits that keep the
library working everywhere.

## Asset Paths

Your game names files by paths such as `images/player.png`, always with
`/`. The path is relative to the game's **content folder**, and each
platform decides where that is:

| Platform | Content folder |
|---|---|
| Desktop | The folder the game was started in, or the one given with `--content <folder>` (or the `RGE_CONTENT_DIR` environment variable) |
| Browser | The web server's root |
| Android | The folder passed to `build_apk.sh --assets`, packed into the APK |
| iOS | The folder packed into the app bundle |
| RetroArch | The folder holding the `.rge` file |

Inside the repository, games usually keep their files in `my-game/assets/`
and load `my-game/assets/images/player.png` when run with `cargo run` from
the repository root, as the [quick start](@/quick-start/_index.md) does. A shipped game
starts with its content folder as the working folder, or uses `--content`.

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

Anyone with the repository and the same tool versions should be able to
rebuild every platform's output.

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

The existing host crates under `crates/` are the best reference. A new host
is done when a game is seen and heard running on the platform, with input,
file loading, pausing in the background, and graphics resets all checked:
compiling for it does not show any of that.

[Platforms](@/concepts/host-targets.md) describes what games can rely on from
every host.
