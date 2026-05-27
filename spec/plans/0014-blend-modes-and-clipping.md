---
id: 0014
title: Add Blend Modes and Clipping
layer: framework
locked_decisions:
  - "Renderer feature scope: implement guide blend modes and rectangular clipping together while deferring broad material and custom shader APIs"
  - "Item render-state coverage: expose blend and clip on sprites, meshes, and text rather than sprites only"
  - "BlendMode public contract: choose full guide weighted modes, constrained weighted modes, or deferred weighted modes with exact math and WebGL1/GLES2 lowering"
  - "Clip API shape: replace the guide's ambiguous per-item ClipSpace::Layer examples with typed ItemClip and LayerClip constructors, item mutation clear methods, and an explicit layer clear method"
  - "Clip coordinate semantics: resolve local/layer/screen clips to conservative axis-aligned screen-space scissor rectangles during extraction"
  - "Runtime target scope: make wasm/WebGL visibly render blend and clip behavior while native, mobile, and libretro remain honest compile/API seams in this slice"
---

# Add Blend Modes and Clipping

## Context

The guide commits the renderer to generic blend factor primitives and rectangular clipping: guide §3.6 lists `BlendMode::{None, Alpha, Add, Subtract, Add1, AddAlpha, Multiply, AlphaSrcDst, AddSrcDst}`, and guide §3.7 shows per-item clips plus per-layer clips. Current code does not implement those APIs. `crates/engine-wasm/src/webgl.rs` enables one hardcoded standard-alpha blend state, and `crates/engine-core/src/renderer.rs` has no `BlendMode`, `ClipRect`, `ItemClip`, `ClipSpace`, `set_layer_clip`, or per-item clip state.

This plan implements the missing guide surface as retained renderer state rather than opening a broad material system. It preserves the constitution's retained-mode renderer, typed item mutation boundary, CPU mirrors for reset safety, deterministic `(layer.priority, item.z, insertion_order)` draw order, and four-host platform independence. It applies `spec/patterns/batch-compatible-2d-quads.md` by treating resolved blend and clip state as batch keys, `spec/patterns/readable-game-facing-api.md` by using named domain types and builder-style setters, and `spec/patterns/split-large-source-files.md` because `crates/engine-core/src/renderer.rs` is already too large for another mixed-responsibility renderer feature.

Read-only engine research supports this shape. Miniquad commit `5df0c6be6b1b8013c05490312d6ce411d4669e17` keeps portable fixed-function blending in compact descriptors and maps them to `glBlendFunc`, `glBlendFuncSeparate`, and `glBlendEquationSeparate` in `src/graphics/gl.rs:695-739`, while exposing scissor through `apply_scissor_rect` in `src/graphics/gl.rs:1438-1444`. Macroquad commit `44afa9d199b22d1dd58fc3a287977a695b61680e` stores clip and pipeline/blend-like state on draw calls in `src/quad_gl.rs:22-39`, applies scissor per draw call in `src/quad_gl.rs:768-772`, and breaks batches on clip/pipeline/state changes in `src/quad_gl.rs:898-910`. Godot commit `fa6cad230f638d65a5a897008c5fc512edc237ad` includes `blend_mode` and `clip` in 2D canvas batch state in `drivers/gles3/rasterizer_canvas_gles3.h:251-279`, breaks batches on clip owner and blend changes in `drivers/gles3/rasterizer_canvas_gles3.cpp:602-606` and `:929-933`, and applies scissor only when the clip changes in `:696-704`. Bevy commit `564eb4fc3383b7b61d871ce1c28318f79459c56c` shows ergonomic clip data and inherited clip extraction for UI in `crates/bevy_ui/src/ui_node.rs:1250-1279` and `crates/bevy_ui_render/src/lib.rs:1268-1302`, but its CPU quad clipping path notes rotation/scaling limitations in `crates/bevy_ui_render/src/lib.rs:1726-1728`, so this engine should prefer resolved scissor clips for generic sprites, meshes, and text.

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | Renderer feature scope: implement guide blend modes and rectangular clipping together while deferring broad material and custom shader APIs | Blend plus clipping | Covers the guide's missing render-state surface without expanding into a broad material/shader system. |
| 2 | Item render-state coverage: expose blend and clip on sprites, meshes, and text rather than sprites only | All drawables | Keeps retained render-state behavior consistent across every current drawable item kind. |
| 3 | BlendMode public contract: choose full guide weighted modes, constrained weighted modes, or deferred weighted modes with exact math and WebGL1/GLES2 lowering | Full guide modes | Fully implements guide §3.6 now, using internal shader-assisted lowering if fixed-function blending is insufficient. |
| 4 | Clip API shape: replace the guide's ambiguous per-item ClipSpace::Layer examples with typed ItemClip and LayerClip constructors, item mutation clear methods, and an explicit layer clear method | Typed constructors | Makes common crop/window calls readable and avoids teaching `Option` plumbing or ambiguous clip-space literals. |
| 5 | Clip coordinate semantics: resolve local/layer/screen clips to conservative axis-aligned screen-space scissor rectangles during extraction | Conservative scissor | Keeps clipping portable and fast while documenting that rotated clips are conservative AABBs, not exact geometry clipping. |
| 6 | Runtime target scope: make wasm/WebGL visibly render blend and clip behavior while native, mobile, and libretro remain honest compile/API seams in this slice | Wasm visible | Matches the wasm-first roadmap while preserving portable framework APIs and honest sibling-host compile seams. |

## Proposed Approach

In `crates/engine-core`:

- Add a cohesive `crates/engine-core/src/renderer/draw_state.rs` module with a `//!` orientation comment. It owns public draw-state types, internal resolved scissor types, blend lowering descriptors that are backend-neutral, clip transform/intersection helpers, and focused unit tests.
- Add a cohesive `crates/engine-core/src/renderer/extract.rs` module, or an equivalent split, with a `//!` orientation comment. Move primitive extraction and source-to-render-texture helpers out of `renderer.rs` instead of appending another renderer subsystem to the 1,576-line file. Keep `renderer.rs` focused on retained stores, public `Renderer` lifecycle methods, and render-order rebuild.
- Preserve existing item module boundaries: sprite init/mutation/state changes stay in `renderer/sprite.rs`, mesh init/mutation/state changes stay in `renderer/mesh.rs`, and text init/mutation/state changes stay in `text.rs`. Shared defaults and helper logic come from `renderer/draw_state.rs`, not copy-pasted constants.
- Add public renderer draw-state types and re-export them through `engine-core`, `engine`, and `engine::prelude`:
  - `BlendMode` keeps the guide-compatible named variants if the weighted-mode decision approves them: `None`, `Alpha`, `Add`, `Subtract`, `Add1`, `AddAlpha`, `Multiply`, `AlphaSrcDst { src: u8, dst: u8 }`, and `AddSrcDst { src: u8, dst: u8 }`.
  - The plan should also add ergonomic weighted constructors if weighted modes remain public, such as `BlendMode::alpha_src_dst_u8(src, dst)` and `BlendMode::add_src_dst_u8(src, dst)`, so examples can teach the 0..=255 units explicitly instead of relying only on struct-like fields. Guide examples and Appendix A should use those constructors, not raw struct-like weighted fields. If Phase 4 chooses to rename fields, prefer unit-bearing names such as `src_u8` and `dst_u8`.
  - `ClipRect::xywh(x: f32, y: f32, width: f32, height: f32) -> Result<Self>` validates finite coordinates and strictly positive finite size. The name must state the coordinate/size convention; do not use a four-`f32` `new` constructor in guide examples.
  - Recommended call-site shape for the clip API decision: `ItemClip::local(rect)` and `ItemClip::local_xywh(x, y, w, h)` for item-local crop rectangles, `ItemClip::screen(rect)` and `ItemClip::screen_xywh(...)` for screen-space item clipping, `LayerClip::layer(rect)` and `LayerClip::layer_xywh(...)` for layer-space group clipping, and `LayerClip::screen(rect)` plus `LayerClip::screen_xywh(...)` for screen-space group clipping. This deliberately replaces the guide's current ambiguous `ItemClip { rect, space: ClipSpace::Layer }` examples; if a public `ClipSpace` enum is kept for continuity, examples should still use typed constructors instead of struct literals.
  - A backend-neutral `RenderPrimitiveState { blend: BlendMode, clip: Option<RenderClipRect> }` shared by `RenderQuad` and `RenderMesh`. `RenderClipRect` stores integer logical screen-space bounds after transform, intersection, and viewport clamp. It is public enough for `engine-gl` to name, compare, and use in `BatchKey`, but it is host-facing extracted render data and must not be re-exported through `engine::prelude` or taught as a game-facing type.
- Add `blend: BlendMode` and `clip: Option<ItemClip>` to retained sprite, mesh, and text item state if the coverage decision approves all drawables. Defaults are `BlendMode::Alpha` and `None`, preserving current ordinary alpha-blended behavior.
- Extend `SpriteInit`, `SpriteMutation`, `MeshInit`, `MeshMutation`, `TextInit`, and `TextMutation` with direct builder methods such as `.blend(mode)`, `.clip(item_clip)`, and `.clear_clip()`. Do not teach `clip(Some(...))` or `clip(None)` in examples. Do not add a generic `update_item`; preserve typed mutations.
- Add layer clip state to `Layer`, plus `Renderer::set_layer_clip(layer, layer_clip)` and `Renderer::clear_layer_clip(layer)` unless Phase 4 explicitly chooses an `Option` setter instead. Layer clip updates validate stale layers, mutate only retained layer state, and do not dirty render order.
- If Phase 4 approves full guide weighted modes, implement the following exact blend math. Let `S` be the straight-alpha source color after texture sampling and vertex/item color modulation, `D` be the destination framebuffer color, `Sa` be `S.a`, `srcw = src / 255.0`, and `dstw = dst / 255.0`. All output channels are clamped to `0.0..=1.0` after blending:
  - Game-facing `Color` and texture samples are straight-alpha floats. Shader output remains straight unless a specific internal pipeline premultiplies source RGB for a blend mode.
  - Custom `src` and `dst` weights are `u8` values normalized as `weight / 255.0`; all `0..=255` pairs are accepted.
  - `BlendMode::None`: `O.rgb = S.rgb`, `O.a = S.a`; blending disabled.
  - `BlendMode::Alpha`: `O.rgb = S.rgb * Sa + D.rgb * (1.0 - Sa)`, `O.a = Sa + D.a * (1.0 - Sa)`.
  - `BlendMode::Add`: `O.rgb = D.rgb + S.rgb * Sa`, `O.a = Sa + D.a * (1.0 - Sa)`.
  - `BlendMode::Subtract`: `O.rgb = D.rgb - S.rgb * Sa`, `O.a = Sa + D.a * (1.0 - Sa)`.
  - `BlendMode::Add1`: `O.rgb = D.rgb + S.rgb`, `O.a = Sa + D.a * (1.0 - Sa)`; this is the full-source legacy additive mode.
  - `BlendMode::AddAlpha`: `O.rgb = D.rgb + (S.rgb * Sa)`, `O.a = Sa + D.a * (1.0 - Sa)`; implementation must premultiply source RGB before an additive blend so the guide's AddAlpha rule is explicit even if the final RGB equation matches `Add`.
  - `BlendMode::Multiply`: `O.rgb = D.rgb * S.rgb`, `O.a = Sa + D.a * (1.0 - Sa)`.
  - `BlendMode::AlphaSrcDst { src, dst }`: `O.rgb = S.rgb * Sa * srcw + D.rgb * dstw`, `O.a = Sa * srcw + D.a * dstw`.
  - `BlendMode::AddSrcDst { src, dst }`: `O.rgb = S.rgb * srcw + D.rgb * dstw`, `O.a = Sa * srcw + D.a * dstw`.
  - WebGL1/GLES2 lowering may use `blendColor`, `blendFuncSeparate`, `blendEquationSeparate`, and internal shader variants/source premultiplication keyed in the batch model where fixed-function blending alone cannot represent a mode. No public shader/material API is added.
  - Alternative gate options are to constrain custom weights to fixed-function-representable pairs and update the guide, or to implement standard modes now and defer weighted modes with a guide/backlog correction.
- Resolve draw state once per layer/item during extraction, not per emitted glyph or vertex:
  - Precompute each layer clip's resolved screen rectangle once per extraction pass.
  - Resolve each item's effective clip once by transforming item-local or layer-space clip corners through the item transform and/or layer transform selected by Phase 4, taking the axis-aligned bounding box, rounding with the approved policy, intersecting with the layer clip, and clamping to the renderer viewport.
  - Empty effective clip culls the item for that frame before text glyph preparation; clipped-out text must not allocate glyphs or update glyph atlas pages.
  - Text quads emitted for one text item inherit a single shared `RenderPrimitiveState`.
  - Source readiness behavior remains unchanged: pending or failed image/font/palette sources still emit no primitives.
- Reuse caller-owned or renderer-owned scratch buffers during extraction, avoid per-text temporary `Vec` allocation in steady state, and preserve buffer capacity after warmup. Stable sprite/text/clip scenes should not allocate on the hot path after capacity is established.
- The recommended clip semantics to gate are conservative scissor semantics: `ItemClip::local` is authored in item-local coordinates before the item transform, `LayerClip::layer` is authored in layer coordinates before the layer transform, `screen` clips are authored in logical viewport coordinates, transformed clip rectangles become the AABB of their four transformed corners, edges are half-open `[x, x + width)`, float bounds round outward (`floor` min, `ceil` max), non-overlapping intersections cull, and rotated clips may overdraw inside the AABB rather than exactly clipping rotated geometry.
- Keep draw order unchanged. Updating blend or clip must not dirty `render_order`; only layer priority, item z, insertion order, creation, destruction, and cascading cleanup affect order.

In `crates/engine-gl`:

- Add `blend` and resolved `clip` to `BatchKey`, preserving the existing contiguous-only batching rule from plan `0008.02` and `spec/patterns/batch-compatible-2d-quads.md`.
- Add any internal shader/pipeline class, constant blend color, and shader-premultiply flags required by the approved `BlendMode` contract to the batch key and pure lowering descriptors. Weighted blend modes must not accidentally share a batch when their weights or pipeline requirements differ.
- Keep position, UV, color, source rect, item id, and pixel data out of the batch key. Blend and clip are render state, not vertex payload.
- Add pure Rust tests proving adjacent compatible primitives merge only when texture/filter/wrap/path/blend/clip all match, and proving interleaved A/B/A blend or clip states preserve order instead of regrouping.
- Move expanded batch-key and render-state tests out of the already-large `engine-gl/src/lib.rs` inline test module where practical, such as `crates/engine-gl/src/tests.rs` behind `#[cfg(test)] mod tests;`, so production batching code stays scan-friendly.
- Keep the batch model backend-neutral. Do not add WebGL, OpenGL, DOM, window, framebuffer, or libretro types.

In `crates/engine-wasm`:

- Extend `BrowserGl::render` to apply blend and scissor state per batch.
- Add a private wasm-side module split, such as `crates/engine-wasm/src/webgl/render_state.rs` or `crates/engine-wasm/src/webgl_state.rs`, with a `//!` orientation comment. Put pure blend lowering, scissor conversion, cache structs, and state-application helpers there; leave `BrowserGl::render` as orchestration.
- Establish frame-start GL invariants before `clear()`: set the viewport, disable scissor and update or invalidate the scissor cache, and leave the renderer in a known state even when the primitive list is empty. A clipped frame followed by an empty or unclipped frame must clear the full canvas.
- Lower `BlendMode` to WebGL1/GLES2-compatible state using fixed-function `blendEquation`, `blendFunc`, `blendFuncSeparate`, `blendColor`, and internal shader variants where the approved contract requires them. If custom weighted modes need shader-side source premultiplication or a second shader path, model that as an internal pipeline key; do not expose shader/material objects publicly.
- Implement `BlendMode::None` by disabling blending for the batch or by an exactly equivalent state if review proves one. Restore the next batch's state explicitly; do not rely on default global state.
- Implement scissor clipping from resolved logical screen-space, y-down renderer coordinates to WebGL's bottom-left framebuffer-pixel scissor rectangle. This slice assumes the logical renderer viewport equals the WebGL drawing-buffer size unless implementation adds a small host-provided logical-to-framebuffer scale; do not use CSS presentation size as the scissor basis.
- Add small private helpers and state caches instead of growing `BrowserGl::render` into one state-machine blob: `BlendStateCache`, `ScissorStateCache`, pure `BlendMode` lowering helpers, pure logical-to-WebGL scissor conversion helpers, and `apply_batch_render_state` or equivalent. Cache blend enable state, blend equation, blend factors, blend color, shader/pipeline class, scissor enable state, and scissor rect as applicable. Keep WebGL handles and state caches inside `engine-wasm`.
- Add a WebGL1-specific smoke or debug path that requests `webgl` only, or otherwise proves the feature does not depend on WebGL2-only constants, VAOs, unsigned-int indices, or extensions.

In examples and docs:

- Add a platform-neutral `examples/blend-clip` example that imports only `engine::prelude::*` and demonstrates standard alpha, additive/subtractive/multiply/custom blend if custom weighted modes are approved, per-item clipping for a cropped bar/sprite, and a per-layer clip for a small group. The example must teach the approved ergonomic constructors, including item clip, item clear clip, layer clip, layer clear clip, and weighted blend helpers if present. Avoid M.U.G.E.N syntax in the framework example; Appendix A owns that mapping.
- Update `examples/README.md` and example metadata for `blend-clip`. Follow `examples/README.md`, `examples/STYLE.md`, and `spec/patterns/platform-neutral-examples.md`.
- Update guide §3.2, §3.4, §3.6, §3.7, §6 selected renderer APIs, and Appendix A. Replace stale `set_blend`/`set_clip` examples with approved builder-style mutation calls, define exact blend math, define clip semantics, and keep game-specific M.U.G.E.N blend syntax in helper-layer examples.
- Update `spec/backlog.md` after implementation so `Advanced 2D Renderer Features` no longer lists clipping or guide blend-mode implementation as open, while preserving broad materials, custom shaders, render targets, non-contiguous state sorting, advanced sampler policy, and native/mobile/libretro runtime polish if still deferred.
- Update `spec/roadmap.md` together with the backlog if implementing this plan changes the known `Advanced 2D Renderer Features` relationship or wasm-MVP sequencing; at minimum remove stale wording that still names clipping as open after the implementation lands.

Out of scope:

- Public custom shader APIs, public material objects, shader source loading, shader uniforms, shader hot reload, multipass effects, render targets, framebuffer effects, postprocessing, programmable blend, custom vertex channels, texture arrays, bindless textures, or a Godot-style material system.
- CPU clipping of arbitrary rotated/scaled sprite, text, and mesh geometry unless the approved clip semantics explicitly choose it. Scissor-based resolved rectangles are the preferred first slice.
- Non-contiguous sorting by blend, clip, texture, material, or shader state. Draw order remains deterministic and state changes only split contiguous batches.
- Full native, mobile, and libretro visible renderer integrations beyond compile/API seams in this slice.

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
- `cargo check --target wasm32-unknown-unknown -p engine-gl`
- `cargo check --target wasm32-unknown-unknown -p engine-wasm`
- `cargo check -p engine-native`
- `cargo check -p engine-mobile`
- `cargo check -p engine-libretro`
- `cargo check --workspace --features libretro`
- `cargo check --target wasm32-unknown-unknown -p blend-clip`
- `cargo check -p blend-clip --features libretro`
- When toolchains are installed, run and record target-specific mobile checks such as `cargo check --target aarch64-linux-android -p engine` and `cargo check --target aarch64-linux-android -p blend-clip`; if unavailable, record the limitation in the implementation notes.
- Unit tests validate `BlendMode` defaults, exact approved blend equations or lowering descriptors, weighted constructor units if applicable, item init/mutation builders, item `.clip(...)` and `.clear_clip()`, layer clip set/clear behavior, stale layer/item errors, updates to blend/clip not dirtying render order, and unchanged draw ordering across sprites, meshes, and text.
- Put pure draw-state tests in `renderer/draw_state.rs`, extraction/clip tests in `renderer/extract.rs` or a focused renderer test module, and avoid appending all new cases to the existing monolithic `crates/engine-core/src/tests.rs`.
- Extraction tests validate resolved `RenderPrimitiveState` on `RenderQuad` and `RenderMesh`, text quads inheriting one shared text draw state, layer+item clip intersection, item-local clips, layer-space clips, screen-space clips, transform and rounding behavior chosen in Phase 4, conservative AABB behavior for rotated/scaled clips, viewport clamping, empty clip culling before glyph preparation, clipped-out text not allocating or updating glyph atlas pages, and pending/failed source non-drawing behavior.
- `engine-gl` tests validate blend and clip in `BatchKey`, internal pipeline/shader class or blend color in `BatchKey` when required, identical blend/clip batching, different blend or clip splitting, mesh+quad compatibility only when all state matches, interleaved state preserving order, public render stats reflecting aggregate batch/draw splits only, and no pixel-buffer inspection during key construction.
- Wasm unit tests validate pure blend lowering and scissor conversion helpers, including `BlendMode::None`, `AddAlpha` premultiplication per the approved contract, subtract direction, weighted modes if approved, `blendColor` updates if used, y-down logical-to-bottom-left framebuffer scissor conversion, viewport clamp, and logical-to-framebuffer scale assumptions. Source inspection/manual smoke should only need to prove the helpers are called before each batch and WebGL types do not escape `engine-wasm`.
- Wasm/WebGL state tests or private counters validate frame-start invariants, a clipped frame followed by an empty or unclipped frame clearing the full canvas, scissor disabled for unclipped/empty frames, blend/scissor state caches suppressing redundant calls, and no state leaking between batches. Do not add public `RenderStats` fields for blend changes or scissor changes unless a separate locked decision expands the stats API.
- Performance/stress verification covers clip-heavy and blend-heavy scenes: 256 same-texture sprites with unique item clips produce one ordered batch per unique clip with no extra state calls beyond batch transitions; 256 same-texture sprites sharing one layer clip remain one compatible run; alternating clipped/unclipped and alternating weighted-blend runs preserve order; stable scenes perform zero post-warmup allocations under allocator-backed tests or private instrumentation; public stats report expected aggregate draw/batch counts, while private counters report expected blend-change and scissor-change counts.
- WebGL1 verification forces or requests a WebGL1 context for the smoke path, or otherwise proves no WebGL2-only APIs are used. Confirm the normal browser path and forced WebGL1 path both render blend/clip behavior.
- GLES2 portability verification audits any shader variants for GLSL ES 1.00-compatible syntax, precision qualifiers, fixed-function constants, blend equations, and scissor state. If no native/mobile/libretro GLES2 runtime exists yet to execute this visibly, record that runtime GLES2 verification remains deferred while compile/API seams are checked.
- Manual wasm smoke for the `blend-clip` example:

```bash
cargo build --target wasm32-unknown-unknown -p blend-clip
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/blend_clip.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```

- Open `http://localhost:3000/examples/wasm/` and confirm alpha/add/subtract/multiply/custom blends visibly differ, per-item clipping crops one item, layer clipping crops a group, draw order remains unchanged, and the browser console stays clean.
- Inspect and update `spec/references/game-engine-guide.md`, `spec/backlog.md`, and `spec/roadmap.md` after implementation to confirm the guide, backlog, and wasm-MVP direction remain accurate and no roadmap entry still names implemented blend/clipping work as open.
