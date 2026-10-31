+++
title = "Host Contract"
weight = 180
+++

## One Game, Different Environments

Game code implements `Game` against `engine::prelude::*`. A host runner connects
that contract to an environment: it owns frame delivery, output surfaces, input
sampling, content transport, graphics/audio backends, lifecycle events, and
packaging. The internal `HostAdapter` seam is framework infrastructure, not a
game-author trait.

`engine::run!(MyGame)` selects the host entry at compile time. The shared game
module must not contain target `cfg` branches or import host crates. Platform
launchers, manifests, HTML, frontend metadata, and deployment scripts wrap the
same game rather than fork it.

## Supported Hosts

| Host | Packaging | Runtime owner |
|---|---|---|
| Native desktop | Binary with `engine/native` | Desktop window, input and audio devices |
| Android | APK with `engine/native` (`scripts/android/build_apk.sh`) | Android activity, touch, OpenSL ES |
| iOS | App bundle with `engine/native` (`scripts/ios/build_app.sh`) | UIKit app, touch, Core Audio |
| Web (wasm) | WebAssembly and a browser shell | Browser canvas, events and Web Audio |
| Libretro | Shared library with `engine/libretro` | Frontend such as RetroArch |

Native desktop covers Windows, macOS, and Linux;
[Windows support](/advanced/windows/) covers cross-building and testing a
Windows build under Wine. Web games also run in phone browsers, and libretro
cores run in RetroArch on phones. [Android app support](/advanced/android/) and
[iOS app support](/advanced/ios/) cover packaging and each mobile host's
policies.

## What Every Host Must Provide

A conforming host performs the same conceptual sequence:

1. read `Game::config()` and register `Game::loaders()`;
2. construct renderer, assets, audio, and input services;
3. call `Game::new` once;
4. sample devices and settle loading between frames;
5. call `Game::frame` with logical input and elapsed time;
6. present retained output and apply `HostEffect` requests;
7. rebuild backend resources after graphics reset while preserving CPU mirrors.

The transport mechanics can differ without changing game code. A host may fetch
bytes, read a mounted directory, query packaged assets, or use a frontend VFS.
The game still requests normalized virtual paths through `Assets`.

## Stable Game-Facing Invariants

- Positions, clips, pointer coordinates, and viewport dimensions use logical
  game space rather than physical pixels.
- Player controls and actions use portable engine vocabulary rather than raw
  device codes.
- Loader outputs are pure Rust values; backend-native handles stay in the host.
- `Renderer` and `Audio` are synchronous game-thread services and are not
  `Send`/`Sync` gameplay objects.
- Host effects express intent. A title, resize, quit, or error-report request is
  applied according to the host environment.
- Graphics reset does not require ordinary retained resources to be recreated.

## Host Policy Without Platform Branches

Some environments require focus, permission, gesture, suspension, or content
mount policy. A game can react to portable observations, such as a sound not
starting or a pointer being outside logical content, without importing platform
APIs. Product-specific shell UI can explain environment requirements while the
game remains portable.

## Thin Packaging

A desktop-style launcher can be only:

```rust
engine::run!(my_game::MyGame);
```

Library-style hosts export from the same crate. Generated JavaScript, wasm,
native binaries, application packages, and frontend bundles are artifacts, not
alternate game implementations.

**Next:** [Input](/concepts/input/) shows how hosts normalize devices into one
snapshot. [Host Integration](/advanced/host-integration/) covers content roots,
custom hosts, packaging, and verification boundaries in depth.
