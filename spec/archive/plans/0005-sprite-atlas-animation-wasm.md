---
id: 0005
title: Sprite Atlas and Animation Wasm Slice
layer: framework
locked_decisions:
  - "Runtime target scope: wasm-visible atlas animation while native, mobile, and libretro remain compile seams"
  - "Atlas API shape: image-backed atlas regions with explicit rectangles, not a packing atlas in this slice"
  - "Atlas readiness policy: loading-image atlas regions use a stable failed/non-drawable state for invalid rectangles"
  - "Spritesheet metadata scope: no external metadata parser yet"
  - "Animation API location: example-owned manual frame animation, not a framework animation helper yet"
  - "Example strategy: add a neutral sprite-animation example"
---

# Sprite Atlas and Animation Wasm Slice

## Context

Plans `0002` through `0004` proved the wasm-first MVP can load PNG images, draw retained sprites, sample portable input, and play browser audio while keeping native, mobile, and libretro as honest compile seams. The roadmap now names sprite atlas and animation as the next core retro rendering primitive because the current renderer can only draw whole-image sprites. This slice should make a spritesheet-backed animation visible in wasm without committing to a long-lived external spritesheet metadata format.

The design is anchored in the retained renderer and unified `SpriteSource` model from `spec/references/game-engine-guide.md` §3.3-§3.5 and §6 "Renderer", the submit-and-forget loading rules in guide §1 "Loading: Submit-and-Forget", the asset lifetime rules in guide §1 "Resource Lifetime", the current roadmap's recommended next plan, the `Advanced 2D Renderer Features` backlog item, and `spec/patterns/platform-neutral-examples.md`. It preserves the constitution's refcounted asset handles, ID-based runtime items, typed sprite mutation, singleton viewport, draw-order tuple, and four-host platform-independence rules.

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | Runtime target scope: wasm-visible atlas animation while native, mobile, and libretro remain compile seams | Wasm visible, others compile | Produces the next MVP-visible renderer primitive without pretending the still-placeholder sibling host runners have visible runtime output. |
| 2 | Atlas API shape: image-backed atlas regions with explicit rectangles, not a packing atlas in this slice | Image rectangles | Gives games the spritesheet primitive needed now while deferring the larger packing-atlas API and backend policy. |
| 3 | Atlas readiness policy: loading-image atlas regions use a stable failed/non-drawable state for invalid rectangles | Failed region state | Lets games create atlas regions from submit-and-forget images immediately while keeping invalid late-validated rectangles stable and non-fatal. |
| 4 | Spritesheet metadata scope: no external metadata parser yet | No parser yet | Avoids locking Kenney XML or another on-disk format before more examples prove the metadata needs. |
| 5 | Animation API location: example-owned manual frame animation, not a framework animation helper yet | Example-owned | Demonstrates the primitive by mutating sprite sources without committing to reusable animation API shape yet. |
| 6 | Example strategy: add a neutral sprite-animation example | Add `sprite-animation` | Keeps atlas animation focused and teachable while preserving `bouncing-sprite` as the integrated input/audio demo. |

## Proposed Approach

In `crates/engine-core`:

- Add refcounted renderer-created `Atlas` and `AtlasRegion` handles. `Atlas` owns a clone of an `Image`; `AtlasRegion` owns a clone of its parent `Atlas` plus a pixel rectangle, so the source image remains alive while any region or sprite uses it.
- Add `AtlasRegionRect { pub x: u32, pub y: u32, pub width: u32, pub height: u32 }` as the public rectangle type. Provide `AtlasRegionRect::new(x, y, width, height) -> anyhow::Result<Self>` for non-zero width/height validation. Keep coordinates in source-image pixels and avoid normalized UVs in the public API.
- Add `Renderer::create_atlas(image: Image) -> anyhow::Result<Atlas>` and `Renderer::atlas_region(&self, atlas: &Atlas, rect: AtlasRegionRect) -> anyhow::Result<AtlasRegion>`. This intentionally models a spritesheet view over one image, not a runtime packing allocator with `add_image_to_atlas` / `upload_atlas`.
- `create_atlas` accepts a still-loading `Image`. `atlas_region` validates non-zero rectangles immediately; if the source image is already ready, it also validates bounds synchronously. If the source image is still loading, the region is created in a pending-validation state.
- During `Renderer::prepare()`, pending atlas regions validate once when their source image becomes ready or failed. A valid region becomes drawable; an out-of-bounds region or failed source image becomes a stable failed/non-drawable `AtlasRegion`. Expose this with `AtlasRegion::is_ready() -> bool`, `AtlasRegion::is_failed() -> bool`, `AtlasRegion::error() -> Option<String>`, and `AtlasRegion::rect() -> AtlasRegionRect`; `AtlasRegion` does not implement `AssetHandle` in this slice. Failed-region validation must not panic, must not return a repeating host-runner prepare error, and must not expose backend handles.
- Drawing a sprite whose source atlas region is pending or failed renders nothing for that frame. Once a pending region validates successfully, the same retained sprite draws without game-side recreation.
- Extend `SpriteSource` to `Image(Image)` and `AtlasRegion(AtlasRegion)` in this slice. Keep indexed-image and palette behavior out of implementation scope until planned, but do not remove or preclude the constitution's eventual `PaletteVariant` source variant.
- Extend `SpriteMutation::set_source` and retained sprite storage so changing a sprite from one atlas region to another is the normal animation mechanism.
- Change the hidden render extraction path from whole-image-only `RenderSprite` to include the texture image handle, source pixel rectangle, destination dimensions derived from the region size and sprite scale, and color modulation. Whole-image sprites use a full-image source rectangle.
- Keep draw ordering unchanged: `(layer.priority, item.z, insertion_order)`. Atlas regions must not introduce a second ordering path.
- Preserve the current no-destroy asset model: do not add `destroy_atlas` or `destroy_atlas_region`.
- Add unit tests for atlas/region refcount behavior where observable, region rectangle validation, ready-image bounds errors, pending-region validation during `Renderer::prepare()`, stable failed/non-drawable region behavior, failed region diagnostics, rendering extraction for full images and valid atlas regions, source mutation from one region to another, stale item behavior, and unchanged draw ordering.

In `crates/engine-wasm`:

- Reuse the existing texture cache keyed by the source `Image` id. Atlas regions should not upload duplicate textures; multiple regions from one atlas share the sheet texture.
- Update `BrowserGl::draw_sprite` to build vertex positions from the render sprite's destination size and UV coordinates from the source pixel rectangle divided by the source image dimensions.
- Keep source image pixels and atlas source rectangles in CPU-owned core data so backend texture caches can be cleared and recreated after graphics reset. The wasm texture cache should remain derivable from current render extraction, not from backend-only atlas state.
- Preserve WebGL1/GLES2-compatible behavior from plan `0002`: no VAO requirement, no mipmaps for non-power-of-two textures, `CLAMP_TO_EDGE`, nearest filtering, explicit `UNPACK_ALIGNMENT`, and existing alpha blending.
- Keep all WebGL and browser types inside `engine-wasm`. `engine-core` should expose only pure Rust handles, rectangles, and render extraction data.

In `crates/engine`:

- Re-export `Atlas`, `AtlasRegion`, and `AtlasRegionRect` through `engine::prelude::*` so examples and games can use the public API without backend imports.

In `examples/`:

- Add a platform-neutral `examples/sprite-animation` crate that imports only `engine::prelude::*` and calls `engine::run!(SpriteAnimation)`.
- Use an existing committed Kenney spritesheet PNG under `examples/assets/kenney-new-platformer-pack/spritesheets/`. The example may consult the adjacent Kenney XML while being authored, but it must hard-code frame rectangles in Rust and must not parse XML, JSON, RON, or any other metadata at runtime in this slice.
- In `new`, load the spritesheet through `ctx.assets.load_image`, create an `Atlas` from the sheet image, create a small fixed set of `AtlasRegion` frames, create one sprite from the first region, and store the atlas plus regions in game state. The sprite renders nothing until the sheet is ready and the regions validate.
- In `frame`, advance a simple timer using `ctx.dt` and call `SpriteMutation::set_source(SpriteSource::AtlasRegion(next_frame.clone()))` when the frame index changes. Keep the example focused on animation; input and audio are not required even though the existing runtime supports them.
- Add the crate to the workspace, start the Rust source with a `//!` one-line summary that matches `[package.metadata.example].description`, include the same per-host support flags used by current examples with comments for every `false` flag, update `examples/README.md`, and update `examples/wasm/README.md` only if the smoke instructions need another package/path example.
- Continue using the shared `examples/wasm/` shell. Do not add per-example HTML, generated wasm-bindgen output, or host-specific game logic.

In specs and tracking docs:

- Update every affected `spec/references/game-engine-guide.md` section so the guide matches the chosen image-backed explicit-rectangle atlas API and the failed-region readiness policy. At minimum this includes §3.3, the selected renderer signatures in §6, `AtlasRegionRect`, `AtlasRegion::is_ready`, `AtlasRegion::is_failed`, `AtlasRegion::error`, `AtlasRegion::rect`, resource-readiness text that currently describes renderer-created handles as directly ready, sprite drawing behavior for pending/failed atlas regions, and any summary/API text that still describes packing-style `add_image_to_atlas` / `upload_atlas`. The current guide text sketches a packing-style API; this plan deliberately narrows the first atlas slice to a spritesheet view.
- During implementation, update `spec/backlog.md` so `Advanced 2D Renderer Features` is either marked `Planned in 0005` before work finishes or narrowed after merge to the remaining deferred renderer items: indexed images, palette variants, meshes, text, clipping, cameras, batching, and any future packing atlas.
- Update `spec/roadmap.md` after implementation so the recommended-next-plan section no longer points at completed atlas/animation work.

Out of scope:

- External spritesheet metadata parsing, including Kenney XML, TexturePacker JSON, Aseprite JSON, RON, or a custom on-disk atlas format.
- Runtime atlas packing, `add_image_to_atlas`, repacking, padding/bleed handling, or `upload_atlas` as a public step.
- A reusable animation helper API, animation clips, playback graphs, state machines, or serialized animation assets.
- Indexed images, palette variants, meshes, text/HUD rendering, cameras, clipping, blend modes beyond current sprite behavior, and batching optimization beyond shared texture reuse.
- Native, mobile, and libretro visible runtime rendering. Their crates must continue to compile honestly, but wasm is the visible runtime proof in this leaf.

## Child Plans

None. This is a leaf plan.

## Verification

- `cargo fmt --all --check`
- `cargo test --workspace`
- `cargo check --workspace`
- `cargo check -p engine-native`
- `cargo check -p engine-mobile`
- `cargo check -p engine-libretro`
- `cargo check --target wasm32-unknown-unknown -p engine-wasm`
- `cargo check -p sprite-animation`
- `cargo check --target wasm32-unknown-unknown -p sprite-animation`
- `cargo check -p sprite-animation --features libretro`
- `cargo check --workspace --features libretro`
- If an Android or iOS Rust target is installed locally, also run a target-specific mobile compile check such as `cargo check --target aarch64-linux-android -p engine` and `cargo check --target aarch64-linux-android -p sprite-animation`; otherwise record that mobile was checked through the compile seam only.
- Unit tests for atlas rectangle validation, ready-image region bounds, pending-region validation during `Renderer::prepare()`, invalid pending regions becoming stable failed/non-drawable regions with diagnostics, failed source images making dependent pending regions fail, render extraction UV/source rectangles for full images and valid atlas regions, source mutation between regions, unchanged retained draw ordering, stale item errors, and no duplicate load request for the spritesheet image.
- Inspect `spec/references/game-engine-guide.md`, `spec/backlog.md`, and `spec/roadmap.md` changes to confirm they match the implemented scope and do not leave the completed roadmap recommendation stale.
- Inspect `examples/sprite-animation` to confirm the source `//!` summary matches `[package.metadata.example].description`, every `false` host flag has a rationale comment, frame rectangles are hard-coded in Rust, and no XML/JSON/RON parser or runtime spritesheet metadata dependency was added.
- Simulate or unit-test clearing backend texture-cache state and confirm atlas-region sprites can be redrawn from CPU-owned source image data and rectangles after the cache is rebuilt.
- Build the platform-neutral example into the shared wasm shell:
  - `cargo build --target wasm32-unknown-unknown -p sprite-animation`
  - `wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/sprite_animation.wasm`
  - `python3 -m http.server 3000 --bind 0.0.0.0 --directory .`
- Open `http://localhost:3000/examples/wasm/` and confirm the canvas clears, the spritesheet is fetched from `/examples/assets/...`, one animated sprite cycles through atlas regions without console errors, no duplicate texture uploads occur for different regions of the same sheet, and the example source contains no platform `cfg` or browser imports.
