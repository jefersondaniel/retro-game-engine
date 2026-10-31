+++
title = "Host Integration"
weight = 130
+++

## Preserve One Shared Game

A portable game package has one shared library and thin host entry points:

```text
my-game/
├── Cargo.toml
└── src/
    ├── lib.rs    # Game type, helpers, gameplay state, engine::run!(MyGame)
    └── main.rs   # thin executable wrapper
```

The shared module imports `engine::prelude::*` and contains no target-specific
gameplay branches. Host launchers, application manifests, HTML shells, frontend
metadata, and deployment scripts adapt packaging rather than duplicate the game.

## Mount Content Behind Virtual Paths

Game code requests normalized root-relative paths such as `data/config.toml`.
The host decides what root means: a selected directory, URL prefix, packaged
asset store, frontend VFS, or another transport. Absolute paths, URLs, parent
traversal, and platform separators do not belong in game-facing asset requests.

Games with search rules should generate candidate virtual paths in helper code,
but every candidate must remain inside the mounted content root. Custom loaders
request dependencies through `LoadDeps`, never by opening host files directly.

## Source Versus Artifact

| Kind | Examples | Source-controlled? |
|---|---|---|
| Shared game source | `src/lib.rs`, helpers, format parsers | Yes |
| Thin host source | launcher, manifests, shell metadata | Yes |
| Authored content | images, fonts, sounds, levels, metadata | Yes, with appropriate licenses |
| Generated output | wasm glue, binaries, packages, optimized bundles | No; build/deployment artifact |
| Runtime evidence | screenshots, traces, hardware reports | CI/manual artifact unless adopted as a fixture |

Generated output must be reproducible from shared source and pinned tools. It
must never become the canonical game implementation.

## Implementing A Host

A host runner owns the outer event loop, frame timing, input translation,
content transport, graphics context, output presentation, audio output, and
lifecycle. It drives framework load channels and applies `HostEffect` requests.
Backend-native handles remain inside host crates.

Construct framework facades from one one-shot owner builder; never create
independent parts that exchange built-in handles:

```rust
let mut runtime = engine_core::host::RuntimeBuilder::new()?;
let mut assets = runtime.take_assets()?;
let mut renderer = runtime.take_renderer(renderer_config)?;
let mut audio = runtime.take_audio_with_backend(audio_config, backend)?;
```

Each part can be taken once, and both audio-taking methods share the same slot.
Failed part construction leaves that slot available. The facades stay on the
game thread; only load channels and `LoadDependencyRequester` cross to workers.

Saved data goes through `engine_core::host::StorageDriver`. Start it from
`GameConfig::storage_id` and `Game::storage()` (or your host's default backend),
poll `poll_load` until it returns `true` before constructing the game, pass the
`Storage` as `ctx.storage`, call `pump` after every frame, and call
`finish_storage_blocking` on exit where blocking is acceptable. See
[Saving data](/concepts/saving-data/) for the behavior games rely on.

Workers go through `Workers::new(registry, executor)`, with the registry from
`WorkerRegistry::for_game::<G>()` and a `WorkerExecutor` that runs workers where
the host can: `engine_core::host::thread_workers::<G>()` builds one with an OS
thread per worker. Pass it as `ctx.workers`, call `pump` once before every
frame so replies arrive between frames, and call `shutdown` before exit. See
[Background work](/concepts/background-work/).

The game-facing `HostAdapter` seam is internal. A custom host is framework
integration work, not a trait ordinary games implement. Keep the public `Game`
contract unchanged while adapting the environment around it.

## Verify Contract And Environment Separately

First verify that shared game code and loaders obey the portable API. Then verify
each host environment's visible output, audible output, input, content mounting,
suspend/resume, and graphics reset. A compile check proves API compatibility;
runtime evidence proves an integration. Keep those claims separate without
embedding temporary implementation status in the learning curriculum.

See [Host Contract](/concepts/host-targets/) for game-facing invariants and
[Portability Guidance](/advanced/portability/) for source-level rules.

For Android, follow [Run a game on Android](/tutorials/run-on-android/) and
[Android app support](/advanced/android/). The APK's `assets/` directory is the
content root, and the activity owns the screen, touch, and audio.

For iOS, follow [iOS app support](/advanced/ios/). The app bundle is the
content root, and UIKit owns the screen, touch, and audio.

For the implemented libretro host, follow [Create a libretro core](/tutorials/create-a-libretro-core/)
and [Libretro platform support](/advanced/libretro/). Its `.rge` marker selects
the filesystem content root while RetroArch owns presentation and devices.
