+++
title = "TtfFontData"
+++

`TtfFontData` holds validated TrueType font bytes as pure framework data. Load it generically when parsing or storing CPU data, or use load_ttf for the ordinary renderer-installed Font route. A `.ttc` collection packs several faces (say, regular and bold) in one file: `from_bytes` and `load_ttf` use the first, and `TtfFontData::from_collection(bytes, index)` picks another.

Creating a Font from the data does not pre-rasterize every possible glyph. The renderer manages glyph work as text is used. Font size, alignment and sampling belong to text configuration rather than the underlying byte payload.

## Use it

Supply bytes obtained through your loading pipeline. This helper validates them and creates the renderer-owned Font; it does not open a platform file.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-ttf-data -->

```rust
pub fn install_ttf(ctx: &mut FrameContext<'_>, bytes: Vec<u8>) -> anyhow::Result<Font> {
    let data = TtfFontData::from_bytes(bytes)?;
    ctx.renderer.create_ttf_font(data)
}

/// The second face of a TrueType collection (`.ttc`).
pub fn install_second_face(ctx: &mut FrameContext<'_>, bytes: Vec<u8>) -> anyhow::Result<Font> {
    let data = TtfFontData::from_collection(bytes, 1)?;
    ctx.renderer.create_ttf_font(data)
}
```
<!-- END COMPILED: reference-ttf-data -->

`from_bytes` and `load_ttf` read `.ttf` files and the first face of a TrueType
collection (`.ttc`). `from_collection(bytes, index)` picks another face; load
the bytes with `load_binary` and install the face as above.

<!-- API: engine::TtfFontData -->

## Continue

Related types: [Font](/reference/font/), [TextInit](/reference/text-init/), [BitmapFontData](/reference/bitmap-font-data/).

[Text and fonts](/concepts/text-fonts/) connects fonts to retained labels. [Add text and sound](/tutorials/add-text-and-sound/) builds a changing score display.
