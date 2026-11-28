# 0013. One `Font`/`Text` path for TTF and bitmap fonts

- Status: Accepted
- Date: 2026-10-29
- Amended by: [0101](0101-libretro-frames-smaller-than-the-game-are-supersampled.md) (`TextSnap::WhenMinified` snaps only while the scene is smaller than the logical viewport)
- Origin: [0006](../archive/plans/0006-text-hud-ttf-wasm.md), [0007](../archive/plans/0007-ttf-rendering-quality.md), [0017](../archive/plans/0017-bitmap-fonts-mugen-example.md), [0017.01](../archive/plans/0017.01-bitmap-font-core.md), [0026.03](../archive/plans/0026.03-output-scale-text-snapping.md)

## Context

Games need crisp HUD text from TTF fonts and authored bitmap fonts (for
example M.U.G.E.N FNT) at any output scale, without a separate text system per
font kind.

## Decision

- One `Font` handle and one retained `Text` item serve both kinds.
  `Assets::load_ttf` + `Renderer::create_ttf_font(TtfFontData)` covers TTF.
  `Renderer::create_bitmap_font(BitmapFontData)` takes data parsed by helper
  or example code. Neither path has a built-in file loader for bitmap fonts.
- TTF rasterization uses `fontdue` with simple horizontal kerning. There is
  no shaping, fallback fonts, or rich text.
- Glyph metrics, atlas pages, and quad extraction are shared, so both kinds
  batch like sprites. Bitmap pages keep their authored palette colors.
- `TextOptions` has alignment, `max_width` wrapping, `TextSnap` (`Auto` =
  `Always`: snap glyph origins in physical output space; `Never` for smooth
  motion), and `filter` (default `TextureFilter::Nearest`).
- TTF re-rasterizes per output scale in 1/64 bins with hysteresis. Raster
  scale is clamped to 0.25..=4.0, and page caches and per-frame raster/upload
  work are bounded.

## Consequences

- Text stays sharp under DPR and integer scaling, at the cost of extra glyph
  pages while the scale changes.
- Shaping, IME, and broader bitmap formats are backlog items.
