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

Put the helper beside your game with `use engine::prelude::*;`.
Call it once when the bytes arrive. The work of parsing the file
happens in that call. Changing [pixel snapping](@/reference/text-snap.md)
later only moves the letters.

<!-- BEGIN COMPILED: reference-font-smoothing -->

```rust
/// Create a TrueType font with hard edges from the file's bytes.
pub fn hard_edged_font(ctx: &mut FrameContext<'_>, bytes: &[u8]) -> engine::Result<Font> {
    let data = TtfFontData::from_bytes(bytes)?.smoothing(FontSmoothing::None);
    ctx.renderer.create_ttf_font(data)
}
```
<!-- END COMPILED: reference-font-smoothing -->

<!-- API: engine::FontSmoothing -->

## Continue

[Create a font from bytes](@/reference/ttf-font-data.md)
or [choose a filter for a label](@/reference/text-options.md).
