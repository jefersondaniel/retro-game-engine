---
id: 0017
title: Add Bitmap Fonts and MUGEN Font Example
layer: framework
locked_decisions:
  - "Public font model: keep one Font handle and retained Text item path for TTF and bitmap fonts"
  - "Public font payload API: keep FontData internal while exposing TtfFontData, BitmapFontData, and named builder/domain types"
  - "Bitmap font construction scope: add Renderer::create_bitmap_font(BitmapFontData) without adding a built-in path loader shortcut"
  - "MUGEN format scope: support legacy FNT v1 in the example while deferring SFF-backed FNT v2"
  - "Palette semantics for bitmap font pages: choose alpha-mask text, preserved palette color text, or both"
  - "Bitmap font sizing semantics: map TextInit::font_size_px to deterministic scale from the fixed bitmap glyph/image height"
  - "Parser dependency policy: use no new parsing/decompression dependencies unless a child plan gates a specific crate"
  - "Example asset fixture strategy: copy only f-6x9f.fnt from the noncommercial reference repository"
  - "Runtime target scope: wasm-visible bitmap-font example while native, mobile, and libretro remain compile seams"
---

# Add Bitmap Fonts and MUGEN Font Example

## Context

The current text stack intentionally stopped at TTF: `Font` is store-backed, retained `Text` items draw through shared glyph atlas pages, and `spec/references/game-engine-guide.md` §3.10 says bitmap fonts should later feed the same glyph metrics / atlas page / render-quad path instead of creating a second text renderer. The roadmap and backlog still list bitmap fonts as deferred under Text and HUD / Advanced 2D Renderer Features. This plan consumes that deferred slice by adding generic bitmap font data to the framework and a M.U.G.E.N-style example that renders bitmap text from indexed glyph data.

The user-provided references split into two related formats. `godot-mugen-data` commit `0cc44f3e96443c967d8ae733326f741d9cfdccc6` contains `font/f-6x9f.fnt`, a legacy Elecbyte FNT v1-style binary whose header is `ElecbyteFnt` and whose text block embeds `[Def]` / `[Map]` glyph metadata plus PCX image data. The SFF-backed M.U.G.E.N v2 shape is represented by `font/f-6x9.def`, which declares `[FNT v2]`, `Type = bitmap`, `Size = 5,8`, `Spacing = 1,1`, and `File = f-6x9.sff`; `font/f-6x9.sff` stores indexed glyph sprites and one palette. The `libretro-core-rs` diagnostic text implementation at commit `05b97cae83b2fa8fabbcb63381718d1e455e2de8`, `crates/libretro-diagnostics/src/diagnostic_text.rs`, is a useful defensive parser/materializer reference for FNT v1 header/text parsing, PCX RLE decoding, and explicit bitmap scaling, but its direct GL overlay and white-alpha diagnostic color policy should not be copied into this retained renderer.

Relevant anchors are `spec/constitution.md` §§3-6 and §8, guide §3.1 for indexed images/palette variants, guide §3.10 for text and bitmap-font future work, guide §6 for loading and renderer signatures, guide Appendix A.1-A.2 for M.U.G.E.N helper-owned parsing and palette materialization, `spec/references/godot-rendering.md` §10 for treating bitmap fonts as pre-populated font glyph/page data with the same draw path as TTF, `spec/references/macroquad.md` §6.5 for simple glyph atlas/cache precedent, `spec/patterns/batch-compatible-2d-quads.md`, `spec/patterns/readable-game-facing-api.md`, `spec/patterns/platform-neutral-examples.md`, and `spec/patterns/split-large-source-files.md`. Existing plans `0006`, `0007`, `0013.01`, and `0015` are direct predecessors: they established retained text, text quality controls, CPU-only indexed-to-RGBA conversion, and custom loader/helper materialization.

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | Public font model: keep one Font handle and retained Text item path for TTF and bitmap fonts | One `Font` / `Text` path | Reuses the existing retained text API and avoids a parallel bitmap-specific item family. |
| 2 | Public font payload API: keep FontData internal while exposing TtfFontData, BitmapFontData, and named builder/domain types | Named public builders, internal payload | Keeps game/helper code readable while avoiding a broad public `FontData` enum commitment. |
| 3 | Bitmap font construction scope: add Renderer::create_bitmap_font(BitmapFontData) without adding a built-in path loader shortcut | `create_bitmap_font` only | Bitmap font file formats are format-specific; helpers/examples should parse and materialize generic bitmap font data. |
| 4 | MUGEN format scope: support legacy FNT v1 in the example while deferring SFF-backed FNT v2 | FNT v1 only | The selected fixture is `f-6x9f.fnt`; SFF-backed `.def + .sff` work remains a follow-up. |
| 5 | Palette semantics for bitmap font pages: choose alpha-mask text, preserved palette color text, or both | Preserve palette colors only | M.U.G.E.N bitmap fonts may carry authored palette colors; use `TextInit::color(Color::WHITE)` to preserve them. |
| 6 | Bitmap font sizing semantics: map TextInit::font_size_px to deterministic scale from the fixed bitmap glyph/image height | Scale from FNT v1 glyph height | Matches the diagnostic reference's explicit bitmap scale model while fitting the existing `font_size_px` API. |
| 7 | Parser dependency policy: use no new parsing/decompression dependencies unless a child plan gates a specific crate | No new dependencies | The FNT v1/PCX slice is small enough for a targeted parser and avoids adding dependency risk now. |
| 8 | Example asset fixture strategy: copy only f-6x9f.fnt from the noncommercial reference repository | Copy `f-6x9f.fnt` only | Follows the requested fixture while limiting noncommercial asset import to the one needed file plus provenance. |
| 9 | Runtime target scope: wasm-visible bitmap-font example while native, mobile, and libretro remain compile seams | Wasm visible, others compile | Provides browser-visible proof while keeping sibling host runners honest as compile seams. |

## Proposed Approach

Implement this as a parent framework plan with child leaves. The parent locks the expensive choices: one public `Font`/`Text` model, public bitmap font data vocabulary, loader scope, M.U.G.E.N format scope, palette/color behavior, bitmap sizing, parser dependencies, fixture licensing, and runtime target scope. The children should cover (1) generic bitmap font data and retained text integration, (2) backend texture/upload/reset behavior, and (3) the legacy M.U.G.E.N FNT v1 custom-loader example plus assets/docs. The parent itself is not directly implemented.

Add general bitmap font support to the engine core, and keep M.U.G.E.N FNT parsing in the example/helper layer. The selected example imports only `f-6x9f.fnt`, the legacy Elecbyte FNT v1 binary with embedded PCX image data and text metadata. Do not add `BitmapText`, a M.U.G.E.N-specific engine API, GPU palette lookup shaders, browser canvas text, direct GL overlay rendering, SFF parsing, or a second draw pipeline.

For generic font data and module boundaries:

- Replace the current `pub type FontData = TtfFontData` alias with an internal engine font payload such as `pub(crate) enum FontPayload { Ttf(TtfFontData), Bitmap(BitmapFontData) }`, preserving the public `Font` handle type. Do not expose a broad public `FontData` enum in this plan; the public payload APIs remain `TtfFontData` and `BitmapFontData` plus their named construction types.
- Keep `crates/engine-core/src/font.rs` as the `Font` handle/facade. Move payload details into cohesive modules such as `crates/engine-core/src/font/ttf.rs` and `crates/engine-core/src/font/bitmap.rs`, or sibling files if the existing module shape makes that cleaner. Re-export `TtfFontData`, `BitmapFontData`, `BitmapFontPageData`, `BitmapGlyph`, and related public domain types from the facade. Keep internal `FontPayload` private to engine-core. Add `//!` orientation comments and keep validation tests next to the bitmap module.
- Add a public bitmap construction vocabulary with named types, not anonymous tuples or mutable-field init. The intended shape is close to:

```rust
let page = BitmapFontPageData::indexed(
    BitmapFontPageId::new(0),
    UVec2::new(width, height),
    indices,
    Palette::from_colors(colors)?,
    BitmapFontColorMode::PreservePalette {
        mask: MaskPolicy::Index0Transparent,
        modulation: PaletteTextModulation::MultiplyTextColor,
    },
)?;

let metrics = BitmapFontMetrics::native_glyph_height_px(8).line_gap_px(1.0);
let data = BitmapFontData::builder(metrics)
    .default_advance_px(6.0)
    .space_advance_px(6.0)
    .page(page)
    .glyph(
        BitmapGlyph::new('A')
            .page(BitmapFontPageId::new(0))
            .source_rect(BitmapGlyphRect::xywh(x, y, width, height)?)
            .offset_px(Vec2::ZERO)
            .advance_px(6.0),
    )
    .duplicate_glyphs(DuplicateGlyphPolicy::Reject)
    .build()?;
```

- The exact names can be refined by the child plan, but it must preserve the locked API intent: named metrics, named page ids, named source rects, named offsets/advances, explicit duplicate policy, and explicit color mode. Public bitmap font builders must not expose TTF dynamic atlas internals such as `GlyphAtlasTexture`, TTF cache page indices, or renderer `AtlasRegion` resources.
- Keep `TtfFontData::from_bytes` unchanged for TTF call sites except for wrapping it into `FontPayload::Ttf` internally.
- Add validation on `BitmapFontData::build()` or equivalent: non-zero base glyph/line metrics, non-empty pages, valid page references, glyph rectangles inside pages, checked dimensions and buffer lengths, finite advances/offsets, and deterministic duplicate-glyph handling.
- Represent bitmap pages as pure Rust CPU data only. For RGBA pages, store `ImageData`-like bytes. For indexed pages, accept indices plus `Palette` and a font-specific `BitmapFontColorMode`, then convert to CPU RGBA during construction or renderer install so the constitution's CPU-only indexed-to-RGBA rule remains true.
- Make palette/color intent visible at construction. For this parent decision, indexed font pages preserve palette colors. Use explicit vocabulary such as `BitmapFontColorMode::PreservePalette { mask, modulation: PaletteTextModulation::MultiplyTextColor }`. `TextInit::color(Color::WHITE)` preserves source palette colors; other text colors multiply/modulate those colors through the normal glyph quad color path. The alpha-mask/white-glyph mode remains out of scope unless a child escalates a parent decision change.

In `crates/engine-core/src/resources.rs`, `crates/engine-core/src/renderer/install.rs`, and the renderer font APIs:

- Store `FontState::Ready(FontPayload)` / `Installing(FontPayload)` or an equivalent internal enum instead of TTF-only payloads. Preserve store-backed handle semantics, owner-side status/error behavior, stale handle checks, and explicit `Renderer::unload_font` behavior if present.
- Add `Renderer::create_bitmap_font(data: BitmapFontData) -> anyhow::Result<Font>` as the synchronous in-memory/helper materialization path. This mirrors `Renderer::create_ttf_font(TtfFontData)` and is the core framework API for custom format parsers.
- Keep `Assets::load_ttf` and default TTF loading unchanged. Do not add `Assets::load_bitmap_font` or register M.U.G.E.N/BMFont as a framework default loader in this slice unless Decision 3 changes scope. Bitmap font file formats have no universal default equivalent to TTF.
- If the hidden `LoadedAsset::Font` and renderer install path need to route bitmap fonts later, generalize them to the internal `FontPayload` now but only register TTF as the built-in loader. The custom M.U.G.E.N loader in the example should load pure FNT v1 data through `Assets::load::<MugenFntV1Data>()`, then call `create_bitmap_font` once on the game thread after that asset is ready.
- Keep structural font validation in the bitmap module and backend-cap validation in renderer install. Add a concrete helper such as `validate_font_payload_for_renderer(&FontPayload, RendererBackendCaps)` or `validate_bitmap_font_pages_for_renderer(&BitmapFontData, RendererBackendCaps)`, called by both `Renderer::create_bitmap_font` and hidden font install paths.
- Validate bitmap font page dimensions against active `RendererBackendCaps::max_texture_size` before a retained font becomes ready. On graphics reset, if refreshed caps are lower than an existing bitmap page, mark the affected font/page failed or non-drawable with a clear diagnostic rather than panicking or leaking backend upload errors.
- Treat `Renderer::create_bitmap_font` as synchronous O(total page pixels + glyph count) materialization. Child plans must state byte/page-count limits or fixture limits, use checked arithmetic before allocation, convert indexed pages exactly once into retained CPU RGBA mirrors, and document that large fonts should be materialized during loading/pre-fight screens rather than repeatedly in steady-state gameplay.

In `crates/engine-core/src/text.rs` and `crates/engine-core/src/text/render.rs`:

- Keep `TextInit`, `TextMutation`, `TextOptions`, `TextAlign`, `TextSnap`, `TextureFilter`, and retained `TextItem` as the one public text API.
- Refactor TTF-specific layout and glyph retrieval behind a font-agnostic internal path. A practical shape is a private pure layout/glyph provider module, such as `crates/engine-core/src/text/layout.rs`, that exposes line metrics, glyph advance, offset, source rect/page, and optional kerning. Add a fake provider for layout tests so wrapping, alignment, missing-glyph, and default-advance behavior can be tested without `fontdue`, FNT/PCX parsing, a renderer, or a browser.
- Move text render state out of `renderer.rs`: add a cohesive module such as `crates/engine-core/src/text/render_state.rs` owning `glyph_cache`, dynamic TTF atlas pages, bitmap font page snapshots/ids, page revisioning, and prepare/render helpers. `Renderer` should hold a `TextRenderState` field and delegate text preparation/extraction. Move `GlyphAtlasPage` out of `text.rs` if needed so public text API, layout, and page storage stay separable.
- Update layout cache keys so bitmap fonts do not collide with TTF glyph cache entries and so bitmap line layout invalidates on text, font handle, `font_size_px`, max width, and bitmap sizing policy.
- For bitmap fonts, treat spaces through the font's declared default advance and spacing even when no visible glyph exists. Missing glyphs should skip drawing but advance deterministically according to the default policy chosen during implementation.
- Apply Decision 6 by deriving scale from explicit glyph/image height metrics: `scale = TextInit::font_size_px as f32 / BitmapFontMetrics::native_glyph_height_px as f32`. For FNT v1, map `[Def] Size.y` to `native_glyph_height_px`, `Spacing.y` to vertical line spacing, and `Size.x + Spacing.x` to the default space/advance unless `[Map]` overrides a character. This follows the diagnostic reference's explicit `layout.scale` model while preserving the existing text API. The 1:1 case should be teachable as `.font_size_px(font.native_glyph_height_px())` or an example-local constant, not a magic value.
- Preserve the draw order invariant `(layer.priority, item.z, insertion_order, glyph_order)`. Bitmap glyphs must emit the same backend-neutral `RenderQuad`s as TTF glyphs and stay compatible with `spec/patterns/batch-compatible-2d-quads.md`.
- Keep bitmap pages in CPU mirrors sufficient for graphics reset. Use an explicit representation: either bitmap pages become immutable `GlyphAtlasTexture`-like pages with stable `{font_id, page_id, revision, dimensions, Arc<[u8]>}` snapshots, or add a dedicated `RenderTexture::BitmapFontPage { page, filter }`. Batch keys must include page identity/revision and filter, but not glyph id, codepoint, source rect, color, or font kind.
- Fold current text hot-path cleanup into the core child: avoid cloning line layout every frame, avoid cloning full `TextItem` for extraction, and emit text quads directly into the caller's primitive buffer rather than through a per-text temporary `Vec`. Verification should prove unchanged steady-state text extraction hits layout/glyph/page caches without avoidable heap churn.
- Avoid growing `renderer.rs` further. Renderer public methods may remain there, but bitmap-font internals, text render state, font install validation, and texture snapshot logic should live in cohesive modules with `//!` orientation comments per `spec/patterns/split-large-source-files.md`.

In `crates/engine-gl` and `crates/engine-wasm`:

- Reuse the existing textured-quad upload/draw path. Bitmap font pages should appear to host renderers as ordinary RGBA textures with stable ids and CPU snapshots, not as SFF/PCX/indexed data.
- Preserve WebGL/GLES-compatible texture setup: `CLAMP_TO_EDGE`, no mipmaps required, explicit `UNPACK_ALIGNMENT = 1`, `RGBA/UNSIGNED_BYTE` uploads, no required texture arrays, no instancing requirement, and no backend-native handles in `engine-core`.
- Respect `TextOptions::filter`, defaulting to `TextureFilter::Nearest` for bitmap-font examples. Pixel-perfect rendering remains a text/item option, not a hidden property of file format parsing.
- Ensure context reset rebuilds each unique ready bitmap font page once from CPU mirrors. Unchanged bitmap text must not re-upload pages across steady-state frames, and adjacent glyphs sharing one page/filter/draw state should batch like adjacent TTF glyph quads.

For the M.U.G.E.N bitmap font example:

- Add a platform-neutral example crate, preferably `examples/bitmap-font-mugen` so the feature reads as bitmap fonts first and M.U.G.E.N as the fixture/source. It imports only `engine::prelude::*` and uses one `Game` implementation. Follow `examples/README.md`, `examples/STYLE.md`, `examples/wasm/README.md`, `examples/assets/README.md`, and `spec/patterns/platform-neutral-examples.md`.
- Split the example by responsibility. Keep `src/lib.rs` focused on `Game`, loader registration, readiness polling, and retained text. Put parsing/materialization in modules such as `fnt_v1.rs`, `pcx.rs`, and `font_materialize.rs`; parser functions accept byte streams/slices and return pure data without `Renderer` or browser dependencies. Add `//!` orientation comments for non-trivial files.
- Register one example-local `MugenFntV1Loader` through `Game::loaders()`. The loader parses the selected `.fnt` bytes off the game thread/load pump into pure `MugenFntV1Data`: Elecbyte FNT header offsets/sizes, embedded PCX indexed pixels and palette, `[Def]` metrics, `[Map]` glyph ranges, and source provenance. It must not receive `Renderer`, use direct filesystem access, or parse in `Game::frame`.
- Implement only the FNT v1 parser depth required for `f-6x9f.fnt`: validate the `ElecbyteFnt` signature, checked PCX/text slices, 8-bit RLE PCX bounds, optional 256-color PCX palette, `[Def] Size`, `Spacing`, `Offset`, `Type`, and `[Map]` character records including hex tokens such as `0x5B`. Unsupported FNT/SFF/BMFont variants should fail clearly rather than broadening the parser silently. Per Decision 7, use no new dependencies.
- Materialize exactly once after the pure FNT v1 asset is ready: `ctx.assets.get(fnt_handle)?` yields parsed FNT v1 data, a helper converts it into `BitmapFontData` preserving the PCX palette colors, then game state calls `ctx.renderer.create_bitmap_font(...)` once and creates retained `Text` items using the returned `Font`. Steady-state frames should update text through `TextMutation`, not recreate fonts, rebuild pages, parse PCX/FNT data, or traverse source bytes.
- Demonstrate palette preservation visibly: render one label with `TextInit::color(Color::WHITE)` to show source palette colors, and optionally a second label with another color to demonstrate documented multiplication/modulation.
- Keep the example focused on bitmap text, not a full M.U.G.E.N HUD system. It can render strings such as `ROUND 1`, `K.O.`, score numbers, and a palette note over a simple background.
- Update workspace membership, `examples/README.md`, and any wasm smoke instructions if needed. Do not add per-example HTML, generated wasm-bindgen output, host-specific game logic, or direct browser font APIs. The example should follow existing cross-target feature conventions, including libretro checks when examples expose that feature pattern.

In shared example assets:

- Copy only `font/f-6x9f.fnt` into a new directory such as `examples/assets/mugen-fonts/f-6x9f/`, plus a local license/source note. Do not copy the entire `godot-mugen-data/font/` directory and do not copy `f-6x9.def` or `f-6x9.sff` in this plan. Use the pinned source commit `0cc44f3e96443c967d8ae733326f741d9cfdccc6`, record source URL, blob SHA `f7b45b7218945241a294045b80a058df86da7fc2`, and the README's Creative Commons Noncommercial license statement.
- Update `examples/assets/README.md` to list the new pack and its license/provenance.

In specs and tracking docs:

- Update `spec/references/game-engine-guide.md` §3.10 and §6 so bitmap fonts are no longer future-only. Document `BitmapFontData`, `Renderer::create_bitmap_font`, fixed-size scaling behavior, palette/color semantics, retained text reuse, and out-of-scope file formats.
- Update guide Appendix A.1 or add a short Appendix A font subsection showing M.U.G.E.N FNT v1 parsing as helper-owned parsing that materializes generic `BitmapFontData` through the renderer.
- Update `spec/backlog.md` to narrow `Advanced 2D Renderer Features` because generic bitmap font materialization and retained text integration are consumed. Update `Advanced Text Rendering` so bitmap-font integration is no longer listed as deferred after this plan, while preserving shaping, rich text, fallback fonts, complex layout, and richer typography gaps. Preserve `Full Default Loader Coverage` for framework-default non-TTF font loaders unless Decision 3 changes scope to add a default loader. Add or narrow deferred entries for broad BMFont formats, SFF-backed FNT v2, complete SFF coverage, runtime atlas packing, rich text, shaping, and native/mobile/libretro visible runtime polish as applicable.
- Update `spec/roadmap.md` only if this plan changes the Text and HUD or wasm MVP sequencing entries.

Out of scope:

- A separate `BitmapText` item, host-specific text renderer, immediate-mode diagnostic overlay, or direct GL drawing path.
- A framework-default M.U.G.E.N, BMFont, AngelCode, XML, JSON, FNT, PCX, or SFF loader unless Phase 4 changes scope. The first slice exposes generic bitmap font materialization and demonstrates one helper/example FNT v1 loader.
- SFF-backed FNT v2, complete FNT/PCX compatibility, complete SFF v1/v2 compatibility, all SFF compression modes, linked sprites, animations, shared palettes beyond what the chosen fixture requires, AIR/DEF character loading, or a full M.U.G.E.N HUD implementation.
- GPU palette lookup, palette textures/shaders, materials/custom shaders, runtime font atlas packing, MSDF bitmap fonts, rich text, multi-font spans, fallback fonts, complex shaping, BiDi/RTL, text input, IME, UI widgets, viewport/backing-store oversampling, and physical-pixel snapping.
- Visible native, mobile, and libretro runtime proof. Those hosts must continue to compile honestly through the same API while wasm provides the first visual smoke test.

## Child Plans

- [`0017.01-bitmap-font-core.md`](0017.01-bitmap-font-core.md) — implement public `BitmapFontData`, internal font payload shape, module splits, retained text layout/extraction integration, and core tests.
- [`0017.02-bitmap-font-rendering.md`](0017.02-bitmap-font-rendering.md) — implement renderer/backend texture identity, page caps, upload/rebuild behavior, batching, and hot-path performance checks.
- [`0017.03-bitmap-font-mugen-example.md`](0017.03-bitmap-font-mugen-example.md) — implement the M.U.G.E.N FNT v1 custom loader, `f-6x9f.fnt` fixture import, platform-neutral example, and docs/assets updates.

## Verification

- `cargo fmt --all --check`
- `cargo test -p engine-core`
- `cargo test -p engine-gl`
- `cargo test --workspace`
- `cargo check --workspace`
- `cargo check --workspace --features libretro`
- `cargo check -p engine-native`
- `cargo check -p engine-mobile`
- `cargo check -p engine-libretro`
- `cargo check --target wasm32-unknown-unknown -p engine-core`
- `cargo check --target wasm32-unknown-unknown -p engine-gl`
- `cargo check --target wasm32-unknown-unknown -p engine-wasm`
- `cargo check -p bitmap-font-mugen`
- `cargo check --target wasm32-unknown-unknown -p bitmap-font-mugen`
- `cargo check -p bitmap-font-mugen --features libretro`. If a child discovers this cannot hold, it must pause and escalate to a parent locked-decision amendment before changing the runtime scope.
- If Android or iOS Rust targets are installed locally, run target-specific checks such as `cargo check --target aarch64-linux-android -p engine-mobile` and the applicable example/umbrella crate check. If they are unavailable, record mobile target checks as `not available`; do not count host-default `engine-mobile` as Android/iOS proof.
- Unit tests for `BitmapFontData` validation: zero dimensions, page buffer length mismatch, invalid glyph page references, glyph rect bounds, duplicate glyph policy, finite metrics, default advance/space behavior, indexed page palette validation, mask policy conversion, preserved-palette RGBA output, and deterministic error messages for malformed data.
- Unit tests for TTF regression: existing `Assets::load_ttf`, `Renderer::create_ttf_font`, text layout, kerning, glyph cache reuse, atlas page versioning, text mutation, filter propagation, and pending/failed font behavior still work after the internal font payload is generalized.
- Unit tests for bitmap text layout/extraction: `TextInit::font_size_px` scale policy, left/center/right alignment, max-width wrapping with fixed bitmap advances, missing glyph behavior, `TextSnap` behavior, `TextureFilter::Nearest` propagation, layer/z/insertion ordering, glyph order inside one text item, no per-frame page conversion or FNT/PCX parsing after materialization, and allocation/cache-hit counters or equivalent evidence that unchanged steady-state text extraction avoids avoidable heap churn.
- Unit or host-side tests confirming bitmap font page textures rebuild from CPU mirrors after simulated context reset and that steady-state frames do not re-upload unchanged pages. Include oversized page rejection through fake backend caps and reset-to-lower-cap behavior.
- Batch/upload tests confirming adjacent glyphs on the same bitmap page/filter/draw state share a batch, interleaved pages split only at page boundaries, unchanged bitmap text does not re-upload pages across frames, and unload/destroy removes retained bitmap page CPU/GPU state through font stale-handle semantics.
- Example loader tests for parsing `f-6x9f.fnt`: `ElecbyteFnt` signature validation, checked PCX/text offsets and sizes, 8-bit RLE PCX decode, PCX palette preservation, `[Def]` `Size` / `Spacing` / `Offset` / `Type`, `[Map]` glyph ranges including hex tokens, malformed/truncated section failures, unsupported format failures, and conversion of parsed FNT v1 data into valid `BitmapFontData` without a renderer/browser.
- Loader-pump tests confirm FNT v1 parsing happens inside the example custom loader, not in `Game::frame`, and that repeated `frame` calls after materialization perform no source-byte parsing or PCX decompression.
- Source inspection confirms `BitmapFontData` and `MugenFntV1Data` are `Send + Sync + 'static` pure Rust data and contain no `JsValue`, WebGL handles, file handles, borrowed streams, or backend-native resources.
- Inspect `examples/assets/mugen-fonts/**` to confirm only `f-6x9f.fnt` plus approved source/license notes are present, and the note cites `godot-mugen-data` commit `0cc44f3e96443c967d8ae733326f741d9cfdccc6`, copied file path `font/f-6x9f.fnt`, blob SHA `f7b45b7218945241a294045b80a058df86da7fc2`, and the Creative Commons Noncommercial license statement.
- Inspect source organization after implementation to confirm `renderer.rs` did not grow with bitmap-font internals and any new non-trivial source files have `//!` orientation comments.
- Inspect `spec/references/game-engine-guide.md`, `spec/backlog.md`, `spec/roadmap.md`, `examples/README.md`, `examples/STYLE.md`, `examples/wasm/README.md`, and `examples/assets/README.md` for stale claims such as bitmap fonts being wholly future work, M.U.G.E.N formats being engine defaults, or examples using only permissive assets if Decision 8 imported noncommercial files.
- Build the example into the shared wasm shell:

```bash
cargo build --target wasm32-unknown-unknown -p bitmap-font-mugen
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/bitmap_font_mugen.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```

- Open `http://localhost:3000/examples/wasm/` and confirm the bitmap font appears, glyph spacing/variable widths match the fixture, palette/color behavior matches the approved choice, text updates happen through retained `TextMutation` without visible stutter or repeated asset fetches, no browser font APIs are used, and browser console errors are clear for missing `.fnt`, malformed FNT/PCX data, unsupported glyph encoding, or invalid palette data.
