+++
title = "Portability Guidance"
weight = 80
+++

## The Portable Core

Portable game code has a narrow shape:

```rust
use engine::prelude::*;

impl Game for MyGame {
    // Declare startup intent and controls.
    // Load through Assets.
    // Render and play audio through FrameContext services.
}
```

The same module must compile without target `cfg` branches. Host-specific
launchers, manifests, HTML, frontend metadata, and deployment scripts wrap that
module rather than fork it.

## Do And Avoid

| Do | Avoid |
|---|---|
| Load virtual asset paths through `Assets` | `std::fs`, browser fetch or libretro VFS in game code |
| Declare `KeyboardBinding`/`ActionBinding` | Reading raw winit/DOM/controller APIs |
| Use logical coordinates and viewport projection | Multiplying positions/font sizes by window size or DPR |
| Push `HostEffect` intent | Importing a host runner to resize/quit/report |
| Keep loader output pure Rust | Putting GL/WebAudio/window handles in `Asset` values |
| Rebuild only game-owned reset state | Reaching into backend GPU resources |

## Threading And Data Boundaries

The game thread is single-threaded. `Renderer` and `Audio` are deliberately not
`Send` or `Sync`, and `frame` contains only synchronous calls. This makes
retained mutation predictable across hosts.

Background logic the game owns runs in [workers](/concepts/background-work/):
isolated actors that exchange serde messages with the game thread, as OS
threads on desktop, Android, iOS, and libretro and as Web Workers in the browser.

Loader work can run on native worker pools, a browser async task, or a
synchronous libretro pump. Therefore loader outputs and dependency data carry
`Send + 'static` (and `Sync` when shared) bounds even if one host currently runs
them synchronously. Backend-native handles never cross this boundary.

## Environment Policies You Must Respect

- Some hosts gate audio, input, storage, or focus behind user interaction and
  lifecycle policy.
- Focus/suspension transitions can release held input and reset elapsed time.
- Directory reads, URL fetches, packaged assets, and frontend VFS access still
  use the same virtual root path strings.
- Physical output scale is host policy; game layout remains logical.
- Framework CPU mirrors make ordinary resources reset-safe;
  `on_graphics_reset` is for extra game-owned state.
- A host can lose its graphics context (for example, a browser reclaiming
  WebGL). Frames keep running while it is lost and nothing is drawn; after the
  restore, `on_graphics_reset` runs and textures reappear over a few frames.
- Host effects are requests, not identical operating-system guarantees.

These differences belong in gameplay policy only when they are observable
portable facts. For example, a game can show “press a button to enable audio”
without importing browser APIs.

## Keep Capability Checks Out Of Game Logic

Runtime availability changes as hosts mature. Do not encode a temporary support
matrix into game state or docs examples. Depend on the stable `Game` contract,
keep host packaging separate, and record environment-specific verification in
release reports. If a game truly needs an optional capability, expose a portable
policy/state seam rather than branching on a target name.

## Packaging Checklist

1. Keep shared logic under one neutral game crate.
2. Import the public facade, not internal framework/host crates.
3. Keep host wrappers thin and free of gameplay state.
4. Keep generated JS/wasm/binaries outside source control.
5. Check every configured host target after API changes.
6. Record API compilation separately from visible, audible, and input runtime evidence.

See [Host Contract](/concepts/host-targets/) for stable responsibilities and
[Host Integration](/advanced/host-integration/) for content roots, source, and
artifact boundaries.

[Android app support](/advanced/android/) covers APK packaging and the
Android lifecycle. [iOS app support](/advanced/ios/) covers app bundles,
signing, and the iOS lifecycle.

[Libretro platform support](/advanced/libretro/) describes its std-host
requirements and ARM build commands. A portable frontend API does not remove
the need for an OS-compatible shared library, filesystem access and threads.
