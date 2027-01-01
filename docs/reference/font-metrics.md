+++
title = "FontMetrics"
+++

`FontMetrics` gives a font's vertical measurements at one size, in logical pixels: its ascent, descent and line height. `Renderer::font_metrics` can return it during installation or once ready. It returns `None` while loading and after a load failure.

A text item's position is the top of its first line, and its baseline is `ascent` below that. Use the metrics to stand text on a line drawn elsewhere, or to space labels one line apart without measuring a string.

## Use it

Find the baseline of an unscaled label at size 16. Pass the same `Font`
you use for the label and its top position. Try again next frame on
`Ok(None)`. A failed load returns an error from this helper.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-font-metrics -->

```rust
/// Baseline of an unscaled 16-pixel label whose top is at `top`.
pub fn label_baseline(ctx: &FrameContext<'_>, font: Font, top: f32) -> anyhow::Result<Option<f32>> {
    if let Some(error) = ctx.renderer.font_error(font)? {
        anyhow::bail!("font failed to load: {error}");
    }
    Ok(ctx
        .renderer
        .font_metrics(font, 16)?
        .map(|metrics| top + metrics.ascent))
}
```
<!-- END COMPILED: reference-font-metrics -->

<!-- API: engine::FontMetrics -->

## Continue

Related types: [Font](@/reference/font.md), [TextInit](@/reference/text-init.md), [TextOptions](@/reference/text-options.md).

[Text and fonts](@/concepts/text-fonts.md) connects fonts to retained labels.
