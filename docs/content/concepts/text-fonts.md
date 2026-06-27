+++
title = "Text And Fonts"
+++

Fonts are store-backed handles. TTF fonts normally come from
`ctx.assets.load_ttf(path)`, while in-memory constructors support generated or
helper-owned font data. Bitmap font data is created by helpers and then handed
to the renderer through `create_bitmap_font`.

Text is a retained item created with `TextInit` and updated with
`TextMutation`. Text has layer, z-order, font size, color, blend, clip, color
transform, alignment, wrapping/snap options, and string content.

The current TTF path is intentionally simple: one-codepoint-to-one-glyph layout
with basic kerning. Complex shaping, fallback fonts, rich text, MSDF text, and
broader bitmap formats are advanced/future helper work.

`text-hud` demonstrates TTF HUD text. `bitmap-font-mugen` demonstrates a
M.U.G.E.N FNT v1 loader that builds generic bitmap font data.
