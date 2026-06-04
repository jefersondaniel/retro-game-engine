---
id: 0009
title: Wasm Runtime and Transform Foundations
layer: framework
locked_decisions:
  - "Parent scope: should this plan split wasm runtime basics, renderer transform foundations, and example smoke UX into child plans?"
  - "Runtime target scope: should visible behavior remain wasm-first while native, mobile, and libretro preserve compile/API seams?"
  - "Renderer transform scope: should the plan include layer transforms plus sprite-local transform basics while keeping camera policy helper-owned?"
  - "Transform convention: should `Transform2D` use y-down screen/logical coordinates, positive screen-space radians, and `parent * child` composition?"
  - "Sprite transform API: should sprites gain non-uniform scale, rotation, source-pixel origin/pivot, negative-scale flips, and a fixed local transform order?"
  - "Viewport API scope: should `Renderer` store the singleton logical viewport and expose it read-only without runtime viewport resources?"
  - "Canvas/output policy: should wasm keep logical game coordinates with CSS scaling and defer DPR/backing-store oversampling?"
  - "Wasm output-size semantics: should `RequestOutputSize` be presentation/CSS-only around the fixed logical viewport in this slice?"
  - "Browser diagnostics policy: should this slice improve console/panic/reporting behavior without adding a visible shell overlay?"
---

# Wasm Runtime and Transform Foundations

## Context

The wasm MVP can render, load assets, play audio after browser unlock, handle basic keyboard/pointer input, draw TTF HUD text, and batch compatible sprite/glyph quads. The next blocker for practical browser demos is not another peripheral device; it is the missing runtime polish around canvas sizing, focus loss, host effects, diagnostics, and browser smoke commands, plus renderer transform primitives that let games build simple scrolling or platform scenes without a framework-owned camera object.

This plan follows the roadmap recommendation for **Wasm Runtime Basics** in `spec/roadmap.md`, the retained renderer and singleton viewport rules in guide §2 and §3.5, layer/camera/parallax guidance in guide §3.8, host-effect semantics in guide §1, the wasm/audio/input choices from plans `0003` and `0004`, batching constraints from plan `0008`, `spec/patterns/split-large-source-files.md`, `spec/patterns/batch-compatible-2d-quads.md`, and `spec/patterns/platform-neutral-examples.md`. Advisory external references include miniquad commit `5df0c6be6b1b8013c05490312d6ce411d4669e17` for wasm canvas/focus behavior (`js/gl.js:423-434`, `590-596`, `1366-1378`; `src/native/wasm.rs:76-85`, `313-321`, `333-340`), Macroquad commit `44afa9d199b22d1dd58fc3a287977a695b61680e` for camera transform composition (`src/camera.rs:76-105`, `278-292`), Bevy commit `3cc7161f5f133cecb8886351691592bc31dfad6f` for wasm canvas settings and transform examples (`crates/bevy_window/src/window.rs:244-259`, `examples/window/window_settings.rs:24-27`, `examples/2d/pixel_grid_snap.rs:78-128`), and the existing Godot canvas transform reference in `spec/references/godot-rendering.md` §6.

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | Parent scope: should this plan split wasm runtime basics, renderer transform foundations, and example smoke UX into child plans? | Single leaf | Keeps this related wasm/platformer-foundation slice in one implementable plan instead of adding child-plan overhead. |
| 2 | Runtime target scope: should visible behavior remain wasm-first while native, mobile, and libretro preserve compile/API seams? | Wasm visible first | Matches the roadmap's wasm MVP focus while sibling host runners remain honest compile/API seams. |
| 3 | Renderer transform scope: should the plan include layer transforms plus sprite-local transform basics while keeping camera policy helper-owned? | Layer plus sprite transforms | Enables simple scrolling scenes and sprite flips/rotation without adding a public renderer camera object. |
| 4 | Transform convention: should `Transform2D` use y-down screen/logical coordinates, positive screen-space radians, and `parent * child` composition? | Y-down screen radians | Matches the engine's logical screen space and keeps helper-computed camera transforms predictable for 2D games. |
| 5 | Sprite transform API: should sprites gain non-uniform scale, rotation, source-pixel origin/pivot, negative-scale flips, and a fixed local transform order? | Scale/rotate/origin | Covers common 2D sprite needs without introducing scene graph or camera objects. |
| 6 | Viewport API scope: should `Renderer` store the singleton logical viewport and expose it read-only without runtime viewport resources? | Read-only singleton | Lets game/helper code inspect logical output size while preserving the constitution's non-resource viewport model. |
| 7 | Canvas/output policy: should wasm keep logical game coordinates with CSS scaling and defer DPR/backing-store oversampling? | Superseded by plan `0021` | Plan `0021` keeps logical game coordinates but changes wasm backing-store behavior so it follows observed presentation size changes under a projection fit, while DPR/backing-store oversampling remains deferred. |
| 8 | Wasm output-size semantics: should `RequestOutputSize` be presentation/CSS-only around the fixed logical viewport in this slice? | Superseded by plan `0021` | Plan `0021` keeps the renderer logical viewport fixed but redefines per-host presentation/backing-store semantics; wasm updates desired CSS presentation size and changes the drawing buffer only after observed presentation size changes. |
| 9 | Browser diagnostics policy: should this slice improve console/panic/reporting behavior without adding a visible shell overlay? | Console-first diagnostics | Improves smoke-test debuggability without committing to browser UI or gallery infrastructure yet. |

## Proposed Approach

Implement this as one leaf plan with three coordinated work areas: wasm runtime basics, renderer transform foundations, and platform-neutral smoke coverage. Keep browser behavior host-owned and renderer camera policy helper-owned. DOM, WebGL, WebAudio, JavaScript panic hooks, canvas CSS/backing-store details, and browser event listeners stay inside `engine-wasm` or the shared `examples/wasm/` shell. Game code continues to use `engine::run!`, `GameConfig`, `FrameContext`, `ctx.input`, `ctx.renderer`, `ctx.audio`, `ctx.assets`, and `ctx.host_effects` without `cfg` or browser imports.

In `crates/engine-wasm/src/browser.rs`, make canvas setup a small explicit host policy instead of only `canvas(title, size)`. Keep `#engine-canvas` as the shared selector, set the backing store to the normalized logical internal resolution, and keep input mapping resilient to CSS layout changes through cached canvas client-rect state. Refresh the cached rect on resize/visibility/layout-dirty events and on pointer events when needed; do not read `getBoundingClientRect()` unconditionally during every `requestAnimationFrame` sample. Do not introduce DPR-backed resizing or high-DPI oversampling in this leaf; preserve `spec/backlog.md`'s `Viewport and Backing-Store Oversampling` entry.

In `crates/engine-wasm/src/input.rs`, add focus/visibility handling that emits exactly one synthetic release edge for every held portable control/action aggregate and the active primary pointer on the next sampled frame, then clears held state. Trigger that behavior when the canvas loses focus, the document becomes hidden, a pointer is canceled, or browser state otherwise invalidates held input. Keep keyboard handling canvas-scoped and prevent defaults only for mapped controls. Preserve the existing primary-pointer and logical-coordinate contract from plan `0003`.

In `crates/engine-wasm/src/runtime.rs`, add a host-effect application step after rendering. Continue to stop the loop for `RequestQuit`. Apply `SetWindowTitle` to `document.title`. Route `ReportError` to console logging. In this logical-scaling slice, interpret `RequestOutputSize` as a host presentation-size request, not a request to mutate the renderer's singleton logical viewport: coalesce multiple size requests in one frame to the last normalized value, ignore no-op requests, update CSS/presentation sizing and cached input rect state as needed, and keep the canvas backing store and renderer viewport at the internal logical size. A later gated viewport/output-scale plan may add a host-only renderer viewport update path; this leaf must not let renderer projection, input logical coordinates, and `Renderer::viewport()` drift apart. If `RequestGraphicsReset` cannot be simulated in this host yet, report that explicitly through the same diagnostic path instead of silently ignoring it.

In `crates/engine-wasm/src/lib.rs` and runtime startup, install a panic hook and improve startup/frame error logs so smoke-test failures include enough context to distinguish WebGL unavailable, missing canvas/document, failed `requestAnimationFrame`, and game startup/frame errors. Keep diagnostics console-first in this leaf; do not add a visible DOM overlay or shell status panel.

In `crates/engine-wasm/src/loader.rs` and `audio.rs`, improve host-side logging for failed fetch/decode/install/audio-unlock attempts without changing asset-handle semantics. Diagnostics should be transition-based or deduplicated: log once per asset request/install failure, once per audio unlock state transition, and once per unsupported host effect occurrence unless explicitly rate-limited. Preserve plan `0004`'s pre-unlock suppression behavior: playback attempted before unlock must not queue a delayed burst. If unlock remains unavailable or fails, report to console with the action needed by the user.

In `crates/engine-core`, split `crates/engine-core/src/renderer.rs` along existing responsibilities before adding substantial transform logic. Candidate module boundaries are renderer public types/config, atlas/region state, retained item/layer lifecycle, and render extraction. Keep each new non-trivial Rust file oriented with a `//!` module comment. Avoid tiny one-type files; split by responsibility.

Add a small public `Transform2D` value type in `engine-core`, re-exported through the existing renderer/prelude surface. It should support identity, translation, scale, rotation in radians, composition, and applying the transform to points. The transform convention is y-down screen/logical coordinates, positive rotation in screen-space radians, `parent * child` composition meaning apply `child` first and then `parent`, and plain Rust affine data with no backend handles. The renderer API should add `Renderer::set_layer_transform(layer: LayerId, transform: Transform2D) -> anyhow::Result<()>` and store a transform per layer. New layers default to identity. Updating a layer transform must be O(1), must not mark render order dirty, and must not rebuild or resort retained item order because transforms do not affect `(layer.priority, item.z, insertion_order)`; text extraction keeps glyph order internal within each text item.

Store `RendererConfig.viewport` inside `Renderer` and expose a read-only accessor such as `Renderer::viewport() -> ViewportConfig` or equivalent. Do not make viewport a runtime resource, do not add `create_viewport` or `destroy_viewport`, and do not let game code recreate renderer output state directly. In this plan, wasm `RequestOutputSize` is a host presentation-size request around the existing logical viewport; adding a host-only renderer viewport update path is out of scope unless a later gated plan changes the viewport/output-scale contract.

Expand sprite-local transform state enough for common 2D game sprites without introducing a camera or scene graph. Replace or extend uniform `scale: f32` with non-uniform scale, add rotation, and add an origin/pivot in source-pixel local coordinates. The sprite transform order is source-local corner minus origin, then non-uniform scale, then rotation, then translation by `position`, then layer transform. Negative scale values flip around the origin. `SpriteInit` and `SpriteMutation` should share one vocabulary. This prototype may accept direct API shape changes instead of adding compatibility wrappers for early sprite scale fields because there is no shipped external API.

Update render extraction so layer transforms and sprite-local transforms compose before backend submission. Prefer a backend-neutral extracted geometry shape that carries four transformed positions plus UVs/color/texture data, so WebGL/native/mobile/libretro hosts can share the same ordered stream and plan `0008` can still batch contiguous compatible runs. Position, UVs, color, and item id remain vertex/quad payload. Texture identity, filter, pipeline/blend/clip/projection, and any non-vertex transform state remain batch keys only if not baked into vertices. Preserve retained item draw order exactly as `(layer.priority, item.z, insertion_order)`; text extraction may append glyph quads in an internal per-text glyph order within the text item's retained slot.

Keep extraction allocation-bounded on the render hot path. Use `render_quads_into`-style APIs end-to-end with reusable scratch buffers for ordered items, extracted geometry, vertices, and batches. Reserve/grow only on capacity increases, avoid cloning `render_order`, and have text extraction write into the caller's output buffer rather than allocating per-text temporary vectors. Transform math should use compact plain data and avoid heap allocation per item.

Update `crates/engine-gl` to expand the new transformed quad geometry into vertex buffers without reintroducing one-draw-per-item behavior. The transformed path must work on the existing dynamic-vertex fallback: GLSL ES 1.00/WebGL1-compatible shaders, plain float attributes, no instancing, no VAO requirement, no integer vertex attributes, and no WebGL2/GLES3-only API dependency. Tests should prove adjacent sprites sharing one texture/filter still batch when transforms differ because transforms are baked into vertex data. Text extraction should receive layer transforms too; glyph positioning and snapping semantics must remain documented and tested.

Add a neutral example crate such as `examples/platform-scene`. The example should import only `engine::prelude::*`, use one `Game` implementation, and record `[package.metadata.example]` with host flags. Build the scene from committed Kenney assets already under `examples/assets/`. Use separate world and HUD layers. Compute a camera-like world `Transform2D` in game code from player/input state and push it with `ctx.renderer.set_layer_transform(world_layer, transform)`. Keep the HUD layer at identity. Use sprite-local transform fields for at least one visible rotation, non-uniform scale, flip, or pivot/origin behavior.

If the example needs repeated ground, background, or parallax, keep it example-owned and render-only: pre-create sprites or atlas regions and update transforms/positions. Do not add a tilemap helper, collision solver, physics body, scene loader, or level format. Simple bounds or hand-written movement inside the example is acceptable as teaching code, not framework API.

Update `examples/README.md` and `examples/wasm/README.md` with the new smoke target and exact `cargo build`, `wasm-bindgen`, and `python3 -m http.server` commands. Keep manual README maintenance; do not add a generated gallery, metadata parser, progress UI, or per-example wasm shell. Preserve the existing `Docs Gallery and Example Metadata Generator` backlog entry unless implementation deliberately takes ownership of that deferred work. Since diagnostics are console-first, document where expected runtime messages appear.

Update `spec/references/game-engine-guide.md` in the same implementation to document the wasm logical-scaling interpretation of `HostEffect::RequestOutputSize`, implemented `Transform2D`, viewport accessor, sprite transform fields, and extracted-geometry shape. Do not leave the guide saying wasm logical-scaling behavior resizes the backbuffer if implementation keeps the backing store fixed. Update `spec/backlog.md` to preserve `Viewport and Backing-Store Oversampling`, narrow `Advanced 2D Renderer Features` only for transform basics actually implemented, and add or update an explicit deferred gameplay/world helpers entry covering physics, collision, tilemap simulation, parallax DSLs, and level formats. Keep gamepad, advanced pointer/touch, native/mobile/libretro runtime, docs gallery, clipping, mesh, palette, bitmap-font, and advanced batching work discoverable.

Out of scope:

- Browser Gamepad API, native gamepad, libretro controller mapping, text input/IME, raw-key bindings, rebinding UI, multi-touch gestures, raw mouse lock, or custom cursor.
- Physics, collision, platformer movement helpers, fixed-tick simulation, deterministic replay/netplay, save states, framework-owned scene stacks, tilemap simulation, parallax DSLs, camera objects, scene graph helpers, or level file formats.
- Runtime viewport resources, multi-viewport rendering, render targets, DPR/high-DPI backing-store oversampling, physical-pixel snapping, or font oversampling.
- Meshes, clipping, blend-mode expansion, palette variants, bitmap fonts, shader/material APIs, or non-contiguous batch reordering.
- A visible loading/error/audio overlay, wasm example gallery, generated README, hosted docs site, screenshot pipeline, progress bar, or per-example wasm shell.
- Native, mobile, or libretro visible runtime implementation beyond preserving compile/API seams.
- Backend-native handles or WebGL/OpenGL/browser types in `engine-core`.

## Child Plans

None. This is a leaf plan.

## Verification

- `cargo fmt --all --check`
- `cargo test -p engine-core`
- `cargo test -p engine-gl`
- `cargo test --workspace`
- `cargo check --workspace`
- `cargo check --target wasm32-unknown-unknown -p engine`
- `cargo check --target wasm32-unknown-unknown -p engine-core`
- `cargo check --target wasm32-unknown-unknown -p engine-wasm`
- `cargo check --target wasm32-unknown-unknown -p platform-scene`
- `cargo check -p platform-scene`
- `cargo check -p platform-scene --features libretro`
- `cargo check -p engine-native`
- `cargo check -p engine-mobile`
- `cargo check -p engine-libretro`
- `cargo check --workspace --features libretro`
- If an Android or iOS Rust target is installed locally, run target-specific mobile compile checks such as `cargo check --target aarch64-linux-android -p engine`, `cargo check --target aarch64-linux-android -p engine-core`, and `cargo check --target aarch64-linux-android -p platform-scene`; otherwise record the environment limitation.
- Unit tests or DOM-independent helper tests cover size normalization, requested output-size normalization, cached client-rect no-op paths, focus-loss input clearing, synthetic release edges after blur/refocus, pointer cancellation release, action aggregation release behavior, host-effect coalescing/no-op handling, and deduplicated diagnostics where practical.
- Unit tests cover `Transform2D` identity, translation, scale, rotation direction in y-down screen space, composition order, point application, layer stale-handle errors, layer transform defaults, sprite local transform mutation, source-pixel origin/pivot behavior, negative-scale flipping, viewport storage/access, and unchanged deterministic draw ordering.
- Extraction tests prove layer and sprite transforms affect sprites and text as expected, HUD layers can stay identity while world layers move, repeated layer transform updates do not rebuild/sort render order, pending/failed resources still emit no drawable geometry, and transformed sprites sharing one texture/filter remain contiguous-batch compatible.
- `engine-gl` tests prove transformed quad vertices are emitted correctly, UV/source rectangles remain correct under rotation/flip/non-uniform scale, color remains vertex data, WebGL1/GLES2 dynamic-vertex fallback constraints are preserved, and batching still coalesces adjacent compatible transformed quads without reordering.
- Stress tests or private counters for repeated unchanged and camera-moving 1k/10k sprite+glyph frames prove bounded allocations after warmup, no full sort on pure transform changes, and no repeated per-text temporary extraction vectors.
- Build the new `platform-scene` example into the shared wasm shell with `wasm-bindgen`, serve the workspace root, and manually verify canvas logical coordinates under CSS scaling, blur/refocus release behavior, console-first diagnostics, audio-unlock expectations if audio is used, world-layer scrolling, HUD identity positioning, sprite local transforms, correct asset loading, WebGL1-compatible transformed rendering, and no browser console errors.
- Source/spec inspection confirms `spec/references/game-engine-guide.md` matches implemented wasm `RequestOutputSize`, `Transform2D`, viewport, sprite transform, and extracted-geometry behavior; `spec/backlog.md` preserves or narrows relevant entries and records deferred gameplay/world helpers; no browser or backend-native handles enter `engine-core`; no public `Camera` API was added; retained item draw order remains `(layer.priority, item.z, insertion_order)` with glyph order internal to text extraction; transforms do not invalidate plan `0008` batching constraints; and examples remain platform-neutral with metadata host flags matching compile/support status.
