+++
title = "FontMetrics"
+++

`FontMetrics` gives a font's vertical measurements at one size, in logical pixels: its ascent, descent and line height. `Renderer::font_metrics` returns it once the font has loaded, and `None` before.

A text item's position is the top of its first line, and its baseline is `ascent` below that. Use the metrics to stand text on a line drawn elsewhere, or to space labels one line apart without measuring a string.

## Use it

Create a label with a pending TTF handle, then update its string. Once the font has loaded, its metrics are available for the same size.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-text -->
<!-- END COMPILED: reference-text -->

<!-- API: engine::FontMetrics -->

## Continue

Related types: [Font](@/reference/font.md), [TextInit](@/reference/text-init.md), [TextOptions](@/reference/text-options.md).

[Text and fonts](@/concepts/text-fonts.md) connects fonts to retained labels.
