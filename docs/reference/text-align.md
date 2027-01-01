+++
title = "TextAlign"
+++

`TextAlign` tells the renderer which point of each line goes at the
item's x coordinate. The default, `Left`, starts the line there.
`Center` puts its midpoint there. `Right` puts its end there, handy
for a score that gains digits.

Alignment works with or without a wrapping width. It leaves y at
the top of the first line. For vertical centering, measure the
height with `text_size`.

## Use it

In `new` in the [score menu](@/concepts/text-fonts.md#showing-text),
`ADD` contains two lines, `"[ Add a point ]\nReset"`. Use the same
font and HUD layer as the score.

<!-- BEGIN COMPILED: menu-label -->

```rust
        let centered = TextOptions::default().align(TextAlign::Center);
        let menu = ctx.renderer.create_text(
            TextInit::new(font, hud)
                .text(ADD)
                .font_size_px(48)
                .options(centered)
                .visible(false),
        )?;
```
<!-- END COMPILED: menu-label -->

[`center_menu`](@/concepts/text-layout.md#center-each-row) places
this hidden label at half the screen width and shows it. Both rows
center on that x. Subtracting half the line width again would move
the menu too far left.

<!-- API: engine::TextAlign -->

## Continue

[Set a wrap width](@/reference/text-options.md)
or [place a baseline](@/reference/font-metrics.md).
