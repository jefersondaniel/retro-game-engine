+++
title = "BitmapFontDataBuilder"
+++

`BitmapFontDataBuilder` accumulates pages, glyphs and default spacing before one validation step. It separates parsing order from a finished font, so helper code can collect metadata and report inconsistencies before handing data to Renderer.

The duplicate-glyph policy is explicit and defaults to Reject. Each visible glyph needs valid page/rectangle information. A successful build is pure data readiness, not proof that a particular host's texture limits can install every page.

## Use it

This complete pure-data builder creates one glyph from a one-pixel indexed page. A real helper supplies its parsed pages and glyphs through the same API.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-bitmap-font -->

```rust
pub fn tiny_bitmap_font() -> anyhow::Result<BitmapFontData> {
    let page_id = BitmapFontPageId::new(0);
    let page = BitmapFontPageData::indexed(
        page_id,
        uvec2(1, 1),
        vec![1],
        Palette::from_colors(vec![Color::BLACK, Color::WHITE])?,
        BitmapFontColorMode::PreservePalette {
            mask: MaskPolicy::Index0Transparent,
            modulation: PaletteTextModulation::MultiplyTextColor,
        },
    )?;
    let glyph = BitmapGlyph::new('!')
        .page(page_id)
        .source_rect(BitmapGlyphRect::xywh(0, 0, 1, 1)?)
        .advance_px(2.0);
    BitmapFontData::builder(BitmapFontMetrics::native_glyph_height_px(1).line_gap_px(1.0))
        .page(page)
        .glyph(glyph)
        .duplicate_glyphs(DuplicateGlyphPolicy::Reject)
        .build()
}
```
<!-- END COMPILED: reference-bitmap-font -->

<!-- API: engine::BitmapFontDataBuilder -->

## Continue

Related types: [BitmapFontData](@/reference/bitmap-font-data.md), [BitmapFontPageData](@/reference/bitmap-font-page-data.md), [BitmapGlyph](@/reference/bitmap-glyph.md), [BitmapFontColorMode](@/reference/bitmap-font-color-mode.md).

[Advanced text](@/advanced/advanced-text.md) covers bitmap-font construction and current text limits. [Text and fonts](@/concepts/text-fonts.md) explains how the resulting Font is used.
