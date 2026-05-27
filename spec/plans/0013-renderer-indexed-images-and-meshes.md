---
id: 0013
title: Add Indexed Images and Textured Meshes
layer: framework
locked_decisions:
  - "Renderer feature scope: implement indexed-image palette variants and retained textured meshes while deferring file-format loaders, runtime atlas packing, materials, and untextured geometry"
  - "Drawable indexed source model: keep IndexedImage non-drawable and expose CPU-converted PaletteVariant as the sprite and mesh source"
  - "Mesh source model: support Image, AtlasRegion, and PaletteVariant as first-slice textured mesh sources"
  - "Mesh UV and wrap convention: add explicit repeat wrap policy for non-atlas mesh sources while keeping atlas-region UVs constrained to 0..1"
  - "Runtime target scope: make the features visible in wasm first while native, mobile, and libretro preserve compile/API seams"
---

# Add Indexed Images and Textured Meshes

## Context

The renderer can now draw retained sprites and text through backend-neutral quads, image-backed atlas regions, store-backed resource handles, and OpenGL-family batching. The next requested slice is two related 2D rendering primitives: palette-indexed images for in-house/custom formats, and retained textured meshes for custom positions and UVs similar to Godot's SurfaceTool use case. Both features should remain generic 2D framework capabilities rather than host-specific shortcuts.

This plan is anchored in the renderer constitution rules for retained-mode rendering, CPU-only indexed-to-RGBA conversion, unified sprite sources, typed item mutation, deterministic draw order, reset-safe CPU mirrors, and four-host platform independence (`spec/constitution.md` §§4, 6, 8). The guide already sketches the intended indexed image and palette variant API in §3.1, typed item updates in §3.2, atlas regions in §3.3, sprite source behavior in §3.4, mesh examples in §3.9, and selected renderer signatures in §6. It also consumes the `Advanced 2D Renderer Features` backlog item for indexed images, palette variants, and meshes, and narrows the `Generic Store-Backed Asset Handles` backlog entry for the not-yet-implemented `IndexedImage` and `PaletteVariant` handles.

Read-only research supports the scoped design. Macroquad commit `44afa9d199b22d1dd58fc3a287977a695b61680e` exposes a small custom mesh data model with named vertex fields and texture-backed triangle submission in `src/models.rs:8-53`, then appends geometry into batch buffers in `src/quad_gl.rs:878-956`; the useful lesson is explicit vertex data and state-based batching, not macroquad's immediate-mode API. Godot commit `c96e11965f1568343c65d783833250a6a9411cb2` exposes broad SurfaceTool builder methods in `scene/resources/surface_tool.h:202-245` and materializes arrays in `scene/resources/surface_tool.cpp:419-507`; this validates the custom-geometry use case while reinforcing that this engine's first slice should avoid Godot's full multi-attribute/multi-surface scope. The existing Godot rendering reference also notes 2D meshes as canvas item commands and warns that mature engines often give meshes a distinct draw path (`spec/references/godot-rendering.md` §6 and §8).

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | Renderer feature scope: implement indexed-image palette variants and retained textured meshes while deferring file-format loaders, runtime atlas packing, materials, and untextured geometry | Indexed/palette + textured mesh scope | Implements the two requested renderer primitives while keeping file formats, runtime packing, materials, and untextured geometry out of this slice. |
| 2 | Drawable indexed source model: keep IndexedImage non-drawable and expose CPU-converted PaletteVariant as the sprite and mesh source | PaletteVariant drawable source | Preserves the constitution's CPU-only indexed-to-RGBA rule and keeps indexed behavior at the resource level. |
| 3 | Mesh source model: support Image, AtlasRegion, and PaletteVariant as first-slice textured mesh sources | Image, atlas, and palette sources | Covers normal images, texture-atlas regions, and indexed-image variants for meshes. |
| 4 | Mesh UV and wrap convention: add explicit repeat wrap policy for non-atlas mesh sources while keeping atlas-region UVs constrained to 0..1 | Repeat for non-atlas only | Allows intentional repeated UVs on full image/palette textures while avoiding neighboring-region bleed for atlas-backed meshes. |
| 5 | Runtime target scope: make the features visible in wasm first while native, mobile, and libretro preserve compile/API seams | Wasm visible first | Keeps the MVP focused on the browser runtime while sibling hosts remain honest compile/API seams. |

## Proposed Approach

This parent establishes the feature contract and delegates implementation to two leaves. The parent itself is not implemented directly. The children should be implemented in order because mesh sources depend on the `PaletteVariant` source added by the indexed-image child.

Keep the public model consistent across sprites and meshes:

- `IndexedImage` stores palette indices and dimensions but is not drawable by itself.
- `PaletteVariant` pairs an `IndexedImage`, a `Palette`, and a `MaskPolicy`, performs CPU-only conversion to RGBA, and exposes the resulting drawable texture through renderer extraction.
- Sprites gain `SpriteSource::PaletteVariant` so ordinary sprite behavior covers normal images, atlas regions, and indexed-image variants without adding a separate indexed sprite item kind.
- Meshes use a mesh-specific source enum, likely `MeshSource::Image(Image) | MeshSource::AtlasRegion(AtlasRegion) | MeshSource::PaletteVariant(PaletteVariant)`, because mesh items have different initialization and mutation vocabulary from sprites.
- Mesh vertex UVs are source-relative floats. For `Image` and `PaletteVariant` sources, values outside `0.0..=1.0` are allowed when the mesh texture wrap policy is `Repeat`; the backend must implement repeat portably for those full-texture sources. For `AtlasRegion` sources, UVs remain finite and constrained to `0.0..=1.0` so atlas-region meshes cannot bleed into neighboring atlas pixels in this slice.
- Draw order remains exactly `(layer.priority, item.z, insertion_order)`. Meshes must participate in the same retained item ordering as sprites and text.

Apply `spec/patterns/split-large-source-files.md`: `crates/engine-core/src/renderer.rs` is already over 1,000 lines and mixes resource APIs, retained items, and extraction. The child plans should extract cohesive modules such as `renderer/indexed.rs`, `renderer/mesh.rs`, or `renderer/extract.rs` before adding substantial behavior. Also apply `spec/patterns/readable-game-facing-api.md`, `spec/patterns/batch-compatible-2d-quads.md`, and `spec/patterns/platform-neutral-examples.md` for API naming, batch compatibility, and any examples.

Update specs and tracking docs as part of the children:

- Update `spec/references/game-engine-guide.md` so the current store-backed/unload wording, indexed/palette API, and mesh examples match implementation. The guide still contains some stale refcount/drop wording from before plan `0011`, and this feature work should not compound that drift.
- Update `spec/backlog.md` so `Advanced 2D Renderer Features` no longer lists indexed images, palette variants, or first-slice textured meshes as open after implementation, while preserving remaining renderer backlog such as clipping, bitmap fonts, runtime atlas packing, advanced mesh/material work, and deeper native/mobile/libretro runtime rendering.
- Narrow `Generic Store-Backed Asset Handles` after `IndexedImage` and `PaletteVariant` are implemented, while preserving generic `Handle<T>` and `BinaryAsset` if still deferred.
- Do not update `spec/roadmap.md` unless implementation materially changes the wasm MVP sequencing.

Out of scope:

- Built-in indexed-image file loaders, paletted PNG, the user's future in-house archive format, generic custom loader output handles, or a `load_indexed_image` shortcut.
- Atlas-region UV overscan or repeating, broad material/sampler APIs, per-axis wrap modes, mipmap policy, or texture filtering expansion beyond the minimal mesh repeat/clamp policy.
- Shader palette lookup or GPU-side indexed textures.
- Runtime atlas packing, atlas regions over palette variants, texture arrays, material/shader APIs, custom samplers, blend-mode expansion, clipping, cameras, or render targets.
- SurfaceTool-style sticky builder state, multi-surface meshes, normals, tangents, bones, weights, custom vertex channels, lines, strips, points, or 3D mesh import formats.
- Visible native, mobile, or libretro renderer runtime behavior beyond preserving honest compile/API seams.

## Child Plans

- [`0013.01-indexed-image-palette-variants.md`](0013.01-indexed-image-palette-variants.md) — implement store-backed indexed images, CPU-converted palette variants, and palette-backed sprite rendering.
- [`0013.02-retained-textured-meshes.md`](0013.02-retained-textured-meshes.md) — implement retained textured triangle meshes using image, atlas region, and palette variant sources, including wasm/OpenGL-family submission.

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
- `cargo check --workspace --features libretro`
- If an Android or iOS Rust target is installed locally, run a representative target-specific mobile compile check such as `cargo check --target aarch64-linux-android -p engine`; otherwise record that target-specific mobile verification was unavailable.
- Inspect `spec/references/game-engine-guide.md`, `spec/backlog.md`, and child plan status to confirm implemented scope, remaining backlog, and locked decisions stay consistent.
