+++
title = "Future Host Packaging Boundaries"
weight = 70
+++

## Source Layout

A portable game package has one shared library and thin host entry points:

```text
my-game/
├── Cargo.toml
└── src/
    ├── lib.rs    # Game type, gameplay state, engine::run!(MyGame)
    └── main.rs   # native wrapper: engine::run!(my_game::MyGame)
```

`run!` expands according to target/feature. On desktop with the local `native`
feature it calls the native runner. On wasm it exports browser startup. Mobile
targets and the `libretro` feature currently select provisional compile-only
stubs, not complete app/core ABIs. The game type does not implement platform
contracts itself.

## Source Versus Artifact

| Kind | Examples | Source-controlled? |
|---|---|---|
| Shared game source | `src/lib.rs`, helper modules, asset metadata | Yes |
| Thin host source | native launcher, future mobile manifest glue, libretro metadata | Yes |
| Committed content | images, fonts, sounds, level data with compatible licenses | Yes |
| Local generated output | wasm-bindgen JS, `.wasm`, native binaries | No |
| Deployment artifact | optimized gallery wasm/JS, mirrored asset bundle, size report | Built for deployment, not committed |
| Test evidence | screenshots/browser reports | CI/manual artifacts unless a plan explicitly adopts fixtures |

Generated output must never become the canonical game implementation. It can be
recreated from shared source and pinned tools.

## Current Host Shapes

### Native

The package forwards `native = ["engine/native"]` and runs with:

```bash
cargo run -p my-game --features native
```

The wrapper links the shared library so game logic remains in one place.

### Wasm

Cargo builds the library for `wasm32-unknown-unknown`; `wasm-bindgen --target
web` creates ignored JS/wasm glue. A shared HTML shell loads the generated module
and serves assets from the workspace/deployment root. Per-example HTML forks are
unnecessary.

### Mobile And Libretro

The public API and macro selection seams exist, but the stubs do not construct
the game or run frames, and visible/audible runtime packaging is not implemented.
Future plans must add manifests, frontend metadata, lifecycle, input, output,
and audio around the same game crate. They must not earn gallery support badges
from compile success alone.

## Custom Hosts

`HostAdapter`, renderer backends, and audio backends are framework/host-runner
seams rather than ordinary game APIs. Build a custom host only when integrating
a platform runtime; do not expose backend-native handles to game code or loader
outputs.

Follow [Portability Guidance](/advanced/portability/) while authoring shared
code. The [Quick Start](/quick-start/) provides the complete current native/wasm
crate shape.
