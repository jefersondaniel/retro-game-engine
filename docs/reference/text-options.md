+++
title = "TextOptions"
+++

Pass `TextOptions` to `TextInit::options` when creating a label or
`TextMutation::options` to replace its settings. The defaults are
left alignment, no wrapping, automatic pixel snapping and nearest
sampling. Keep a copy if you want to change one setting later.

## Use it

In [the instructions below the menu](@/concepts/text-layout.md#wrap-the-instructions),
`hint` is the ID of a 24-pixel label. `renderer` is `ctx.renderer`.
Use the same ready font to measure the first phrase and set that
width as the limit. The rest of the words can wrap below it.

<!-- BEGIN COMPILED: hint-options -->

```rust
    let Some(row) = renderer.measure_text(font, 24, "Up / Down to choose")? else {
        anyhow::bail!("Cannot measure the hint");
    };
    let options = TextOptions::default()
        .align(TextAlign::Center)
        .max_width(row.x);
    renderer.update_text(hint, TextMutation::new().options(options))?;
```
<!-- END COMPILED: hint-options -->

A positive width wraps at whitespace. A word that is wider than the
limit stays whole and can overflow. Use `options.no_max_width()`
to remove the limit while keeping the alignment. Explicit newlines
still break lines.

<!-- API: engine::TextOptions -->

## Continue

[Choose the anchor](@/reference/text-align.md),
[control snapping](@/reference/text-snap.md) or
[choose sampling](@/reference/texture-filter.md).
