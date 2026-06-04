---
id: 0020
title: Per-item color transform (add / invert / desaturate)
layer: framework
locked_decisions:
  - "Public API shape: one named ColorTransform value (single setter per item type) plus intent-revealing constructors (flash / grayscale / inverted / identity) vs separate color_add/invert/desaturate setters"
  - "desaturate representation: f32 amount in 0..=1 vs bool on/off"
  - "Scope of items the transform applies to: sprites + meshes + text, or sprites + meshes only"
  - "Color math + vertex-format contract: color_add channel semantics (RGB-only vs RGBA), result clamping, apply order relative to color_mod / invert / desaturate, and the resulting FLOATS_PER_VERTEX / attribute layout"
---

# Per-item color transform (add / invert / desaturate)

## Context

The renderer today exposes exactly one per-item color operation: `color_mod`, a multiply
tint (`crates/engine-core/src/renderer.rs:153`, `renderer/sprite.rs:93`, `renderer/mesh.rs:162`,
`text.rs:148`). Multiply alone cannot express the additional color effects that retro 2D games
routinely apply over a sprite: additive flashes (super/hit flashes), full color inversion, and
saturation/grayscale fades. In a generic indexed/palette pipeline the only alternative is to
mutate the palette and re-run `convert_palette_variant`
(`crates/engine-core/src/renderer/indexed.rs`, driven by `Renderer::update_palette_variant`
at `renderer.rs:408`), which does a **full CPU re-convert + GPU re-upload of the entire sprite
every frame** the effect is active. That is the cost this plan exists to avoid: a per-item color
*transform* applied at draw time around texture sampling/modulation is cheap, batchable, and reset-safe.

This is a generic renderer feature — many 2D engines expose modulate + add + a color matrix. It is
motivated by, but not specific to, downstream games such as a M.U.G.E.N-style PalFX (add / `invertall`
/ `color=`). The engine stays generic; no game formats or effect DSLs enter the framework.

Guide background: §3.4 (creating sprites, `SpriteInit` color), §3.6 (blending modes — note the
documented pipeline point "S is source color after texture sampling and modulation",
`spec/references/game-engine-guide.md:1037`, which needs to be expanded to spell out the approved
desaturate → modulation → add → invert order), §3.9 (mesh), §3.10 (text), §6 (renderer API +
`BlendMode`). This plan adds a new color-transform subsection to §3.6/§6, updates the §3.6
pipeline-insertion sentence at `:1037` to name the transform stages, and leaves the indexed
CPU-conversion rule (constitution §6) intact — the transform is a per-quad tint op, not a palette
re-conversion.

Backlog: consumes the color-transform slice of **Advanced 2D Renderer Features**
(`spec/backlog.md:66`). Public-materials/custom-shader work remains deferred — this plan adds no
shader API.

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | Public API shape: one named `ColorTransform` value (single setter per item type) + intent-revealing constructors (`flash`/`grayscale`/`inverted`/`identity`) vs separate `color_add`/`invert`/`desaturate` setters | Single `ColorTransform` value with `.color_transform()`/`clear_color_transform()` per item type + `flash`/`grayscale`/`inverted`/`identity` constructors | Reads like the effect at the call site; one setter per item type avoids three parallel fields (`readable-game-facing-api`). |
| 2 | `desaturate` representation: `f32` amount in `0..=1` vs `bool` on/off | `f32` amount in `0..=1` | Expresses partial/animated grayscale; avoids a boolean trap. |
| 3 | Items the transform applies to: sprites + meshes + text, or sprites + meshes only | Sprites + meshes + text | Text already flows through `RenderQuad.color_mod`, so near-free; HUD flashes are plausible. |
| 4 | Color math + vertex-format contract: `color_add` channel semantics (RGB-only vs RGBA), result clamping, apply order, and the resulting `FLOATS_PER_VERTEX` / attribute layout | RGB-only add; clamp final to `0..=1`; order `desaturate → color_mod → color_add → invert`; `FLOATS_PER_VERTEX = 13` (`a_color_add` vec3 + `a_color_fx` vec2), `DEFAULT_MAX_UPLOAD_BYTES_PER_BATCH` raised to 1,048,576 | RGB-only keeps stride at 13; order matches `invertall`; raised byte cap keeps the 4096-quad cap the binding batch limit. |

Recommended defaults (for the gate):
- (1) A single named `ColorTransform` value (`spec/patterns/readable-game-facing-api.md`) with one
  `.color_transform(ColorTransform)` setter and a `clear_color_transform()` per item type (mirroring
  `clear_clip`), plus intent-revealing constructors so call sites read like the effect:
  `ColorTransform::identity()`, `::flash(Color)` (additive), `::grayscale(f32)`, `::inverted()`, with
  chainable `.add(Color)` / `.desaturate(f32)` / `.with_invert()` / `.without_invert()` for combinations.
  Avoid a boolean-trap `.invert(bool)`. The additive field is named `add` (documented as RGB-additive;
  alpha on the `Color` argument is ignored under decision #4, so examples should use `Color::rgb(...)`);
  `color_mod` stays the standalone multiply setter (shipped, not worth renaming). The guide's new
  subsection states the relationship explicitly: `color_mod` multiplies, `ColorTransform::add` adds.
- (2) `f32` amount (partial/animated grayscale is expressible, clamps cleanly, avoids a boolean trap).
- (3) Include text — it already flows through `RenderQuad.color_mod` via `text/render.rs:98`, so it is
  nearly free, and HUD flashes are plausible.
- (4) RGB-only add; clamp final result to `0..=1`; apply order
  `desaturate → color_mod(multiply) → color_add → invert`, final clamp (invert acts on the final
  color, matching `invertall`). RGB-only keeps `FLOATS_PER_VERTEX = 13` (add `vec3` + invert/desaturate
  `vec2`); RGBA-add would push to 14. The exact order and stride are confirmed at the gate because they
  are a GPU vertex-format contract.

## Proposed Approach

Carry the transform as **per-vertex data**, not a per-batch uniform. Color is already per-vertex at
the GL seam (`crates/engine-gl/src/lib.rs:344-373`, `FLOATS_PER_VERTEX = 8`), and
`spec/patterns/batch-compatible-2d-quads.md` plus the existing `color_is_vertex_data_not_batch_key`
test (`engine-gl/src/lib.rs:489`) establish that color must not become a batch key. A per-batch
uniform (the `u_source_scale` precedent from plan 0014) would fragment batches per distinct flash
value and is rejected. CPU-baking is impossible (invert/desaturate are not expressible as a multiply).
Note: `engine-gl` is consumed only by `engine-wasm` today, so the per-vertex *encoding* is a
wasm-renderer-internal contract; the cross-host surface is purely the `engine-core` extraction types
(`RenderQuad`/`RenderVertex`), which native/mobile/libretro will consume when they grow renderers.

`engine-core`:
- Define `ColorTransform` as a small `Copy + PartialEq` struct (so `RenderVertex`, which is
  `#[derive(Copy, PartialEq)]` at `renderer.rs:176`, stays pure and the batch-key invariant extends
  cleanly). Add the new fields/type next to `color_mod` on init + mutation + retained structs:
  `renderer/sprite.rs` (`SpriteInit`/`SpriteMutation`/`Sprite`), `renderer/mesh.rs`
  (`MeshInit`/`MeshMutation`/`Mesh`), and `text.rs` (`TextInit`/`TextMutation`/`TextItem`) if decision
  #3 includes text. Apply in `update_sprite` (`renderer.rs:668`), `update_mesh` (`renderer.rs:736`),
  and `update_text`. **Note the field-name asymmetry**: text's multiply tint is named `color`
  (`text/render.rs:98`), sprite/mesh use `color_mod`; the new `color_transform` field/builder name is
  identical across all three, but the extraction code must read `text.color` (not `text.color_mod`) for
  the multiply while reading `text.color_transform` for the transform.
- `ColorTransform` is **item-level but encoded per-vertex**: add a `color_transform` field to
  `RenderVertex` (`renderer.rs:177`) and `RenderQuad` (`renderer.rs:157`). In `extract_sprite_quad`
  (`renderer.rs:990`) and text extraction (`text/render.rs:98/138`) the one transform applies to all
  four quad vertices; in `extract_mesh` (`renderer.rs:1006`, parallel to the `modulate` bake at
  `:1023`) replicate `mesh.color_transform` onto every vertex (replicated, not interpolated).
- Default `ColorTransform` is identity (add=0, invert off, desaturate=0) so visual output for
  untransformed scenes is unchanged. The vertex stream is **not** byte-identical because the approved
  stride grows to carry transform attributes; verification measures the upload/batching impact.

`engine-gl`:
- Grow `FLOATS_PER_VERTEX` to the value chosen in decision #4 (RGB-only default = 13) and extend
  `push_quad`/`push_vertex`/`push_mesh` (`lib.rs:344-373`) to carry the transform floats.
- **Raise `DEFAULT_MAX_UPLOAD_BYTES_PER_BATCH` (`lib.rs:18`, used by the batch-split math at
  `:268-271`) so the 4096-quad cap (`DEFAULT_MAX_QUADS_PER_BATCH`, `:17`) stays the binding batch
  limit at the new stride.** At 8 floats a quad is 140 bytes and the byte cap permits ~5617 quads; at
  13 floats a quad is 220 bytes and the current byte cap would permit only ~3574 quads — **below 4096**,
  silently splitting previously-whole batches (tile strips, glyph runs) for *every* scene. Set the byte
  cap to ≥ 4096 × per-quad-bytes (≈ 901,120 at 13 floats; round to 1,048,576). State the final stride
  and byte cap in the plan body as part of decision #4.
- Add an analog of `color_is_vertex_data_not_batch_key` proving distinct transforms do not split
  batches, **and** a batch-cap regression test asserting a single-texture run of
  `DEFAULT_MAX_QUADS_PER_BATCH` untransformed quads still emits as one batch at the new stride.

`engine-wasm`:
- Add the attribute(s) + varying(s) and the transform math to the GLSL in `webgl.rs:61-95`, preserving
  the locked order from decision #4: sample texture color, desaturate the sampled RGB, multiply by
  `v_color` (`color_mod`), add RGB, invert if requested, clamp, then apply the existing
  `u_source_scale` premultiply (`webgl.rs:92-93`). Default attribute layout: `a_color_add` (vec3) +
  `a_color_fx` (vec2: invert flag, desaturate amount), keeping each attribute ≤ 4 components for WebGL1.
  Update the hand-written `vertex_attrib_pointer` offsets (`webgl.rs:204-227`). The math uses only GLSL
  ES 1.00 builtins (`mix` for desaturate via `mix(color, vec3(luma), amount)`, `dot` for luma,
  `clamp(..., 0.0, 1.0)` for the final result under `mediump`); no WebGL2 constructs. Varying budget is
  ample (current shader uses 2 of the 8 guaranteed varyings).

Reset safety: with per-vertex encoding the transform is re-emitted every frame from CPU mirrors via
`render_primitives_into` (`renderer.rs:913`); `rebuild_gpu_state_from_cpu_mirrors` (`renderer.rs:842`)
needs no new logic.

Source organization: `crates/engine-core/src/renderer.rs` is ~1328 lines, past the ~1000-line
threshold (AGENTS.md; `spec/patterns/split-large-source-files.md`). This plan commits to extracting
`Color`, the new `ColorTransform`, and the color-math helpers (`modulate` + the new apply-order fn)
into `crates/engine-core/src/renderer/color.rs` with a `//!` header naming purpose, the apply-order
contract, and that it is host-facing extraction data. `Color` is re-exported via `lib.rs:60`, so the
move is internal (public path unchanged). Builder additions in `sprite.rs`/`mesh.rs`/`text.rs` are
edited in place.

Follow-up only: a `Color::rgba_u8(u8,u8,u8,u8)` helper would give retro 0–255 flash/palette literals a
correct spelling. Do **not** add it in this implementation without a new public-API gate; this plan only
fixes stale guide snippets if it touches those examples.

Out of scope: any public custom-shader/material API; a full color-matrix; GPU palette lookup; native/
mobile/libretro runtime rendering (compile seams only). These remain under **Advanced 2D Renderer
Features** in the backlog.

## Verification

- `cargo fmt --all --check`
- `cargo test -p engine-core` — new tests in `crates/engine-core/src/tests.rs` following the
  `render_primitives()` / `mesh_mutation_updates_..._color` pattern (`tests.rs:870-927`): transform
  set via init/mutation reaches the extracted quad for sprite, mesh (replicated per-vertex), and text;
  default is identity; updating the transform does not dirty render order.
- `cargo test -p engine-gl` — distinct transforms share a batch (no new batch key); batch-cap
  regression (a full untransformed `DEFAULT_MAX_QUADS_PER_BATCH` run stays one batch at the new stride);
  vertex stride/offset test for the new `FLOATS_PER_VERTEX`.
- Renderer performance check: compare a large identity-transform scene before/after the stride change
  where practical, recording batch count, uploaded bytes, and CPU frame/upload timing so the always-larger
  vertex stream is visible rather than hidden behind unchanged visual output.
- `cargo test --workspace` && `cargo check --workspace`
- Cross-target seams: `cargo check --target wasm32-unknown-unknown` for `engine`, `engine-core`,
  `engine-gl`, `engine-wasm`, and `blend-clip`; `cargo check -p engine-native`, `-p engine-mobile`,
  `-p engine-libretro`; `cargo check --workspace --features libretro`.
- Example: extend `examples/blend-clip/src/lib.rs` to show `flash` (add), `inverted`, and `grayscale`
  on sprites (and text if in scope) — closest existing example, matching plan 0014's reuse pattern.
- Manual wasm smoke (`examples/wasm/README.md`): build `blend-clip` to wasm, `wasm-bindgen`, serve,
  confirm the three effects render with no console errors, and record `RenderStats.uploaded_vertex_bytes`
  before/after to confirm the per-quad byte growth matches the stride change and does not scale
  super-linearly with scene size. Runtime verification is wasm-only; other hosts are compile/API-seam
  checks (no live renderer).

## Gate Notes

Gated 2026-06-04 — user accepted all recommended defaults (Phases 0–4 complete). Implementation-ready;
not yet implemented.
