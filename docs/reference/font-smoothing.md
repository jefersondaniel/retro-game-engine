+++
title = "FontSmoothing"
+++

`FontSmoothing` chooses how a TrueType font's letter edges are drawn. Smoothed edges are partly transparent by how much of each pixel the outline covers. Hard edges draw every pixel fully or not at all, as pixel-art text does.

A font keeps its smoothing for life, set with `TtfFontData::smoothing` before the font is created. To draw the same file both ways, create two fonts.

## Use it

Create a label with a pending TTF handle, then update its string. A font loaded this way is smoothed.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-text -->
<!-- END COMPILED: reference-text -->

<!-- API: engine::FontSmoothing -->

## Continue

Related types: [TtfFontData](@/reference/ttf-font-data.md), [Font](@/reference/font.md), [TextOptions](@/reference/text-options.md).

[Text and fonts](@/concepts/text-fonts.md) connects fonts to retained labels.
