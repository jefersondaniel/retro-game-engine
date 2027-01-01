+++
title = "TtfFontData"
+++

`TtfFontData` is a parsed font. Use it when you already have the bytes
or need to choose a particular face in a collection. For an ordinary
file, [load a font by path](@/concepts/text-fonts.md#two-kinds-of-font)
and let the engine do the parsing.

## Use it

Add these helpers beside your game with `use engine::prelude::*;`.
After a [binary load](@/reference/binary-asset.md) succeeds, take
the bytes once with `ctx.assets.take_binary(handle)?`. Pass them to
one helper and keep the returned [`Font`](@/reference/font.md).
Parsing happens during the call. The renderer prepares individual
letter shapes as you use them.

<!-- BEGIN COMPILED: reference-ttf-data -->

```rust
pub fn install_ttf(ctx: &mut FrameContext<'_>, bytes: Vec<u8>) -> engine::Result<Font> {
    let data = TtfFontData::from_bytes(bytes)?;
    ctx.renderer.create_ttf_font(data)
}

/// The second face of a TrueType collection (`.ttc`).
pub fn install_second_face(ctx: &mut FrameContext<'_>, bytes: Vec<u8>) -> engine::Result<Font> {
    let data = TtfFontData::from_collection(bytes, 1)?;
    ctx.renderer.create_ttf_font(data)
}
```
<!-- END COMPILED: reference-ttf-data -->

The built-in `load_ttf` accepts `.ttf` and `.ttc` paths. It uses face
zero, as does `from_bytes`. The second helper asks for face one.
It fails on a single-face file, including the tutorial font.
`from_bytes` and `from_collection` copy the supplied bytes.
`from_static` can borrow bytes compiled into your program without
a copy. The byte parser also accepts OpenType fonts with PostScript
outlines, even though the default file loader has no `.otf` entry.

For [missing letters](@/advanced/advanced-text.md#what-text-cannot-do-yet),
`with_fallback(&other)` adds another face to try, in order. The
faces share a baseline and use the first font's line height and
smoothing. Only letters from the same face can adjust their spacing
as a pair. Several fonts can share one parsed fallback.
`has_glyph(ch)` checks all those faces for a character.

<!-- API: engine::TtfFontData -->

## Continue

[Load the tutorial font](@/concepts/text-fonts.md) or
[choose hard edges](@/reference/font-smoothing.md).
