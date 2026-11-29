+++
title = "BitmapFontColorMode"
+++

`BitmapFontColorMode` states how indexed bitmap-font page colors become renderable glyph pixels. PreservePalette keeps the authored palette colors and separately applies an index mask and text-color modulation rule.

This policy belongs to page conversion, not a live palette shader. Text color can still modulate the resulting page according to the supported modulation mode; retain the original indexed metadata in your helper if you need to rebuild a differently colored font.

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

<!-- API: engine::BitmapFontColorMode -->

## Continue

Related types: [BitmapFontData](@/reference/bitmap-font-data.md), [BitmapFontDataBuilder](@/reference/bitmap-font-data-builder.md), [BitmapFontPageData](@/reference/bitmap-font-page-data.md), [BitmapGlyph](@/reference/bitmap-glyph.md).

[Advanced text](@/advanced/advanced-text.md) covers bitmap-font construction and current text limits. [Text and fonts](@/concepts/text-fonts.md) explains how the resulting Font is used.
