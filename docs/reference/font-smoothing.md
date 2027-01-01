+++
title = "FontSmoothing"
+++

`FontSmoothing` chooses how a TrueType font's letter edges are drawn. Smoothed edges are partly transparent by how much of each pixel the outline covers. Hard edges draw every pixel fully or not at all, as pixel-art text does.

A font keeps its smoothing for life, set with `TtfFontData::smoothing` before the font is created. To draw the same file both ways, create two fonts.

## Use it

Give this helper the bytes of a TrueType file, for example from
`ctx.assets.take_binary(handle)?` after the file is ready. Use the
returned font in `TextInit`. Leave out `.smoothing(FontSmoothing::None)`
for the default smoothed edges.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-font-smoothing -->

```rust
/// Create a TrueType font with hard edges from the file's bytes.
pub fn hard_edged_font(ctx: &mut FrameContext<'_>, bytes: &[u8]) -> anyhow::Result<Font> {
    let data = TtfFontData::from_bytes(bytes)?.smoothing(FontSmoothing::None);
    ctx.renderer.create_ttf_font(data)
}
```
<!-- END COMPILED: reference-font-smoothing -->

<!-- API: engine::FontSmoothing -->

## Continue

Related types: [TtfFontData](@/reference/ttf-font-data.md), [Font](@/reference/font.md), [TextOptions](@/reference/text-options.md).

[Text and fonts](@/concepts/text-fonts.md) connects fonts to retained labels.
