+++
title = "TextInit"
+++

`TextInit` describes a new retained label using a font and layer. Add text, font size, position and layout options before passing it to Renderer::create_text; the renderer owns the resulting ItemId. `scale(vec2(x, y))` stretches the laid-out text per axis, for a wide banner or squashed lettering, and `Renderer::measure_text` sizes a string before you create it ([Measuring text](@/concepts/text-fonts.md#measuring-text)).

The constructor takes font before layer and defaults to 16px text size. An empty string is valid, while zero font size is rejected on creation. Pending fonts can be assigned before installation, avoiding a separate polling loop for simple labels.

## Use it

Create a label with a pending TTF handle, then update its string. The example uses the actual font-first TextInit constructor.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-text -->

```rust
pub struct LabelResources {
    pub font: Font,
    pub item: ItemId,
}
pub fn label(ctx: &mut FrameContext<'_>, layer: LayerId) -> anyhow::Result<LabelResources> {
    let font = ctx.assets.load_ttf("game/hud.ttf");
    let options = TextOptions::default()
        .align(TextAlign::Left)
        .snap(TextSnap::Always)
        .filter(TextureFilter::Nearest);
    let item = ctx.renderer.create_text(
        TextInit::new(font, layer)
            .text("Score: 0")
            .font_size_px(16)
            .position(vec2(8.0, 8.0))
            .options(options),
    )?;
    ctx.renderer
        .update_text(item, TextMutation::new().text("Score: 1"))?;
    Ok(LabelResources { font, item })
}
```
<!-- END COMPILED: reference-text -->

## Measure and stretch

`Renderer::measure_text(font, size, text)` returns the box a string covers
before any item exists: the widest line by the line count times the line
height, or `None` while the font loads. `Renderer::text_size(item)` reads back
an item's box after wrapping and `scale`. `scale(Vec2)` stretches the laid-out
text around its position, independently on each axis. Glyphs are stretched,
not re-rasterized, so for large crisp TrueType text raise `font_size_px`
instead; bitmap fonts stretch exactly.

<!-- BEGIN COMPILED: reference-text-measure -->

```rust
/// Centers a title stretched to twice its width, once its font has loaded.
pub fn centered_title(
    ctx: &mut FrameContext<'_>,
    font: Font,
    layer: LayerId,
) -> anyhow::Result<Option<ItemId>> {
    if let Some(error) = ctx.renderer.font_error(font)? {
        anyhow::bail!("font failed to load: {error}");
    }
    let Some(size) = ctx.renderer.measure_text(font, 16, "ROUND 1")? else {
        return Ok(None); // the font is still loading
    };
    let scale = vec2(2.0, 1.0);
    let x = (ctx.renderer.viewport().size.x as f32 - size.x * scale.x) / 2.0;
    let item = ctx.renderer.create_text(
        TextInit::new(font, layer)
            .text("ROUND 1")
            .font_size_px(16)
            .position(vec2(x, 24.0))
            .scale(scale),
    )?;
    debug_assert_eq!(ctx.renderer.text_size(item)?, Some(size * scale));
    Ok(Some(item))
}
```
<!-- END COMPILED: reference-text-measure -->

<!-- API: engine::TextInit -->

## Continue

Related types: [Font](@/reference/font.md), [TextMutation](@/reference/text-mutation.md), [TextOptions](@/reference/text-options.md), [BitmapFontData](@/reference/bitmap-font-data.md).

[Text and fonts](@/concepts/text-fonts.md) connects fonts to retained labels. [Add text and sound](@/tutorials/add-text-and-sound.md) builds a changing score display.
