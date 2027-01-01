+++
title = "FontMetrics"
+++

Use `ctx.renderer.font_metrics(font, px)?` to line up labels
of different sizes. Each size has its own `ascent`, the distance
from the line top down to the baseline. For an unscaled label
that must stand on y = 100, set its top to `100.0 - metrics.ascent`.
For the next row add `metrics.line_height`.

The numbers are in logical pixels, before any item scale. They are
available during installation and once ready. A loading or failed
font gives `None`. A size of zero gives an error.

## Use it

With `use engine::prelude::*;`, call this helper in `frame` to find
the baseline of an existing unscaled 16-pixel label. Give it the
same font and y coordinate used to create the label. Try again on
`Ok(None)`. The helper returns an error if the load failed.

<!-- BEGIN COMPILED: reference-font-metrics -->

```rust
/// Baseline of an unscaled 16-pixel label whose top is at `top`.
pub fn label_baseline(ctx: &FrameContext<'_>, font: Font, top: f32) -> engine::Result<Option<f32>> {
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

[See the baseline diagram](@/concepts/text-layout.md#place-the-last-line-by-its-baseline)
or [measure the whole label](@/concepts/text-layout.md#which-measurement-do-i-need).
