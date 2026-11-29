+++
title = "BitmapGlyph"
+++

`BitmapGlyph` connects a Unicode character to a page rectangle, drawing offset and horizontal advance. This separates the visible ink rectangle from how far text layout moves before the next character.

Build it fluently while parsing font metadata. Validation occurs when the font is built, checking finite offsets/advance, page existence and bounds. Set an explicit advance when the visible glyph width is not the intended spacing.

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

<!-- API: engine::BitmapGlyph -->

## Continue

Related types: [BitmapFontData](@/reference/bitmap-font-data.md), [BitmapFontDataBuilder](@/reference/bitmap-font-data-builder.md), [BitmapFontPageData](@/reference/bitmap-font-page-data.md), [BitmapFontColorMode](@/reference/bitmap-font-color-mode.md).

[Advanced text](@/advanced/advanced-text.md) covers bitmap-font construction and current text limits. [Text and fonts](@/concepts/text-fonts.md) explains how the resulting Font is used.
