---
id: 0008
title: Batch Compatible OpenGL-Family 2D Quads
layer: framework
locked_decisions:
  - "Runtime target scope: should this plan deliver visible batching in wasm first while native, mobile, and libretro preserve compile/API seams?"
  - "Batch ownership and location: should ordered quad extraction stay in the framework while reusable pure-Rust OpenGL-family batch planning lives in a new internal `crates/engine-gl` crate?"
  - "Ordering policy: should batching coalesce only contiguous compatible runs and preserve retained draw order?"
  - "OpenGL capability policy: should the shared batch model support a WebGL1/GLES2 dynamic-vertex fallback plus optional WebGL2/GLES3 paths selected through host-reported capabilities?"
  - "Public API scope: should batching expose read-only render statistics while keeping batching controls internal?"
  - "CPU extraction scope: should this plan include image upload snapshots, final glyph atlas snapshots, and text layout/extraction caching before backend submission work?"
---

# Batch Compatible OpenGL-Family 2D Quads

## Context

Plans `0005`, `0006`, and `0007` converged sprites, atlas regions, and TTF glyphs onto backend-neutral `RenderQuad`s. That gave the renderer the right shape for shared 2D submission, but the wasm host runner still uploads and draws one quad at a time. Ordinary HUD text can expand into many glyph quads that usually share one glyph atlas page, filter, shader, blend state, and projection; atlas-backed sprites have the same avoidable draw-call pattern when consecutive sprites share a source image.

This plan is an intentional roadmap detour before the recommended wasm gamepad slice in `spec/roadmap.md`: text and sprite rendering are already visible in the wasm MVP, and the current per-quad submission path can make the text/HUD examples misleading as performance references. The plan keeps the MVP wasm-visible while preserving the constitution's single `Game` contract and four-host compile/API seams.

The design is anchored in the retained renderer and deterministic ordering priorities in `spec/references/game-engine-guide.md` guide §2, internal renderer optimization in guide §3.2, atlas behavior in guide §3.3, draw-order rules in guide §3.8, text/glyph atlas behavior in guide §3.10, the Godot canvas batching reference in `spec/references/godot-rendering.md` §6 and §8, the Macroquad 2D batching reference in `spec/references/macroquad.md` §6, `spec/patterns/batch-compatible-2d-quads.md`, and `spec/patterns/split-large-source-files.md`.

This is a parent plan. It is done only when its child leaf plans are approved and implemented. The parent establishes the cross-cutting batching contract; implementation happens in the children.

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | Runtime target scope: should this plan deliver visible batching in wasm first while native, mobile, and libretro preserve compile/API seams? | Wasm visible first | Keeps the MVP focused while sibling hosts preserve API/compile honesty until their OpenGL runners are implemented. |
| 2 | Batch ownership and location: should ordered quad extraction stay in the framework while reusable pure-Rust OpenGL-family batch planning lives in a new internal `crates/engine-gl` crate? | Core extraction plus `engine-gl` | Keeps retained ordering in the framework and avoids a wasm-only batching island before native/mobile/libretro reuse. |
| 3 | Ordering policy: should batching coalesce only contiguous compatible runs and preserve retained draw order? | Contiguous only | Preserves the constitution's deterministic retained draw order without a reordering amendment. |
| 4 | OpenGL capability policy: should the shared batch model support a WebGL1/GLES2 dynamic-vertex fallback plus optional WebGL2/GLES3 paths selected through host-reported capabilities? | Capability-based fallback plus optional advanced paths | Supports older web/mobile/libretro GL targets while leaving room for newer OpenGL-family hosts to select better paths. |
| 5 | Public API scope: should batching expose read-only render statistics while keeping batching controls internal? | Expose read-only stats only | Gives examples/tests visibility into batching behavior without letting games steer backend batching policy. |
| 6 | CPU extraction scope: should this plan include image upload snapshots, final glyph atlas snapshots, and text layout/extraction caching before backend submission work? | Snapshots plus caches | Prevents CPU extraction clones, layout churn, and repeated sorting from erasing backend batching wins. |

## Proposed Approach

Keep the retained renderer item APIs unchanged: `create_sprite`, `update_sprite`, `create_text`, `update_text`, layer APIs, atlas APIs, `TextOptions`, and `Renderer::render_quads()` remain the game-facing and host-facing vocabulary for this slice. Batching is an internal optimization, matching guide §3.2 and `spec/patterns/batch-compatible-2d-quads.md`.

Split the implementation into four leaf plans:

- [`0008.01-core-quad-extraction-caching.md`](0008.01-core-quad-extraction-caching.md) — remove hot-path core extraction costs that would erase batching wins: per-sprite image pixel clones, per-glyph intermediate atlas snapshots, and repeated text layout/extraction allocation for unchanged text.
- [`0008.02-opengl-quad-batch-model.md`](0008.02-opengl-quad-batch-model.md) — define and test a reusable OpenGL-family batch model: batch keys, capability selection, vertex formats, chunking policies, buffer upload policies, and texture/sampler cache rules without browser-specific APIs.
- [`0008.03-wasm-opengl-integration.md`](0008.03-wasm-opengl-integration.md) — integrate the OpenGL-family model into the current wasm host runner through `WebGlRenderingContext`, replacing the per-quad upload/draw loop while keeping wasm the only visible runtime target in this parent plan.
- [`0008.04-render-batching-statistics.md`](0008.04-render-batching-statistics.md) — expose read-only render/batching statistics without adding game-facing batching controls.

Implement children in order. `0008.01` establishes cheap, stable extraction identities and cached ordered output; `0008.02` consumes those identities to define the shared batch model; `0008.03` wires that model into the wasm host runner; `0008.04` exposes read-only statistics after the internal counters have a concrete producer. Later children may run only after earlier child locked decisions are approved or explicitly revised.

Preserve `Renderer::render_quads()` as the single ordering source. Its output remains sorted by `(layer.priority, item.z, insertion_order, glyph_order)`. The batch model may coalesce only contiguous compatible runs. It must not sort by texture, filter, glyph atlas page, or any other state because guide §3.8 and constitution §6 define deterministic draw order.

Shape batch compatibility around render state, not quad payload. Texture identity, texture filter/sampler, pipeline class, blend state, clip state, render target, projection/transform class, and non-vertex uniform state are batch keys. Position, size, source rectangle/UVs, item id, glyph character, source kind, and color modulation are per-quad or per-vertex data. Direct image sprites and atlas regions backed by the same image/filter should be batch-compatible when adjacent.

Use a capability-based OpenGL-family model. Every host must have a WebGL1/GLES2-compatible dynamic-vertex fallback, and the shared model may also define optional WebGL2/GLES3 paths such as VAO-backed or instanced submission when a host reports support. Capability detection belongs to host runners; `engine-gl` consumes a pure Rust capabilities description and picks a compatible path. Advanced paths must be optional and tested against fallback equivalence so older web/mobile/libretro GL targets remain viable.

Keep GPU and host handles out of `engine-core`. Framework extraction may expose only pure Rust handles, ids, rectangles, colors, dimensions, filters, shared upload snapshots, and public read-only stats structs if approved by `0008.04`. WebGL/browser types, GL constants, buffers, texture objects, and mutable backend counters live in host-runner or internal OpenGL-family modules. The reusable batch planning crate must not own a GL context, framebuffer, or host window; host integrations bind and restore platform state.

Apply `spec/patterns/split-large-source-files.md`. `crates/engine-core/src/renderer.rs` is near the split threshold and already mixes item lifecycle with extraction. Child plans should extract cohesive modules before adding substantial behavior. Every new non-trivial Rust source file starts with a `//!` orientation comment.

Specs and tracking docs remain part of the implementation scope:

- Update `spec/references/game-engine-guide.md` only where needed to make the internal batching contract explicit: batching is renderer/backend-internal, draw order remains deterministic, atlas regions and glyphs can share batchable textured-quad submission, and game-facing APIs do not expose backend batching controls.
- Update `spec/backlog.md` during implementation to narrow `Advanced 2D Renderer Features`: mark basic contiguous 2D quad batching as consumed by this plan while leaving meshes, clipping, cameras, palette variants, bitmap fonts, runtime atlas packing, dirty-rect glyph uploads, non-contiguous reordering, and instancing strategies discoverable.
- Preserve the `Native, Mobile, and Libretro Runtime Host Implementations`, `Viewport and Backing-Store Oversampling`, and `Advanced Text Rendering` backlog entries. This plan should not claim visible runtime behavior on native, mobile, or libretro, and should not change text shaping or output-scale policy.
- Do not update `spec/roadmap.md` unless implementation materially changes the recommended wasm MVP sequencing.

Out of scope:

- Public batching controls, mutable backend knobs, profiler APIs, or debug overlays. Read-only aggregate render statistics are in scope through `0008.04` only.
- Reordering non-contiguous quads by texture/state, depth sorting, render-thread work, async rendering, texture arrays, bindless textures, advanced OpenGL/WebGL paths without capability gates and fallback equivalence tests, persistent mapped buffers, dirty-rect glyph texture uploads, or a new renderer backend abstraction.
- New renderer primitives such as meshes, clipping, cameras, palette variants, bitmap fonts, rich text, MSDF text, shadows, outlines, or UI widgets.
- Visible native, mobile, or libretro renderer runtime behavior beyond preserving compile/API seams.
- Viewport/backing-store oversampling, high-DPI canvas policy, physical-pixel snapping, and input remapping.

## Child Plans

- [`0008.01-core-quad-extraction-caching.md`](0008.01-core-quad-extraction-caching.md) — framework extraction caching and snapshot cleanup.
- [`0008.02-opengl-quad-batch-model.md`](0008.02-opengl-quad-batch-model.md) — reusable OpenGL-family batch model.
- [`0008.03-wasm-opengl-integration.md`](0008.03-wasm-opengl-integration.md) — wasm host-runner integration of the OpenGL-family batch model.
- [`0008.04-render-batching-statistics.md`](0008.04-render-batching-statistics.md) — public read-only render/batching statistics.

## Verification

Parent-level verification is the roll-up of child verification plus final source/spec inspection:

- `cargo fmt --all --check`
- `cargo test --workspace`
- `cargo check --workspace`
- `cargo check --target wasm32-unknown-unknown -p engine`
- `cargo check --target wasm32-unknown-unknown -p engine-core`
- `cargo check --target wasm32-unknown-unknown -p engine-wasm`
- `cargo check -p engine-native`
- `cargo check -p engine-mobile`
- `cargo check -p engine-libretro`
- `cargo check -p text-hud --features libretro`
- `cargo check -p sprite-animation --features libretro`
- `cargo check --workspace --features libretro`
- Run at least one target-specific mobile compile check when the target is installed, such as `cargo check --target aarch64-linux-android -p engine` and `cargo check --target aarch64-linux-android -p text-hud`; if unavailable, record the environment limitation and do not claim target-specific mobile compile verification.
- Unit tests prove contiguous compatible runs merge, state changes split, interleaved textures preserve order without regrouping, image sprites and atlas regions sharing one source image/filter batch together, text glyphs sharing one final atlas page/filter batch together, per-quad color survives as vertex data, fallback and advanced capability paths produce equivalent output, and expected draw/upload counts replace the old one-draw-per-quad behavior.
- Unit tests or private instrumentation prove image extraction does not clone full pixel buffers per quad, glyph atlas extraction creates one final page snapshot per dirty page per extraction instead of one full-page snapshot per glyph, unchanged text reuses cached layout/extraction where the child plan promises it, and no batch key compares pixel buffers.
- Source inspection confirms no WebGL/browser/native backend handles enter `engine-core`, no public batching controls were added, public statistics are read-only, every host has a WebGL1/GLES2-compatible fallback path, optional advanced paths are capability-gated, and host GPU state is disposable/rebuildable from retained CPU mirrors.
- Build the visible examples into the shared wasm shell and manually smoke `text-hud` and `sprite-animation`; confirm visuals match pre-batching order, text still respects snapping/filter options, atlas animation still samples correct regions, no browser console errors occur, and private instrumentation or source inspection shows compatible glyph/atlas runs submit as batches rather than one draw per quad.
