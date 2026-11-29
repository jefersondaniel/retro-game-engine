+++
title = "TextMutation"
[extra]
generated_by = "docs-generator"
+++

`TextMutation` updates selected properties of a retained text item. Use it for score strings, font changes or positioning without destroying and rebuilding the label every frame.

Content, font, size and layout-option changes invalidate layout as needed; unrelated properties remain unchanged. Use explicit clear operations for clips or color transforms. Text uses its own mutation type rather than sprite-scale or flip controls.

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

<a id="api-engine-3a-3aTextMutation"></a>

## API: `engine::TextMutation`

```rust
struct TextMutation
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L275)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::TextMutation::blend](#api-engine-3a-3aTextMutation-3a-3ablend) | <code>fn blend(self, blend: engine::BlendMode) -&gt; Self</code> | Chooses source/destination pixel composition. Blend compatibility can split adjacent batches; retained item ordering is preserved. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::TextMutation::clear_clip](#api-engine-3a-3aTextMutation-3a-3aclear-5fclip) | <code>fn clear_clip(self) -&gt; Self</code> | Removes this item’s clip. A layer-level clip still applies if configured. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::TextMutation::clear_color_transform](#api-engine-3a-3aTextMutation-3a-3aclear-5fcolor-5ftransform) | <code>fn clear_color_transform(self) -&gt; Self</code> | Restores identity color-transform behavior while retaining ordinary color modulation and other draw settings. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::TextMutation::clear_palette](#api-engine-3a-3aTextMutation-3a-3aclear-5fpalette) | <code>fn clear_palette(self) -&gt; Self</code> | Draw the font with its own palette again. |
| [engine::TextMutation::clip](#api-engine-3a-3aTextMutation-3a-3aclip) | <code>fn clip(self, clip: engine::ItemClip) -&gt; Self</code> | Assigns an item-local or logical screen-space clipping rectangle. It combines with layer clipping during final scissor resolution. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::TextMutation::color](#api-engine-3a-3aTextMutation-3a-3acolor) | <code>fn color(self, color: engine::Color) -&gt; Self</code> | Applies the text item’s straight-alpha tint. Preserved bitmap palette colors are multiplied by this color. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::TextMutation::color_transform](#api-engine-3a-3aTextMutation-3a-3acolor-5ftransform) | <code>fn color_transform(self, color_transform: engine::ColorTransform) -&gt; Self</code> | Applies desaturation, additive RGB and inversion in the renderer’s defined order. It changes draw state rather than mutating the source image. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::TextMutation::font](#api-engine-3a-3aTextMutation-3a-3afont) | <code>fn font(self, font: engine::Font) -&gt; Self</code> | Changes the Font used for this label. Pending fonts are retained without drawing until usable, and the change invalidates text layout. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::TextMutation::font_size_px](#api-engine-3a-3aTextMutation-3a-3afont-5fsize-5fpx) | <code>fn font_size_px(self, font_size: u32) -&gt; Self</code> | Sets the requested nonzero text size in logical pixels. Bitmap metrics are scaled from native glyph height; zero size is rejected. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::TextMutation::new](#api-engine-3a-3aTextMutation-3a-3anew) | <code>fn new() -&gt; Self</code> | Creates an empty partial update; applying it leaves the retained item unchanged. |
| [engine::TextMutation::options](#api-engine-3a-3aTextMutation-3a-3aoptions) | <code>fn options(self, options: engine::TextOptions) -&gt; Self</code> | Replaces text alignment, width, snap and filter choices together. Layout-affecting changes invalidate retained text layout. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::TextMutation::palette](#api-engine-3a-3aTextMutation-3a-3apalette) | <code>fn palette(self, palette: engine::Palette) -&gt; Self</code> | See `TextInit::palette`. |
| [engine::TextMutation::position](#api-engine-3a-3aTextMutation-3a-3aposition) | <code>fn position(self, position: engine::Vec2) -&gt; Self</code> | Places the item in logical layer coordinates before the layer transform. The value is not a physical window-pixel location. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::TextMutation::scale](#api-engine-3a-3aTextMutation-3a-3ascale) | <code>fn scale(self, scale: engine::Vec2) -&gt; Self</code> | See `TextInit::scale`. |
| [engine::TextMutation::scale_uniform](#api-engine-3a-3aTextMutation-3a-3ascale-5funiform) | <code>fn scale_uniform(self, scale: f32) -&gt; Self</code> | The same stretch on both axes. |
| [engine::TextMutation::text](#api-engine-3a-3aTextMutation-3a-3atext) | <code>fn text(self, text: impl core::convert::Into&lt;alloc::string::String&gt;) -&gt; Self</code> | Replaces the retained string and invalidates layout when applied. Use it when content changes rather than recreating the label each frame. |
| [engine::TextMutation::visible](#api-engine-3a-3aTextMutation-3a-3avisible) | <code>fn visible(self, visible: bool) -&gt; Self</code> | Shows or hides the item without destroying it, so pooled items can be reused; the item keeps its place in the draw order. An item draws only while it and its layer are visible. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::TextMutation::z](#api-engine-3a-3aTextMutation-3a-3az) | <code>fn z(self, z: i32) -&gt; Self</code> | Chooses item depth within its layer. Ordering uses layer priority first, then z and insertion order; changing z can require rebuilding render order. Only this selected patch property changes; unmentioned fields are preserved. |

<a id="api-engine-3a-3aTextMutation-3a-3ablend"></a>

#### `engine::TextMutation::blend`

```rust
fn blend(self, blend: engine::BlendMode) -> Self
```

Implementation bounds:

```rust
impl engine::TextMutation
```

Chooses source/destination pixel composition. Blend compatibility can split adjacent batches; retained item ordering is preserved. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L365)

<a id="api-engine-3a-3aTextMutation-3a-3aclear-5fclip"></a>

#### `engine::TextMutation::clear_clip`

```rust
fn clear_clip(self) -> Self
```

Implementation bounds:

```rust
impl engine::TextMutation
```

Removes this item’s clip. A layer-level clip still applies if configured. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L380)

<a id="api-engine-3a-3aTextMutation-3a-3aclear-5fcolor-5ftransform"></a>

#### `engine::TextMutation::clear_color_transform`

```rust
fn clear_color_transform(self) -> Self
```

Implementation bounds:

```rust
impl engine::TextMutation
```

Restores identity color-transform behavior while retaining ordinary color modulation and other draw settings. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L355)

<a id="api-engine-3a-3aTextMutation-3a-3aclear-5fpalette"></a>

#### `engine::TextMutation::clear_palette`

```rust
fn clear_palette(self) -> Self
```

Implementation bounds:

```rust
impl engine::TextMutation
```

Draw the font with its own palette again.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L303)

<a id="api-engine-3a-3aTextMutation-3a-3aclip"></a>

#### `engine::TextMutation::clip`

```rust
fn clip(self, clip: engine::ItemClip) -> Self
```

Implementation bounds:

```rust
impl engine::TextMutation
```

Assigns an item-local or logical screen-space clipping rectangle. It combines with layer clipping during final scissor resolution. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L370)

<a id="api-engine-3a-3aTextMutation-3a-3acolor"></a>

#### `engine::TextMutation::color`

```rust
fn color(self, color: engine::Color) -> Self
```

Implementation bounds:

```rust
impl engine::TextMutation
```

Applies the text item’s straight-alpha tint. Preserved bitmap palette colors are multiplied by this color. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L345)

<a id="api-engine-3a-3aTextMutation-3a-3acolor-5ftransform"></a>

#### `engine::TextMutation::color_transform`

```rust
fn color_transform(self, color_transform: engine::ColorTransform) -> Self
```

Implementation bounds:

```rust
impl engine::TextMutation
```

Applies desaturation, additive RGB and inversion in the renderer’s defined order. It changes draw state rather than mutating the source image. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L350)

<a id="api-engine-3a-3aTextMutation-3a-3afont"></a>

#### `engine::TextMutation::font`

```rust
fn font(self, font: engine::Font) -> Self
```

Implementation bounds:

```rust
impl engine::TextMutation
```

Changes the Font used for this label. Pending fonts are retained without drawing until usable, and the change invalidates text layout. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L313)

<a id="api-engine-3a-3aTextMutation-3a-3afont-5fsize-5fpx"></a>

#### `engine::TextMutation::font_size_px`

```rust
fn font_size_px(self, font_size: u32) -> Self
```

Implementation bounds:

```rust
impl engine::TextMutation
```

Sets the requested nonzero text size in logical pixels. Bitmap metrics are scaled from native glyph height; zero size is rejected. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L318)

<a id="api-engine-3a-3aTextMutation-3a-3anew"></a>

#### `engine::TextMutation::new`

```rust
fn new() -> Self
```

Implementation bounds:

```rust
impl engine::TextMutation
```

Creates an empty partial update; applying it leaves the retained item unchanged.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L292)

<a id="api-engine-3a-3aTextMutation-3a-3aoptions"></a>

#### `engine::TextMutation::options`

```rust
fn options(self, options: engine::TextOptions) -> Self
```

Implementation bounds:

```rust
impl engine::TextMutation
```

Replaces text alignment, width, snap and filter choices together. Layout-affecting changes invalidate retained text layout. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L360)

<a id="api-engine-3a-3aTextMutation-3a-3apalette"></a>

#### `engine::TextMutation::palette`

```rust
fn palette(self, palette: engine::Palette) -> Self
```

Implementation bounds:

```rust
impl engine::TextMutation
```

See `TextInit::palette`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L297)

<a id="api-engine-3a-3aTextMutation-3a-3aposition"></a>

#### `engine::TextMutation::position`

```rust
fn position(self, position: engine::Vec2) -> Self
```

Implementation bounds:

```rust
impl engine::TextMutation
```

Places the item in logical layer coordinates before the layer transform. The value is not a physical window-pixel location. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L328)

<a id="api-engine-3a-3aTextMutation-3a-3ascale"></a>

#### `engine::TextMutation::scale`

```rust
fn scale(self, scale: engine::Vec2) -> Self
```

Implementation bounds:

```rust
impl engine::TextMutation
```

See `TextInit::scale`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L334)

<a id="api-engine-3a-3aTextMutation-3a-3ascale-5funiform"></a>

#### `engine::TextMutation::scale_uniform`

```rust
fn scale_uniform(self, scale: f32) -> Self
```

Implementation bounds:

```rust
impl engine::TextMutation
```

The same stretch on both axes.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L340)

<a id="api-engine-3a-3aTextMutation-3a-3atext"></a>

#### `engine::TextMutation::text`

```rust
fn text(self, text: impl core::convert::Into<alloc::string::String>) -> Self
```

Implementation bounds:

```rust
impl engine::TextMutation
```

Replaces the retained string and invalidates layout when applied. Use it when content changes rather than recreating the label each frame.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L308)

<a id="api-engine-3a-3aTextMutation-3a-3avisible"></a>

#### `engine::TextMutation::visible`

```rust
fn visible(self, visible: bool) -> Self
```

Implementation bounds:

```rust
impl engine::TextMutation
```

Shows or hides the item without destroying it, so pooled items can be reused; the item keeps its place in the draw order. An item draws only while it and its layer are visible. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L375)

<a id="api-engine-3a-3aTextMutation-3a-3az"></a>

#### `engine::TextMutation::z`

```rust
fn z(self, z: i32) -> Self
```

Implementation bounds:

```rust
impl engine::TextMutation
```

Chooses item depth within its layer. Ordering uses layer priority first, then z and insertion order; changing z can require rebuilding render order. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L323)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::TextMutation
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::TextMutation
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::TextMutation
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::TextMutation
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::TextMutation
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::TextMutation
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::TextMutation
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::TextMutation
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

Related types: [Font](@/reference/font.md), [TextInit](@/reference/text-init.md), [TextOptions](@/reference/text-options.md), [BitmapFontData](@/reference/bitmap-font-data.md).

[Text and fonts](@/concepts/text-fonts.md) connects fonts to retained labels. [Add text and sound](@/tutorials/add-text-and-sound.md) builds a changing score display.
