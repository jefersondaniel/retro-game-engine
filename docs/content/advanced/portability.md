+++
title = "Portability Guidance"
weight = 50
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
| Load virtual asset paths through `Assets` | `std::fs`, browser fetch, Android assets, or libretro VFS in game code |
| Declare `KeyboardBinding`/`ActionBinding` | Reading raw winit/DOM/controller APIs |
| Use logical coordinates and viewport projection | Multiplying positions/font sizes by window size or DPR |
| Push `HostEffect` intent | Importing a host runner to resize/quit/report |
| Keep loader output pure Rust | Putting GL/WebAudio/window handles in `Asset` values |
| Rebuild only game-owned reset state | Reaching into backend GPU resources |

## Threading And Data Boundaries

The game thread is single-threaded. `Renderer` and `Audio` are deliberately not
`Send` or `Sync`, and `frame` contains only synchronous calls. This makes
retained mutation predictable across hosts.

Loader work can run on native/mobile worker pools, a browser async task, or a
synchronous libretro pump. Therefore loader outputs and dependency data carry
`Send + 'static` (and `Sync` when shared) bounds even if one host currently runs
them synchronously. Backend-native handles never cross this boundary.

## Host Differences You Must Respect

- Browser audio needs a user gesture; pre-unlock play is suppressed.
- Browser focus/visibility transitions release held input and can reset `dt`.
- Native filesystem loading and browser URL fetch still use the same virtual
  root path strings.
- Physical output scale is host policy; game layout remains logical.
- Framework CPU mirrors make ordinary resources reset-safe;
  `on_graphics_reset` is for extra game-owned state. Real browser context-loss
  events are not integrated yet.
- Host effects are requests, not identical operating-system guarantees.

These differences belong in gameplay policy only when they are observable
portable facts. For example, a game can show “press a button to enable audio”
without importing browser APIs.

## Verification Language

Use precise status words:

- **tested**: behavior ran and was observed on the target;
- **checked**: code/API seam compiled or a static invariant passed;
- **not available**: required device/toolchain/runtime was unavailable;
- **deferred**: an approved plan intentionally postponed the surface;
- **not run**: verification was possible but was not performed.

Native and wasm have runnable host implementations today; record actual observed
test evidence per release/environment. Mobile and libretro have compile/API
seams only, so do not turn that into a runtime-support badge.

## Packaging Checklist

1. Keep shared logic under one neutral game crate.
2. Import the public facade, not internal framework/host crates.
3. Keep host wrappers thin and free of gameplay state.
4. Keep generated JS/wasm/binaries outside source control.
5. Check native/wasm and available mobile/libretro targets after API changes.
6. Record compile proof separately from visible/audible runtime proof.

See [Host Targets](/concepts/host-targets/) for today's capability matrix and
[Future Host Packaging](/advanced/future-host-packaging/) for concrete source
and artifact boundaries.
