---
id: 0007
title: TTF Rendering Quality Controls
layer: framework
locked_decisions:
  - "Runtime target scope: wasm-visible TTF quality improvements while native, mobile, and libretro remain compile seams"
  - "Public text quality API shape: internal defaults only vs explicit TextOptions controls for approved quality knobs"
  - "Pixel snapping behavior: default, opt-in, opt-out, or deferred"
  - "Text-item oversampling scope: implement bounded per-text TTF oversampling now vs defer all oversampling to a viewport plan"
  - "Texture filtering control scope: text-only option vs internal-only filtering"
  - "Kerning contract: officialize current simple font kerning vs remove it to restore plan 0006 scope"
---

# TTF Rendering Quality Controls

## Context

Plan `0006` added the first TTF-backed retained text path: `Assets::load_ttf`, `Renderer::create_ttf_font(TtfFontData)`, retained text items, glyph atlas pages, and wasm-visible WebGL glyph drawing. That slice proved text can be drawn and updated, but the initial quality model was intentionally small. Follow-up inspection of Godot's font path shows several text-rendering invariants we should evaluate deliberately or defer explicitly: atlas padding with white transparent texels, kerning, optional pixel snapping, text-item oversampling, subpixel positioning, and texture filtering as a draw-side concern rather than a property blindly forced by a font.

This plan upgrades TTF rendering quality without changing the engine into a full text stack. It is anchored in `spec/references/game-engine-guide.md` §3.10 for the current text contract, guide §3.3-§3.5 and §6 for the retained renderer and cross-target API model, `spec/references/godot-rendering.md` §9 for TTF rasterization and oversampling, §10 for bitmap-font draw-path reuse and filtering ownership, `spec/patterns/split-large-source-files.md`, and `spec/patterns/platform-neutral-examples.md` if examples change. Reference engines are used as evidence for rendering invariants, not as implementations to mimic wholesale.

Viewport/backing-store oversampling is deliberately deferred from this text-first leaf. The design pass found that viewport oversampling that improves CSS-scaled wasm text needs a broader renderer/host-runner contract: logical viewport size must stay separate from physical drawing-buffer size, input mapping must remain logical, and glyph cache invalidation must account for host-derived output scale. That belongs in a follow-up plan tied to wasm canvas scaling and viewport policy rather than being hidden inside text options here.

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | Runtime target scope: wasm-visible TTF quality improvements while native, mobile, and libretro remain compile seams | Wasm-visible runtime behavior; native, mobile, and libretro stay compile seams | The text quality issue is currently observable in the wasm example, while sibling hosts do not yet have visible reference runners and must remain portable compile targets. |
| 2 | Public text quality API shape: internal defaults only vs explicit TextOptions controls for approved quality knobs | Expose approved quality controls through `TextOptions` | Text quality choices affect game-authored HUD text and should be visible at the existing text construction/update boundary instead of hidden in backend defaults. |
| 3 | Pixel snapping behavior: default, opt-in, opt-out, or deferred | `TextSnap::Auto` default with logical 1:1 glyph-origin flooring | This follows the reference-backed behavior that improves HUD text at exact scale while preserving logical coordinates and avoiding physical-pixel policy before viewport scaling is designed. |
| 4 | Text-item oversampling scope: implement bounded per-text TTF oversampling now vs defer all oversampling to a viewport plan | Defer all oversampling to a viewport/backing-store plan | This preserves the current no-resize TTF glyph path and keeps output-scale policy with the future host/viewport design instead of adding per-text downscale semantics now. |
| 5 | Texture filtering control scope: text-only option vs internal-only filtering | Add text-only `TextOptions::filter` with `TextureFilter::Nearest` as the default | This directly addresses HUD text blur while keeping filtering explicit and portable; callers can opt into `Linear` when they prefer softer glyph sampling. |
| 6 | Kerning contract: officialize current simple font kerning vs remove it to restore plan 0006 scope | Officialize simple horizontal kerning | `fontdue::Font::horizontal_kern` improves the current simple one-codepoint-to-one-glyph layout without introducing shaping, fallback fonts, or host-specific behavior. |

## Proposed Approach

In `crates/engine-core`:

- Apply `spec/patterns/split-large-source-files.md` before adding more text behavior. `crates/engine-core/src/renderer.rs` is already about 860 lines and mixes layers, sprites, atlas regions, text extraction, glyph caching, and glyph atlas allocation. Move text-specific extraction and glyph-cache helpers out of `renderer.rs` into `crates/engine-core/src/text.rs` or a cohesive child module such as `crates/engine-core/src/text/render.rs`. Any new non-trivial Rust source file starts with a `//!` orientation comment. Keep public renderer item APIs in `renderer.rs` and keep backend-facing `RenderQuad` / `RenderTexture` types where host runners already import them unless review finds a cleaner minimal split.
- Keep glyph atlas pixels white with zero alpha outside glyph coverage and keep transparent padding around glyphs. This is an internal atlas invariant that protects linear-filtered glyph edges from sampling black or neighboring glyph coverage.
- Resolve the current kerning drift from plan `0006` through the Phase 4 decision. If approved, make kerning part of the text measurement and glyph placement contract using `fontdue::Font::horizontal_kern` for the current one-codepoint-to-one-glyph layout model. If rejected, remove or disable the current kerning code and leave kerning deferred. Complex shaping, GPOS, ligatures, BiDi, fallback fonts, and HarfBuzz remain out of scope either way.
- Add tests that prove kerning affects line width and glyph placement consistently when a committed font exposes a reliable non-zero pair. If the current committed Kenney fixtures expose no such pair through `fontdue`, keep the fixture search explicit, verify the shared placement/measurement path against any future available pair, and record the missing non-zero kerning fixture as deferred advanced-text test coverage rather than adding an unrelated font only for this leaf.
- Introduce an internal `TextRenderPolicy` or equivalent derived from `TextOptions` and defaults. The policy should centralize rasterization size, destination quad size, position rounding, and `TextureFilter` choice instead of spreading conditionals through renderer extraction. `GlyphKey` must include only raster-affecting inputs: font identity, codepoint/glyph id, font size, approved quantized oversampling, and any future raster subpixel phase. It must exclude logical snapping and `TextureFilter` so non-raster quality settings do not duplicate atlas entries.
- Extend `TextOptions` minimally rather than adding a parallel text API. Add `snap: TextSnap` with `TextSnap::Auto` as the default and `filter: TextureFilter` with `TextureFilter::Nearest` as the default. Do not add an oversampling field in this plan. Keep `Default` values source-compatible in structure by updating guide examples to use `TextOptions { ..Default::default() }` when overriding fields so future additions do not break every struct literal. Add matching `TextMutation::set_options` coverage only; do not add per-field mutation methods in this plan.
- For pixel snapping, implement snapping at extracted glyph-quad position time in renderer logical coordinates, after layout/alignment/kerning/baseline/glyph offset and before any host runner transforms logical coordinates to CSS/device/backbuffer pixels. Do not mutate retained text positions. Physical-pixel snapping is deferred until the viewport/backbuffer scale is portable in the renderer model. Keep size unchanged so the rasterized bitmap is not geometrically resized except for deliberate oversampling downscale.
- Do not implement text-item oversampling in this plan. TTF glyphs continue to rasterize at the requested logical font size and destination quads remain the glyph bitmap's logical size. Future viewport/backing-store oversampling should define output-scale policy, cache invalidation, and any bounded raster scale before introducing deliberate downscale semantics.
- Do not promise Godot-style cached quarter/half-pixel subpixel phases in this plan. `fontdue` exposes `rasterize_subpixel` for RGB subpixel antialiasing, but it does not expose the same outline phase translation Godot uses for multiple cached horizontal positions. Treat true subpixel phase caching as out of scope unless exploration finds a supported pure-Rust path before implementation begins.
- If text filtering controls are approved, add `filter: TextureFilter` to `TextOptions`, keep `TextureFilter` engine-owned and backend-neutral, re-export it through `engine::prelude::*`, and avoid WebGL/OpenGL terminology in public docs. Ensure glyph atlas quads carry the requested filter through `RenderTexture::GlyphAtlas` without exposing backend details. Sprite/item filtering remains out of scope for this text-focused plan.
- Preserve current `RenderQuad` ordering: `(layer.priority, item.z, insertion_order, glyph_order)` for text glyphs, with text items participating as one retained item in normal draw order.

In `crates/engine-wasm`:

- Keep WebGL code backend-only: no text layout state, no font handles, no browser font APIs, no CSS/canvas text.
- Preserve WebGL1-compatible texture setup: `CLAMP_TO_EDGE`, `UNPACK_ALIGNMENT = 1`, alpha blending, and no texture arrays or instancing requirement.
- Confirm texture cache behavior respects glyph atlas `page.version` and filter settings. If filter becomes mutable per page or per draw, use an explicit cache/update rule: either key glyph textures by `(page.id, filter)` or call `tex_parameteri` when the requested filter changes even if `page.version` is unchanged.
- Do not change wasm canvas backing-store size, CSS scaling, pointer mapping, or WebGL projection in this plan except as needed to carry text glyph filters. Those belong to the follow-up viewport oversampling/canvas scaling plan.
- Keep full-page glyph atlas re-upload acceptable for this plan unless oversampling makes upload churn visible in manual smoke testing. More efficient dirty-rect uploads can remain a future renderer optimization.

In examples:

- Keep `examples/text-hud` platform-neutral and importing only `engine::prelude::*` if it is updated. Do not add per-example HTML, browser font APIs, or host-specific game logic.
- If public controls are added, update `examples/text-hud` only enough to demonstrate one clear quality choice, such as pixel-snapped HUD text or nearest-filtered pixel font text. Avoid turning the example into a matrix of rendering modes.

In specs and tracking docs:

- Update `spec/references/game-engine-guide.md` §3.10 so it describes the approved TTF quality behavior exactly, including kerning, atlas padding/transparent-white invariant if public enough to document, snapping/filter/oversampling controls if exposed, and out-of-scope shaping/subpixel phase behavior.
- Update `spec/plans/0006-text-hud-ttf-wasm.md` only if needed to add a trailing status/follow-up note after the implementation merges; do not rewrite the approved plan body to pretend kerning was part of the original scope.
- Preserve and narrow the existing `Advanced 2D Renderer Features` backlog entry after implementation. It should continue to own bitmap fonts, cameras, clipping, meshes, palette variants, advanced batching, and runtime atlas optimizations; add dirty-rect glyph atlas uploads there only if implementation confirms full-page uploads are a durable limitation.
- Preserve the existing `Native, Mobile, and Libretro Runtime Host Implementations` backlog entry because this plan keeps those hosts as compile seams.
- Add or update a backlog entry for viewport/backing-store text oversampling and wasm canvas scaling. This plan intentionally defers the Godot-like viewport path where host output scale drives font oversampling and logical coordinates remain separate from physical pixels.
- Add or update a backlog entry for advanced text rendering if this plan defers true subpixel phase caching, LCD antialiasing, MSDF, HarfBuzz/complex shaping, fallback fonts, or locale-aware line breaking in a way future plans are likely to rediscover. Do not add a backlog entry for every minor visual preference.
- Keep `spec/roadmap.md` focused on wasm MVP sequencing. Only update it if this plan changes the recommended next plan or materially narrows the Text and HUD roadmap item.

Out of scope:

- FreeType, HarfBuzz, ICU, browser `FontFace`, CSS/canvas text, system-font fallback, variable-font axes, color emoji, MSDF, outlines, shadows, rich text, multiple spans, complex shaping, BiDi/RTL, locale-aware line breaking, hyphenation, ellipsis, text input, IME, and UI widgets.
- Bitmap font public API or BMFont metadata parsing. The draw path should stay reusable for future bitmap fonts, but this plan remains TTF-focused.
- Viewport/backing-store oversampling, high-DPI canvas scaling, resize policy, CSS scaling changes, and physical-pixel snapping.
- Sprite/item texture filtering controls beyond text glyph atlases.
- A general visual regression or screenshot testing system.
- Native, mobile, and libretro visible text output unless a compile seam already exposes it. They must continue to compile honestly.

## Child Plans

None. This is a leaf plan.

## Verification

- `cargo fmt --all --check`
- `cargo test --workspace`
- `cargo check --workspace`
- `cargo check -p engine-native`
- `cargo check -p engine-mobile`
- `cargo check -p engine-libretro`
- `cargo check --target wasm32-unknown-unknown -p engine-core`
- `cargo check --target wasm32-unknown-unknown -p engine-wasm`
- `cargo check --target wasm32-unknown-unknown -p text-hud`
- `cargo check -p text-hud --features libretro`
- `cargo check --workspace --features libretro`
- `cargo tree -p engine-core` or equivalent feature inspection to confirm no new system-font, FreeType, fontconfig, browser, threading, or host-specific dependencies are introduced.
- If Android or iOS Rust targets are installed locally, also run target-specific mobile compile checks such as `cargo check --target aarch64-linux-android -p engine` and `cargo check --target aarch64-linux-android -p text-hud`; otherwise record that mobile was checked through the compile seam only.
- Unit tests for transparent-white glyph atlas padding, glyph padding, kerning in measurement/placement when a committed non-zero pair is available, unchanged text/sprite draw order, pending/failed font text rendering nothing, and glyph cache reuse.
- If pixel snapping is implemented, tests that fractional logical text positions produce snapped glyph quad origins according to the approved policy while retained text positions remain unchanged.
- Tests or source inspection confirming this plan does not add text-item oversampling, oversampling cache-key variants, or deliberate glyph bitmap downscale semantics.
- If filtering controls are implemented, tests that extracted `RenderTexture::GlyphAtlas` carries the requested `TextureFilter` and that WebGL texture caching updates or recreates textures when the filter changes.
- Inspect source organization after implementation to confirm new text behavior did not grow `renderer.rs` further without a cohesive split.
- Inspect `spec/references/game-engine-guide.md`, `spec/backlog.md`, and `spec/roadmap.md` after implementation to confirm approved text-quality behavior is documented, deferred viewport/backing-store oversampling is tracked, advanced text deferrals remain discoverable, and wasm MVP sequencing has not become stale.
- Build the text example into the shared wasm shell:
  - `cargo build --target wasm32-unknown-unknown -p text-hud`
  - `wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/text_hud.wasm`
  - `python3 -m http.server 3000 --bind 0.0.0.0 --directory .`
- Open `http://localhost:3000/examples/wasm/` after serving the workspace and manually compare the text HUD at integer and fractional positions, with any approved filtering or oversampling controls, confirming no console errors and no browser-native font APIs.
