+++
title = "Advanced Text"
weight = 70
+++

## Two Paths, One Retained Item

TTF and bitmap fonts both feed `TextInit`/`TextMutation`, but their glyph sources
and scaling behavior differ.

| Path | Best for | Raster behavior |
|---|---|---|
| TTF | Ordinary HUD/debug text and flexible sizes | Glyphs rasterize into cached atlas pages at logical size adjusted for host output scale |
| Bitmap | Authored pixel/legacy fonts | Helper supplies validated pages, glyph rectangles, offsets, advance, and native height |

## TTF Cache And Output Scale

Text layout remains in logical units. The renderer quantizes physical output
scale for TTF rasterization so a high-DPI window can receive sharper glyph
bitmaps without changing line breaks, positions, or font-size values.

The current cache allows up to eight 512x512 pages per scale and sixteen pages
across retained scales. A frame can rasterize up to 128 new glyphs and dirty up
to two pages. Those budgets prevent one large string/scale transition from
monopolizing a frame; newly needed glyphs may appear progressively.

`TextSnap::Always`/`Auto` snaps final glyph origins after item position, layer
transform, and projection in physical output space. `Never` preserves fractional
motion. Snapping does not floor the logical text position.

Changing only color/blend does not require new layout. Changing string, font,
font size, or options invalidates retained layout. Changing output scale can
rerasterize TTF glyphs while preserving logical layout.

## Bitmap Font Translation

Legacy parsers should remain helper-owned and produce `BitmapFontData`:

- one or more validated page images;
- native glyph height and line metrics;
- glyph-to-page source rectangles;
- per-glyph offset and advance;
- duplicate-glyph policy;
- palette/mask behavior for indexed source pages.

`BitmapFontColorMode::preserve_palette(mask)` converts indexed pages to RGBA
while preserving authored colors; text color then multiplies that output. Bitmap
font page identity does not depend on host output scale.

A helper ultimately builds generic pages and glyphs regardless of its source
format:

```rust
let page_id = BitmapFontPageId::new(0);
let page = BitmapFontPageData::rgba(page_id, uvec2(128, 128), rgba_pixels)?;
let data = BitmapFontData::builder(
    BitmapFontMetrics::native_glyph_height_px(8).line_gap_px(2.0),
)
.default_advance_px(8.0)
.space_advance_px(4.0)
.page(page)
.glyph(
    BitmapGlyph::new('A')
        .page(page_id)
        .source_rect(BitmapGlyphRect::xywh(0, 0, 8, 8)?)
        .advance_px(8.0),
)
.build()?;
let font = ctx.renderer.create_bitmap_font(data)?;
```

Real loaders repeat the glyph step from parsed metadata and can provide multiple
RGBA or indexed pages. Keep the readiness borrow narrow, then create the `Font`
once and retain its handle like a TTF font.

Creating the framework font validates missing pages, rectangle bounds, finite
metrics, duplicate glyphs, image dimensions, and backend texture caps. Keep file
format quirks in the loader/helper rather than weakening these generic checks.

## Choose Deliberately

Use TTF when flexible sizing and ordinary Latin-like HUD layout matter. Use a
bitmap helper when pixel-authored glyphs, legacy palettes, or exact source
metrics matter. Test nearest versus linear filtering and snap mode at the
intended scale.

The current layout does not support shaping, fallback fonts, locale-aware line
breaking, rich text, LCD/subpixel phases, or MSDF. Those require explicit future
framework/helper plans rather than undocumented assumptions.

Study [Text HUD](/examples/text-hud/) for the TTF path. A bitmap-font helper feeds
the same retained text API after translating its authored pages and metrics; see
[Content-Driven Games](/advanced/content-driven-games/) for the broader pattern.
