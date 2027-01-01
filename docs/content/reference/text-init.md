+++
title = "TextInit"
[extra]
generated_by = "docs-generator"
+++

Pass a `Font` and a `LayerId` to `TextInit::new`, then give the result
to `ctx.renderer.create_text` once. Save the returned `ItemId` for
later changes. The font may still be loading.

A new label starts at (0, 0) with an empty string, white letters and
a size of 16 logical pixels. Supply some text to see it. A size of
zero is an error. The position marks the top of the first line.
[Alignment](@/reference/text-align.md) decides where the line starts
relative to x.

## Use it

In `new` with `use engine::prelude::*;`, set `FONT` to the
[score menu's font path](@/concepts/text-fonts.md#showing-text),
`"assets/fonts/kenney_pixel.ttf"`. Keep `label` in your game.

<!-- BEGIN COMPILED: score-label -->

```rust
        let font = ctx.assets.load_ttf(FONT);
        let hud = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;
        let label = ctx.renderer.create_text(
            TextInit::new(font, hud)
                .text("Score 0")
                .font_size_px(24)
                .position(vec2(20.0, 16.0))
                .color(Color::rgb(1.0, 0.82, 0.36)),
        )?;
```
<!-- END COMPILED: score-label -->

## Measure and stretch

This alternative helper centers a left-aligned title. It measures
the original string, then allows twice that width for the stretch.
Pass an existing font and layer from `frame`. On `Ok(None)` try again
later. On `Ok(Some(item))` keep the item and stop calling the helper
or you will make duplicates. A failed load returns an error.

<!-- BEGIN COMPILED: reference-text-measure -->

```rust
/// Centers a title stretched to twice its width, once its font has loaded.
pub fn centered_title(
    ctx: &mut FrameContext<'_>,
    font: Font,
    layer: LayerId,
) -> engine::Result<Option<ItemId>> {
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

<a id="api-engine-3a-3aTextInit"></a>

## API: `engine::TextInit`

```rust
struct TextInit
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L146)

Available in the checked configurations: libretro, native, wasm.

### Owner operations

| Operation | Signature | Description |
| --- | --- | --- |
| [`engine::Renderer::create_text`](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3acreate-5ftext) | <code>fn create_text(&amp;mut self, init: engine::TextInit) -&gt; engine::Result&lt;engine::ItemId&gt;</code> | Creates a retained text item from a font-first TextInit. Zero font size is rejected; pending fonts may be used before installation. |
| [`engine::Renderer::measure_text`](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3ameasure-5ftext) | <code>fn measure_text(&amp;self, font: engine::Font, font_size_px: u32, text: &amp;str) -&gt; engine::Result&lt;core::option::Option&lt;engine::Vec2&gt;&gt;</code> | The box `text` covers when drawn with `font` at `font_size_px` and no wrapping: the widest line by the line count times the line height, in logical units, before any `scale`. Lines break at `\n`. `None` while the font is loading or after it failed. |
| [`engine::Renderer::text_size`](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3atext-5fsize) | <code>fn text_size(&amp;self, item: engine::ItemId) -&gt; engine::Result&lt;core::option::Option&lt;engine::Vec2&gt;&gt;</code> | The box a retained `Text` item covers from its position, after wrapping at `max_width` and its `scale` (as magnitudes; a mirrored item extends the other way). `None` while its font is loading or after it failed. |

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::TextInit::blend](#api-engine-3a-3aTextInit-3a-3ablend) | <code>fn blend(self, blend: engine::BlendMode) -&gt; Self</code> | Chooses source/destination pixel composition. Blend compatibility can split adjacent batches; retained item ordering is preserved. The builder returns the updated initialization value for chaining. |
| [engine::TextInit::clear_clip](#api-engine-3a-3aTextInit-3a-3aclear-5fclip) | <code>fn clear_clip(self) -&gt; Self</code> | Removes this item’s clip. A layer-level clip still applies if configured. The builder returns the updated initialization value for chaining. |
| [engine::TextInit::clear_color_transform](#api-engine-3a-3aTextInit-3a-3aclear-5fcolor-5ftransform) | <code>fn clear_color_transform(self) -&gt; Self</code> | Restores identity color-transform behavior while retaining ordinary color modulation and other draw settings. The builder returns the updated initialization value for chaining. |
| [engine::TextInit::clip](#api-engine-3a-3aTextInit-3a-3aclip) | <code>fn clip(self, clip: engine::ItemClip) -&gt; Self</code> | Assigns an item-local or logical screen-space clipping rectangle. It combines with layer clipping during final scissor resolution. The builder returns the updated initialization value for chaining. |
| [engine::TextInit::color](#api-engine-3a-3aTextInit-3a-3acolor) | <code>fn color(self, color: engine::Color) -&gt; Self</code> | Applies the text item’s straight-alpha tint. Preserved bitmap palette colors are multiplied by this color. The builder returns the updated initialization value for chaining. |
| [engine::TextInit::color_transform](#api-engine-3a-3aTextInit-3a-3acolor-5ftransform) | <code>fn color_transform(self, color_transform: engine::ColorTransform) -&gt; Self</code> | Applies desaturation, additive RGB and inversion in the renderer’s defined order. It changes draw state rather than mutating the source image. The builder returns the updated initialization value for chaining. |
| [engine::TextInit::field::blend](#api-engine-3a-3aTextInit-3a-3afield-3a-3ablend) | <code>blend: engine::BlendMode</code> | Chooses source/destination pixel composition. Blend compatibility can split adjacent batches; retained item ordering is preserved. |
| [engine::TextInit::field::clip](#api-engine-3a-3aTextInit-3a-3afield-3a-3aclip) | <code>clip: core::option::Option&lt;engine::ItemClip&gt;</code> | Optional item-local or screen-space clip. None disables only the item clip, not a layer clip. |
| [engine::TextInit::field::color](#api-engine-3a-3aTextInit-3a-3afield-3a-3acolor) | <code>color: engine::Color</code> | Applies the text item’s straight-alpha tint. Preserved bitmap palette colors are multiplied by this color. |
| [engine::TextInit::field::color_transform](#api-engine-3a-3aTextInit-3a-3afield-3a-3acolor-5ftransform) | <code>color_transform: engine::ColorTransform</code> | Per-item color-transform data. Identity leaves sampled RGB unchanged apart from ordinary modulation. |
| [engine::TextInit::field::font](#api-engine-3a-3aTextInit-3a-3afield-3a-3afont) | <code>font: engine::Font</code> | Changes the Font used for this label. Pending fonts are retained without drawing until usable, and the change invalidates text layout. |
| [engine::TextInit::field::font_size](#api-engine-3a-3aTextInit-3a-3afield-3a-3afont-5fsize) | <code>font_size: u32</code> | Requested text size in logical pixels; zero is invalid. |
| [engine::TextInit::field::layer](#api-engine-3a-3aTextInit-3a-3afield-3a-3alayer) | <code>layer: engine::LayerId</code> | The LayerId owning this item. Creation validates that it belongs to the current renderer. |
| [engine::TextInit::field::options](#api-engine-3a-3aTextInit-3a-3afield-3a-3aoptions) | <code>options: engine::TextOptions</code> | Replaces text alignment, width, snap and filter choices together. Layout-affecting changes invalidate retained text layout. |
| [engine::TextInit::field::palette](#api-engine-3a-3aTextInit-3a-3afield-3a-3apalette) | <code>palette: core::option::Option&lt;engine::Palette&gt;</code> | The palette a palette-lookup bitmap font is drawn with instead of its own (`BitmapFontColorMode::palette_lookup`). Other fonts ignore it. |
| [engine::TextInit::field::position](#api-engine-3a-3aTextInit-3a-3afield-3a-3aposition) | <code>position: engine::Vec2</code> | Places the item in logical layer coordinates before the layer transform. The value is not a physical window-pixel location. |
| [engine::TextInit::field::scale](#api-engine-3a-3aTextInit-3a-3afield-3a-3ascale) | <code>scale: engine::Vec2</code> | Stretch applied after layout, around `position`. |
| [engine::TextInit::field::text](#api-engine-3a-3aTextInit-3a-3afield-3a-3atext) | <code>text: alloc::string::String</code> | Owned UTF-8 label content. Empty text is valid and contributes no glyphs. |
| [engine::TextInit::field::visible](#api-engine-3a-3aTextInit-3a-3afield-3a-3avisible) | <code>visible: bool</code> | Whether the item draws. A hidden item keeps its place in the draw order and costs nothing to draw; showing it draws it there again. |
| [engine::TextInit::field::z](#api-engine-3a-3aTextInit-3a-3afield-3a-3az) | <code>z: i32</code> | Chooses item depth within its layer. Ordering uses layer priority first, then z and insertion order; changing z can require rebuilding render order. |
| [engine::TextInit::font_size_px](#api-engine-3a-3aTextInit-3a-3afont-5fsize-5fpx) | <code>fn font_size_px(self, font_size: u32) -&gt; Self</code> | Sets the requested nonzero text size in logical pixels. Bitmap metrics are scaled from native glyph height; zero size is rejected. The builder returns the updated initialization value for chaining. |
| [engine::TextInit::new](#api-engine-3a-3aTextInit-3a-3anew) | <code>fn new(font: engine::Font, layer: engine::LayerId) -&gt; Self</code> | Starts complete text initialization from a Font followed by its layer. Defaults include empty text, 16px size, white color and alpha blending. |
| [engine::TextInit::options](#api-engine-3a-3aTextInit-3a-3aoptions) | <code>fn options(self, options: engine::TextOptions) -&gt; Self</code> | Replaces text alignment, width, snap and filter choices together. Layout-affecting changes invalidate retained text layout. The builder returns the updated initialization value for chaining. |
| [engine::TextInit::palette](#api-engine-3a-3aTextInit-3a-3apalette) | <code>fn palette(self, palette: engine::Palette) -&gt; Self</code> | Draw a palette-lookup bitmap font with `palette` instead of its own, like a `PaletteVariant` of the font: one font serves every color set its letters come in. The font's mask applies, and the palette must cover every index the font draws. Other fonts ignore it. |
| [engine::TextInit::position](#api-engine-3a-3aTextInit-3a-3aposition) | <code>fn position(self, position: engine::Vec2) -&gt; Self</code> | Sets the top of the first line in layer coordinates. Alignment places the start, middle or end of each line at this x. |
| [engine::TextInit::scale](#api-engine-3a-3aTextInit-3a-3ascale) | <code>fn scale(self, scale: engine::Vec2) -&gt; Self</code> | Stretch the laid-out text around `position`, independently on x and y; negative values mirror it. Wrapping (`max_width`) and alignment apply before the stretch. Glyphs are stretched, not re-rasterized, so for large crisp TrueType text raise `font_size_px` instead. |
| [engine::TextInit::scale_uniform](#api-engine-3a-3aTextInit-3a-3ascale-5funiform) | <code>fn scale_uniform(self, scale: f32) -&gt; Self</code> | The same stretch on both axes. |
| [engine::TextInit::text](#api-engine-3a-3aTextInit-3a-3atext) | <code>fn text(self, text: impl core::convert::Into&lt;alloc::string::String&gt;) -&gt; Self</code> | Replaces the retained string and invalidates layout when applied. Use it when content changes rather than recreating the label each frame. |
| [engine::TextInit::visible](#api-engine-3a-3aTextInit-3a-3avisible) | <code>fn visible(self, visible: bool) -&gt; Self</code> | Shows or hides the text while keeping its place in the draw order. Load the font early. The first draw can still prepare glyphs and upload their pages. Defaults to true. The builder returns the updated initialization value for chaining. |
| [engine::TextInit::z](#api-engine-3a-3aTextInit-3a-3az) | <code>fn z(self, z: i32) -&gt; Self</code> | Chooses item depth within its layer. Ordering uses layer priority first, then z and insertion order; changing z can require rebuilding render order. The builder returns the updated initialization value for chaining. |

<a id="api-engine-3a-3aTextInit-3a-3ablend"></a>

#### `engine::TextInit::blend`

```rust
fn blend(self, blend: engine::BlendMode) -> Self
```

Implementation bounds:

```rust
impl engine::TextInit
```

Chooses source/destination pixel composition. Blend compatibility can split adjacent batches; retained item ordering is preserved. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L253)

<a id="api-engine-3a-3aTextInit-3a-3aclear-5fclip"></a>

#### `engine::TextInit::clear_clip`

```rust
fn clear_clip(self) -> Self
```

Implementation bounds:

```rust
impl engine::TextInit
```

Removes this item’s clip. A layer-level clip still applies if configured. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L268)

<a id="api-engine-3a-3aTextInit-3a-3aclear-5fcolor-5ftransform"></a>

#### `engine::TextInit::clear_color_transform`

```rust
fn clear_color_transform(self) -> Self
```

Implementation bounds:

```rust
impl engine::TextInit
```

Restores identity color-transform behavior while retaining ordinary color modulation and other draw settings. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L243)

<a id="api-engine-3a-3aTextInit-3a-3aclip"></a>

#### `engine::TextInit::clip`

```rust
fn clip(self, clip: engine::ItemClip) -> Self
```

Implementation bounds:

```rust
impl engine::TextInit
```

Assigns an item-local or logical screen-space clipping rectangle. It combines with layer clipping during final scissor resolution. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L258)

<a id="api-engine-3a-3aTextInit-3a-3acolor"></a>

#### `engine::TextInit::color`

```rust
fn color(self, color: engine::Color) -> Self
```

Implementation bounds:

```rust
impl engine::TextInit
```

Applies the text item’s straight-alpha tint. Preserved bitmap palette colors are multiplied by this color. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L233)

<a id="api-engine-3a-3aTextInit-3a-3acolor-5ftransform"></a>

#### `engine::TextInit::color_transform`

```rust
fn color_transform(self, color_transform: engine::ColorTransform) -> Self
```

Implementation bounds:

```rust
impl engine::TextInit
```

Applies desaturation, additive RGB and inversion in the renderer’s defined order. It changes draw state rather than mutating the source image. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L238)

<a id="api-engine-3a-3aTextInit-3a-3afield-3a-3ablend"></a>

#### `engine::TextInit::field::blend`

```rust
blend: engine::BlendMode
```

Chooses source/destination pixel composition. Blend compatibility can split adjacent batches; retained item ordering is preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L158)

<a id="api-engine-3a-3aTextInit-3a-3afield-3a-3aclip"></a>

#### `engine::TextInit::field::clip`

```rust
clip: core::option::Option<engine::ItemClip>
```

Optional item-local or screen-space clip. None disables only the item clip, not a layer clip.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L159)

<a id="api-engine-3a-3aTextInit-3a-3afield-3a-3acolor"></a>

#### `engine::TextInit::field::color`

```rust
color: engine::Color
```

Applies the text item’s straight-alpha tint. Preserved bitmap palette colors are multiplied by this color.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L155)

<a id="api-engine-3a-3aTextInit-3a-3afield-3a-3acolor-5ftransform"></a>

#### `engine::TextInit::field::color_transform`

```rust
color_transform: engine::ColorTransform
```

Per-item color-transform data. Identity leaves sampled RGB unchanged apart from ordinary modulation.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L156)

<a id="api-engine-3a-3aTextInit-3a-3afield-3a-3afont"></a>

#### `engine::TextInit::field::font`

```rust
font: engine::Font
```

Changes the Font used for this label. Pending fonts are retained without drawing until usable, and the change invalidates text layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L148)

<a id="api-engine-3a-3aTextInit-3a-3afield-3a-3afont-5fsize"></a>

#### `engine::TextInit::field::font_size`

```rust
font_size: u32
```

Requested text size in logical pixels; zero is invalid.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L149)

<a id="api-engine-3a-3aTextInit-3a-3afield-3a-3alayer"></a>

#### `engine::TextInit::field::layer`

```rust
layer: engine::LayerId
```

The LayerId owning this item. Creation validates that it belongs to the current renderer.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L150)

<a id="api-engine-3a-3aTextInit-3a-3afield-3a-3aoptions"></a>

#### `engine::TextInit::field::options`

```rust
options: engine::TextOptions
```

Replaces text alignment, width, snap and filter choices together. Layout-affecting changes invalidate retained text layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L157)

<a id="api-engine-3a-3aTextInit-3a-3afield-3a-3apalette"></a>

#### `engine::TextInit::field::palette`

```rust
palette: core::option::Option<engine::Palette>
```

The palette a palette-lookup bitmap font is drawn with instead of
its own (`BitmapFontColorMode::palette_lookup`). Other fonts ignore
it.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L166)

<a id="api-engine-3a-3aTextInit-3a-3afield-3a-3aposition"></a>

#### `engine::TextInit::field::position`

```rust
position: engine::Vec2
```

Places the item in logical layer coordinates before the layer transform. The value is not a physical window-pixel location.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L152)

<a id="api-engine-3a-3aTextInit-3a-3afield-3a-3ascale"></a>

#### `engine::TextInit::field::scale`

```rust
scale: engine::Vec2
```

Stretch applied after layout, around `position`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L154)

<a id="api-engine-3a-3aTextInit-3a-3afield-3a-3atext"></a>

#### `engine::TextInit::field::text`

```rust
text: alloc::string::String
```

Owned UTF-8 label content. Empty text is valid and contributes no glyphs.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L147)

<a id="api-engine-3a-3aTextInit-3a-3afield-3a-3avisible"></a>

#### `engine::TextInit::field::visible`

```rust
visible: bool
```

Whether the item draws. A hidden item keeps its place in the draw
order and costs nothing to draw; showing it draws it there again.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L162)

<a id="api-engine-3a-3aTextInit-3a-3afield-3a-3az"></a>

#### `engine::TextInit::field::z`

```rust
z: i32
```

Chooses item depth within its layer. Ordering uses layer priority first, then z and insertion order; changing z can require rebuilding render order.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L151)

<a id="api-engine-3a-3aTextInit-3a-3afont-5fsize-5fpx"></a>

#### `engine::TextInit::font_size_px`

```rust
fn font_size_px(self, font_size: u32) -> Self
```

Implementation bounds:

```rust
impl engine::TextInit
```

Sets the requested nonzero text size in logical pixels. Bitmap metrics are scaled from native glyph height; zero size is rejected. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L203)

<a id="api-engine-3a-3aTextInit-3a-3anew"></a>

#### `engine::TextInit::new`

```rust
fn new(font: engine::Font, layer: engine::LayerId) -> Self
```

Implementation bounds:

```rust
impl engine::TextInit
```

Starts complete text initialization from a Font followed by its layer. Defaults include empty text, 16px size, white color and alpha blending.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L170)

<a id="api-engine-3a-3aTextInit-3a-3aoptions"></a>

#### `engine::TextInit::options`

```rust
fn options(self, options: engine::TextOptions) -> Self
```

Implementation bounds:

```rust
impl engine::TextInit
```

Replaces text alignment, width, snap and filter choices together. Layout-affecting changes invalidate retained text layout. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L248)

<a id="api-engine-3a-3aTextInit-3a-3apalette"></a>

#### `engine::TextInit::palette`

```rust
fn palette(self, palette: engine::Palette) -> Self
```

Implementation bounds:

```rust
impl engine::TextInit
```

Draw a palette-lookup bitmap font with `palette` instead of its own,
like a `PaletteVariant` of the font: one font serves every color set
its letters come in. The font's mask applies, and the palette must
cover every index the font draws. Other fonts ignore it.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L198)

<a id="api-engine-3a-3aTextInit-3a-3aposition"></a>

#### `engine::TextInit::position`

```rust
fn position(self, position: engine::Vec2) -> Self
```

Implementation bounds:

```rust
impl engine::TextInit
```

Sets the top of the first line in layer coordinates. Alignment places the start, middle or end of each line at this x.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L213)

<a id="api-engine-3a-3aTextInit-3a-3ascale"></a>

#### `engine::TextInit::scale`

```rust
fn scale(self, scale: engine::Vec2) -> Self
```

Implementation bounds:

```rust
impl engine::TextInit
```

Stretch the laid-out text around `position`, independently on x and
y; negative values mirror it. Wrapping (`max_width`) and alignment
apply before the stretch. Glyphs are stretched, not re-rasterized, so
for large crisp TrueType text raise `font_size_px` instead.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L222)

<a id="api-engine-3a-3aTextInit-3a-3ascale-5funiform"></a>

#### `engine::TextInit::scale_uniform`

```rust
fn scale_uniform(self, scale: f32) -> Self
```

Implementation bounds:

```rust
impl engine::TextInit
```

The same stretch on both axes.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L228)

<a id="api-engine-3a-3aTextInit-3a-3atext"></a>

#### `engine::TextInit::text`

```rust
fn text(self, text: impl core::convert::Into<alloc::string::String>) -> Self
```

Implementation bounds:

```rust
impl engine::TextInit
```

Replaces the retained string and invalidates layout when applied. Use it when content changes rather than recreating the label each frame.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L189)

<a id="api-engine-3a-3aTextInit-3a-3avisible"></a>

#### `engine::TextInit::visible`

```rust
fn visible(self, visible: bool) -> Self
```

Implementation bounds:

```rust
impl engine::TextInit
```

Shows or hides the text while keeping its place in the draw order. Load the font early. The first draw can still prepare glyphs and upload their pages. Defaults to true. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L263)

<a id="api-engine-3a-3aTextInit-3a-3az"></a>

#### `engine::TextInit::z`

```rust
fn z(self, z: i32) -> Self
```

Implementation bounds:

```rust
impl engine::TextInit
```

Chooses item depth within its layer. Ordering uses layer priority first, then z and insertion order; changing z can require rebuilding render order. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L208)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::TextInit
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::TextInit
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::TextInit
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::TextInit
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::TextInit
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::TextInit
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::TextInit
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for T where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for T where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for T where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for T where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for T where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for T where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for T where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for T
```

</details>



## Continue

[Compare size and scale](@/concepts/text-layout.md#size-and-scale)
or [change the label](@/reference/text-mutation.md).
