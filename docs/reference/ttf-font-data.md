+++
title = "TtfFontData"
+++

`TtfFontData` holds validated TrueType font bytes as pure framework data. Load it generically when parsing or storing CPU data, or use load_ttf for the ordinary renderer-installed Font route. A `.ttc` collection packs several faces (say, regular and bold) in one file: `from_bytes` and `load_ttf` use the first, and `TtfFontData::from_collection(bytes, index)` picks another.

Parsing reads only what laying out text needs: which glyph each character draws, advances, kerning pairs and line metrics. A glyph's outline is read from the font's bytes when the renderer first draws it at a size, so a font of tens of thousands of glyphs, such as a Japanese one, costs about its file size in memory. Font size, alignment and sampling belong to text configuration rather than the underlying byte payload.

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
the bytes with `load_binary` and install the face as above. Both copy the bytes
they are given. `from_static` reads a font compiled into the program, such as
one included with `include_bytes!`, without copying it. OpenType fonts with
PostScript outlines (`.otf`) read the same way.

`with_fallback(&other)` draws the characters a font lacks with `other`, at the
same size and on the same baseline; lines keep the first font's height and
smoothing, and only letters of one face kern together. Several fallbacks are
searched in the order added. A parsed fallback is shared, not copied, so one
large face, such as a Japanese one, can back every font of a game.
`has_glyph(ch)` tells whether the font or one of its fallbacks draws a
character, so a game can check the text it will write once, when the text
arrives, and load a large fallback only when some of it needs one.

<!-- API: engine::TtfFontData -->

## Continue

Related types: [Font](@/reference/font.md), [TextInit](@/reference/text-init.md), [BitmapFontData](@/reference/bitmap-font-data.md).

[Text and fonts](@/concepts/text-fonts.md) connects fonts to retained labels. [Add text and sound](@/tutorials/add-text-and-sound.md) builds a changing score display.
