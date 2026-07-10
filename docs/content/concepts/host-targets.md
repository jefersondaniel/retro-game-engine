+++
title = "Host Targets"
weight = 30
+++

## One API, Different Hosts

Game code implements `Game` against `engine::prelude::*`. A host runner supplies
the platform event loop, output surface, input sampling, loading transport,
graphics backend, and audio output. The internal `HostAdapter` seam is not a
game-author trait.

`engine::run!(MyGame)` selects the host at compile time:

- desktop builds use the native runner when the package's `native` feature
  enables `engine/native`;
- `wasm32-unknown-unknown` builds export the browser start function;
- Android/iOS targets select a provisional mobile compile stub;
- the `libretro` feature selects provisional exported stub symbols.

The mobile/libretro branches currently select compile stubs and call
`Game::config()` at most; they do not construct the game, run frames, present
output, or provide a packageable production ABI.

The shared `Game` source must not contain target `cfg` branches or import
`engine-native`, `engine-wasm`, `engine-mobile`, or `engine-libretro`.

## Current Runtime Matrix

| Capability | Native | Wasm | Mobile | Libretro |
|---|---|---|---|---|
| Shared `Game` API compiles | Checked | Checked | Checked when target is installed | Checked seam |
| Visible rendering | Implemented | Implemented | Not implemented | Not implemented |
| Asset transport | Filesystem | Browser fetch | Compile seam | Compile seam |
| Keyboard/pointer | Implemented | Implemented | Not implemented | Not implemented |
| Standard controllers | Implemented | Implemented | Not implemented | Not implemented |
| Audible output | Implemented | Implemented after browser unlock | Not implemented | Not implemented |

“Compiles” means the public contract remains portable. It does not mean a host
has a visible, audible, packaged runtime. Example badges intentionally mark
mobile and libretro unavailable until that proof exists.

## What Hosts Normalize

Hosts translate their own event APIs into immutable `SampledInputs`, map output
coordinates into the renderer's logical viewport, drive the load pump between
frames, and apply `HostEffect` requests. Backend-native handles remain inside
host crates.

The browser additionally owns canvas focus, visibility resets, device-pixel
ratio, and WebAudio gesture unlock. Games still see logical coordinates,
portable buttons, and direct `Audio` calls.

## Thin Packaging

A native launcher can be only:

```rust
engine::run!(my_game::MyGame);
```

The library contains the shared implementation and another `run!` invocation
for library-style exports. Generated wasm-bindgen JavaScript and `.wasm` files
are build/deployment artifacts, not game source.

**Next:** [Input](/concepts/input/) shows the portable control vocabulary.
See [Portability Guidance](/advanced/portability/) for a detailed checklist and
[Future Host Packaging](/advanced/future-host-packaging/) for artifact boundaries.
