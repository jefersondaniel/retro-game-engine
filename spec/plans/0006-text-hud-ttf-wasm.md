---
id: 0006
title: Text and HUD TTF Wasm Slice
layer: framework
locked_decisions:
  - "Runtime target scope: wasm-visible TTF text while native, mobile, and libretro remain compile seams"
  - "Text source: Kenney TTF fonts through a fontdue-backed TTF pipeline first, bitmap fonts later"
  - "Public text and font API shape: Assets::load_ttf, Renderer::create_ttf_font(TtfFontData), retained text items, and basic layout helpers"
  - "Glyph pipeline shape: shared glyph metrics, atlas pages, and render-quad extraction reusable by future bitmap fonts"
  - "External dependency: add fontdue as the first TTF parser/rasterizer"
  - "Example strategy: add a neutral text-hud example using committed Kenney Fonts assets"
---

# Text and HUD TTF Wasm Slice

## Context

The wasm-first MVP can now show retained sprites, atlas regions, input, and audio, but it still cannot draw score text, debug state, loading diagnostics, or browser prompts. The roadmap names Text and HUD as the recommended next plan because text is the next visible primitive needed to make `engine-wasm` feel like a real runtime while preserving platform-neutral game code.

This plan implements the first efficient TTF-backed text path using the newly imported Kenney Fonts package under `examples/assets/kenney-fonts/`. The design is anchored in the guide's text contract in `spec/references/game-engine-guide.md` §3.10, the renderer model in guide §3.3-§3.5 and §6, the loading model in guide §1 "Loading: Submit-and-Forget", Godot's reusable glyph/atlas draw path in `spec/references/godot-rendering.md` §9-§10, Macroquad's small-engine `fontdue` and glyph-atlas precedent in `spec/references/macroquad.md` §6.2 and §6.5, `spec/patterns/platform-neutral-examples.md`, and `spec/patterns/split-large-source-files.md`.

The plan deliberately starts with TTF rendering because the user selected Kenney Fonts and TTF as the next slice. It should still shape the internals so a later bitmap-font plan can reuse text items, glyph metrics, glyph atlas/page abstractions, render-quad extraction, draw ordering, and wasm texture upload paths rather than introducing a second text renderer.

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | Runtime target scope: wasm-visible TTF text while native, mobile, and libretro remain compile seams | Wasm visible, others compile | Produces the needed browser-visible HUD primitive now without pretending sibling host runners have visible rendering yet. |
| 2 | Text source: Kenney TTF fonts through a fontdue-backed TTF pipeline first, bitmap fonts later | TTF first | Uses the newly committed Kenney Fonts assets while keeping bitmap-font implementation deferred behind reusable glyph internals. |
| 3 | Public text and font API shape: Assets::load_ttf, Renderer::create_ttf_font(TtfFontData), retained text items, and basic layout helpers | Add layout helpers | Basic alignment and max-width wrapping are useful for HUD/prompts now, while shaping, rich text, and UI layout stay out of scope. |
| 4 | Glyph pipeline shape: shared glyph metrics, atlas pages, and render-quad extraction reusable by future bitmap fonts | Shared quads | Avoids a TTF-only renderer path and lets future bitmap fonts feed the same glyph placement and draw extraction model. |
| 5 | External dependency: add fontdue as the first TTF parser/rasterizer | fontdue | Pure-Rust `fontdue` matches the small-engine reference and avoids host-specific font stacks. |
| 6 | Example strategy: add a neutral text-hud example using committed Kenney Fonts assets | Add `text-hud` | Keeps the text proof focused and platform-neutral instead of expanding an already multi-feature demo. |

## Proposed Approach

In assets and dependencies:

- Keep the downloaded Kenney Fonts package committed at `examples/assets/kenney-fonts/` with `License.txt` beside the `Fonts/` directory, and keep `examples/assets/README.md` listing the pack as CC0.
- Add `fontdue` to `[workspace.dependencies]` and `crates/engine-core/Cargo.toml`, keeping feature/default-feature choices portable to wasm, native, mobile, and libretro. Do not add FreeType, HarfBuzz, ICU, fontconfig, browser font APIs, or system-font discovery in this slice.
- Extend the default load contract with `AssetKind::Font`, `LoadedAsset::Font`, and `Assets::load_ttf(path) -> Font`, deduplicated by `(path, Font)` just like image and sound loads. Add `decode_font_data(path, bytes)` for `.ttf` only, parsing or validating with `fontdue` off the game thread before completion is sent back to `Assets`.
- Add `FontData` / `TtfFontData` as pure Rust loader payloads. Backend-native browser font handles must not appear in `engine-core`, `engine-wasm`, or public game APIs.

In `crates/engine-core`:

- Split text/font responsibilities out of the current renderer monolith per `spec/patterns/split-large-source-files.md`. Keep `renderer.rs` focused on retained renderer orchestration and add cohesive modules such as `font.rs` and `text.rs`, each with a `//!` orientation comment. Avoid pushing `renderer.rs` past the point where layers, sprites, atlases, fonts, text items, and extraction all live in one difficult-to-scan file.
- Add a refcounted `Font` handle consistent with the constitution's asset model. A loaded TTF font starts pending, moves through installing, becomes ready after parsed font data is installed into the renderer, and exposes the same readiness shape as existing loadable handles: `is_ready()`, `is_loading()`, and `error() -> Option<String>`.
- Add `Renderer::create_ttf_font(data: TtfFontData) -> anyhow::Result<Font>` as the low-level in-memory/test fixture path. `TtfFontData` is a parsed pure-Rust payload; default `Assets::load_ttf` parsing must happen off the game thread through the loader path. Do not keep the current guide sketch's reader-based `TtfFontDesc` API in this slice unless this locked decision is reopened.
- Add retained text items as ID-based runtime items: `Renderer::create_text(TextInit) -> anyhow::Result<ItemId>`, `Renderer::update_text(ItemId, TextMutation) -> anyhow::Result<()>`, and existing `Renderer::destroy_item` support. Stale text item updates return `Err(StaleHandle)` and layer destruction cascades over text items the same way it does over sprites.
- Define the first public text API surface as `TextInit { text: String, font: Font, font_size: u32, layer: LayerId, z: i32, position: (f32, f32), color: Color, options: TextOptions }` plus `TextMutation` setters for text/font/font_size/z/position/color/options. Add `TextOptions { align: TextAlign, max_width: Option<f32> }` with `TextAlign::{Left, Center, Right}`. Do not add vertical alignment, rich layout containers, multiple spans, fallback fonts, or UI widgets in this slice.
- Implement TTF layout as one Unicode scalar value to one glyph lookup, with explicit newline support and simple max-width wrapping at whitespace when `TextOptions::max_width` is `Some`. Apply `fontdue` metrics and advance data; skip or substitute unsupported glyphs consistently and test the behavior. Kerning, ligatures, OpenType shaping, fallback chains, locale-aware line breaking, hyphenation, ellipsis, and BiDi/RTL are out of scope.
- Introduce internal reusable text primitives that a future bitmap font plan can feed without changing retained text item behavior: `GlyphKey { font_id, size, codepoint }`, `GlyphMetrics`, `GlyphPlacement`, `GlyphBitmap`, `GlyphAtlasPage`, and a render extraction shape that emits textured glyph quads independent of whether the glyph came from TTF rasterization or a pre-authored bitmap-font atlas region.
- Implement a CPU-owned glyph atlas page allocator for TTF rasterization. Start with a simple shelf or row allocator with padding, fixed initial page size, page growth through additional pages rather than repacking, and CPU pixel mirrors for reset safety. Store coverage as white RGBA with alpha coverage so the existing color modulation shader path can tint text.
- Cache rasterized glyphs by `(font, font_size, codepoint)` so `TextMutation::set_text` and repeated HUD redraws reuse atlas entries. Do not rasterize every frame once a glyph is cached. Tests should prove a second text item sharing the same font/size/glyph reuses the cached glyph.
- Generalize hidden render extraction from `RenderSprite`-only to a shared `RenderQuad` or equivalent that can represent both sprite quads and glyph quads with a texture source, source rectangle, destination rectangle, color, and the existing `(layer.priority, item.z, insertion_order)` sort key. Preserve insertion order for text items and ensure glyphs within one text item preserve string order while the item as a whole participates in normal retained draw ordering.
- Keep glyph atlas CPU mirrors and text item state in `engine-core`; wasm and future hosts should derive GPU state from extraction output, not own text layout state.

In `crates/engine-wasm`:

- Update `BrowserGl` to draw extracted quads instead of sprites only. Reuse one textured-quad shader path for sprites and text glyphs where possible.
- Extend the texture cache to support both immutable image textures and mutable glyph atlas page textures. Cache glyph pages by page id and version; upload a page once, then use `texSubImage2D` or full-page re-upload when the CPU page version changes. Keep WebGL types in `engine-wasm` only.
- Preserve current WebGL1/GLES2-compatible constraints: no VAO requirement, `CLAMP_TO_EDGE`, alpha blending, explicit `UNPACK_ALIGNMENT`, and no required texture arrays or instancing. TTF text should work on WebGL1 fallback as well as WebGL2.
- Keep nearest filtering for sprite textures as it exists today. For TTF glyph atlas pages, choose filtering deliberately in implementation: linear filtering is acceptable for grayscale antialiased TTF glyphs, but the choice must not force future bitmap font pages to use linear filtering. Represent filtering as backend-private texture metadata or another internal texture-source property if needed.
- Ensure graphics-reset behavior can rebuild glyph page textures from CPU-owned atlas pixels and versions.

In `crates/engine`:

- Re-export `Font`, `TextAlign`, `TextInit`, `TextMutation`, and `TextOptions` through `engine::prelude::*` so examples and games do not import `engine-core` directly.

In examples:

- Add a platform-neutral `examples/text-hud` crate that imports only `engine::prelude::*` and calls `engine::run!(TextHud)`.
- Use `ctx.assets.load_ttf("examples/assets/kenney-fonts/Fonts/Kenney Pixel.ttf")` or another committed Kenney face chosen during implementation. Keep the path workspace-relative like the existing examples; do not use browser-native fonts, CSS, canvas text, or a host-specific font API.
- In `new`, create one or more retained text items for a score/debug HUD and a short prompt. In `frame`, update at least one text item periodically with `TextMutation::set_text` so the example proves cheap retained updates and glyph cache reuse.
- Add the crate to the workspace, start the Rust source with a `//!` one-line summary matching `[package.metadata.example].description`, include per-host metadata flags with comments for every `false`, update `examples/README.md`, and update `examples/wasm/README.md` only if the smoke instructions need another package/path example.
- Continue using the shared `examples/wasm/` shell. Do not add per-example HTML, generated wasm-bindgen output, or host-specific game logic.

In specs and tracking docs:

- Update `spec/references/game-engine-guide.md` so the text section matches the implemented TTF-first API exactly. If this slice omits bitmap public creation even though the current guide sketches it, mark bitmap font support as future work rather than leaving stale examples that do not compile.
- Update guide sections for loading/default loaders, renderer signatures, resource readiness, retained text item lifecycle, extraction behavior, draw ordering, and graphics reset safety.
- Update `spec/backlog.md` during implementation: mark the font portion of `Full Default Loader Coverage` planned/partially consumed, and narrow `Advanced 2D Renderer Features` after implementation to the remaining renderer items: indexed images, palette variants, meshes, bitmap fonts, clipping, cameras, batching beyond shared glyph/sprite texture reuse, and any future packing atlas.
- Update `spec/roadmap.md` after implementation so the recommended-next-plan section no longer points at unstarted Text and HUD work.

Out of scope:

- Bitmap font public API or BMFont/XML/JSON/text metadata parsing in this slice, even though the internal glyph path should be reusable by that future work.
- FreeType, HarfBuzz, ICU, browser `FontFace`, CSS/canvas text, system-font fallback, font collections, variable-font axes, color emoji, MSDF, outlines, shadows, rich text, multi-font spans, complex shaping, BiDi/RTL, locale-aware line breaking, hyphenation, ellipsis, text input, IME, and a UI widget/layout system.
- Native, mobile, and libretro visible runtime text output. Their crates must continue to compile honestly and retain framework text state through the same public API, but wasm is the visible runtime proof in this leaf because those host runners remain compile seams.
- A general visual-regression or screenshot testing system. Keep verification command-based and manual-browser-visible for now.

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
- `cargo check -p text-hud`
- `cargo check --target wasm32-unknown-unknown -p text-hud`
- `cargo check -p text-hud --features libretro`
- `cargo check --workspace --features libretro`
- `cargo tree -p engine-core` or equivalent inspection to confirm the `fontdue` addition does not pull in system font, FreeType, browser, or host-specific dependencies.
- If an Android or iOS Rust target is installed locally, also run a target-specific mobile compile check such as `cargo check --target aarch64-linux-android -p engine` and `cargo check --target aarch64-linux-android -p text-hud`; otherwise record that mobile was checked through the compile seam only.
- Unit tests for `Assets::load_ttf` deduplication by `(path, Font)`, unsupported font extension failure, ready/failed font state, low-level in-memory TTF creation from a committed or generated test fixture, glyph rasterization cache reuse, atlas page allocation and padding, page version increments on new glyph uploads, retained text creation on pending fonts, non-drawable pending/failed text behavior, text mutation, basic left/center/right alignment, max-width whitespace wrapping, layer destruction cascading over text items, stale text item errors, unchanged sprite/text draw ordering, and glyph order inside one text item.
- Unit or host-side tests that clear backend texture-cache state and confirm text glyph pages can be redrawn from CPU-owned atlas pixels after cache rebuild.
- Inspect `spec/references/game-engine-guide.md`, `spec/backlog.md`, and `spec/roadmap.md` changes to confirm they match the implemented TTF-first scope and do not leave stale bitmap-font or roadmap claims.
- Inspect `examples/text-hud` to confirm the source `//!` summary matches `[package.metadata.example].description`, every `false` host flag has a rationale comment, the example uses only `engine::prelude::*`, and the font path is workspace-relative and points at committed Kenney assets under `examples/assets/kenney-fonts/`.
- Build the platform-neutral example into the shared wasm shell:
  - `cargo build --target wasm32-unknown-unknown -p text-hud`
  - `wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/text_hud.wasm`
  - `python3 -m http.server 3000 --bind 0.0.0.0 --directory .`
- Open `http://localhost:3000/examples/wasm/` and confirm text appears after the Kenney TTF loads, at least one HUD text item updates without visible stutter, repeated glyphs share atlas/cache state, no browser font APIs are used, no duplicate TTF load requests occur for the same path, and no console errors occur.
