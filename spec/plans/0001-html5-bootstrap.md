---
id: 0001
title: Bootstrap HTML5 Engine Slice
layer: framework
locked_decisions:
  - "First implementation slice: visible HTML5 canvas bootstrap"
  - "Native, mobile, and libretro compatibility level: compile seams only"
  - "Initial graphics direction: portable GL-family fallback subset"
  - "Initial crate layout: workspace split"
  - "Wasm HTML5 dependency baseline: wasm-bindgen plus web-sys"
---

# Bootstrap HTML5 Engine Slice

## Context

The repository has the engine contract documented but no Rust workspace yet. This plan creates the first executable slice while preserving the core promise from `spec/constitution.md`: one game-facing `Game` contract, browser support first, and compatibility layers that do not leak platform-specific types into game code. The first visible proof is an HTML5 canvas driven by `requestAnimationFrame`; native, mobile, and libretro are represented as compile seams only in this leaf, not as complete host runners.

This plan is anchored in the guide's `Game` trait, `FrameContext`, `HostAdapter`, and `engine::run!(MyGame)` contract in `spec/references/game-engine-guide.md` §1 and §6; the host-owned frame sequence in guide §1 "Host Runner Services" and Appendix B; the platform-independence rules in `spec/constitution.md` §8; and the Web/GL portability cautions in `spec/references/godot-rendering.md` §12 and `spec/references/macroquad.md` §3.3-§4.

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | First implementation slice: visible HTML5 canvas bootstrap | Visible HTML5 canvas | Gives immediate browser proof while still keeping the public contract portable. |
| 2 | Native, mobile, and libretro compatibility level: compile seams only | Compile seams only | Keeps the first slice small and honest; runtime host behavior is deferred. |
| 3 | Initial graphics direction: portable GL-family fallback subset | Portable GL-family fallback subset | Avoids baking in WebGL2-only assumptions before native/mobile/libretro backend constraints are implemented. |
| 4 | Initial crate layout: workspace split | Workspace split | Keeps framework API and host-runner glue separable from the start. |
| 5 | Wasm HTML5 dependency baseline: wasm-bindgen plus web-sys | `wasm-bindgen` plus `web-sys` | Direct browser bindings are sufficient for the first visible proof as long as browser types stay out of framework APIs. |

## Proposed Approach

Create a Rust workspace with a split topology that avoids host/framework dependency cycles:

- `crates/engine-core` owns the portable framework API: `Game`, `GameConfig`, `FrameContext`, input snapshots, `HostEffect`, placeholder `Assets`/`Renderer`/`Audio`, and internal `HostAdapter`/`GameAdapter`.
- `crates/engine` is the public facade crate. It re-exports `engine_core` and publishes `engine::run!`. The macro dispatches to host crates by crate name so game crates can opt into the host crate they are building for.
- `crates/engine-wasm` depends on `engine-core` and implements the first browser host runner: `#[wasm_bindgen]` entry-compatible macro glue, canvas lookup/creation, `requestAnimationFrame`, portable WebGL context selection, and a clear-color frame.
- `crates/engine-native`, `crates/engine-mobile`, and `crates/engine-libretro` depend on `engine-core` and expose compile-only seams. Native returns an explicit unsupported error; mobile exposes platform entry glue that reports unsupported when called; libretro emits placeholder C-ABI exports only if used, but this plan does not claim a loadable or runnable libretro core.

The first slice intentionally uses placeholder subsystems. `Renderer` only stores a CPU-side clear color mirror and exposes a portable clear-color API used by the wasm host runner. `Assets` and `Audio` are inert placeholders needed to construct `FrameContext`; the real load pipeline and audio backend are future leaf plans. Browser-only types (`web_sys`, `wasm_bindgen`, canvas/context handles) stay inside `engine-wasm`.

The `engine::run!` macro expands by target/feature using host-crate export macros so entry-item requirements stay target-shaped:

- `wasm32` emits a non-generic `#[wasm_bindgen(start)]` function that calls `engine_wasm::run::<Game>()`.
- `feature = "libretro"` emits placeholder `retro_*` C-ABI exports through `engine-libretro`; runtime lifecycle, GL negotiation, audio submission, VFS loading, and synchronous load pump are deferred.
- `target_os = "android" | "ios"` emits mobile placeholder entry glue through `engine-mobile`.
- all other targets emit `fn main() -> anyhow::Result<()>` that calls `engine_native::run::<Game>()`.

The `engine` facade owns target-gated dependencies/re-exports for host crates. Game packages depend on `engine`; they do not need direct dependencies on `engine-wasm`, `engine-native`, `engine-mobile`, or `engine-libretro` for the macro paths.

The portable GL-family subset for this leaf is limited to canvas size, viewport, clear color, and color-buffer clear. The wasm host tries WebGL 2 first and falls back to WebGL 1 for those shared operations; no WebGL2-only APIs are used in framework-facing code.

## Child Plans

None. This is a leaf plan.

## Verification

- `cargo fmt --check`
- `cargo check --workspace`
- `cargo test --workspace`
- `cargo check --target wasm32-unknown-unknown -p engine-wasm`
- `cargo check --target wasm32-unknown-unknown -p clear-color`
- `cargo check --workspace --features libretro`
- `cargo check -p engine-mobile`

Manual wasm smoke verification after a wasm packaging tool is available:

- Build the platform-neutral `clear-color` example into the shared `examples/wasm/` browser shell and confirm the page creates a canvas and clears it to the engine bootstrap color on animation frames.
