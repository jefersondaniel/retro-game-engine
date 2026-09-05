+++
title = "Color"
[extra]
generated_by = "docs-generator"
+++

`Color` is straight-alpha floating-point RGBA data used for clear colors, palettes and item modulation. White leaves sampled colors unchanged under multiplication; an opaque rgb constructor supplies alpha one.

Use color modulation for tint/opacity and ColorTransform for effects such as additive flashes or grayscale. Color values are data, not a material identity, so ordinary per-item tints do not require separate resource objects.

## Use it

The helper composes the setting with existing retained state. Apply sprite updates only to sprite ItemIds; other item types have their own mutation builders.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-draw-state -->

```rust
pub fn highlight(ctx: &mut FrameContext<'_>, item: ItemId) -> anyhow::Result<()> {
    ctx.renderer.update_sprite(
        item,
        SpriteMutation::new()
            .color_mod(Color::rgba(1.0, 0.7, 0.7, 1.0))
            .color_transform(ColorTransform::grayscale(0.5))
            .blend(BlendMode::Alpha)
            .clip(ItemClip::screen(ClipRect::xywh(0.0, 0.0, 160.0, 90.0)?)),
    )
}
pub fn camera(ctx: &mut FrameContext<'_>, layer: LayerId) -> anyhow::Result<()> {
    ctx.renderer
        .set_layer_transform(layer, Transform2D::translation(vec2(-32.0, 0.0)))?;
    ctx.renderer
        .set_layer_clip(layer, LayerClip::screen_xywh(0.0, 0.0, 320.0, 180.0)?)
}
```
<!-- END COMPILED: reference-draw-state -->

<a id="api-engine-3a-3aColor"></a>

## API: `engine::Color`

```rust
struct Color
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L10)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::Color::BLACK](#api-engine-3a-3aColor-3a-3aBLACK) | <code>const BLACK: Self</code> | Opaque black: RGB zero, alpha one. Useful for clear colors and a zero additive RGB component. |
| [engine::Color::WHITE](#api-engine-3a-3aColor-3a-3aWHITE) | <code>const WHITE: Self</code> | Opaque white: every channel one. It is the identity color for multiplicative item modulation. |
| [engine::Color::field::a](#api-engine-3a-3aColor-3a-3afield-3a-3aa) | <code>a: f32</code> | Opacity component; RGB remains straight rather than premultiplied. Item modulation multiplies sampled alpha by this value. |
| [engine::Color::field::b](#api-engine-3a-3aColor-3a-3afield-3a-3ab) | <code>b: f32</code> | Blue component of straight-alpha color data. Palette construction requires finite channel values. |
| [engine::Color::field::g](#api-engine-3a-3aColor-3a-3afield-3a-3ag) | <code>g: f32</code> | Green component of straight-alpha color data. It is independent of alpha until the renderer applies blending. |
| [engine::Color::field::r](#api-engine-3a-3aColor-3a-3afield-3a-3ar) | <code>r: f32</code> | Red component of straight-alpha color data. Multiplicative item tint uses this channel against the sampled red value. |
| [engine::Color::modulate](#api-engine-3a-3aColor-3a-3amodulate) | <code>fn modulate(self, other: Self) -&gt; Self</code> | Multiplies corresponding RGBA channels, including alpha. White is the identity; this is not additive color transformation. |
| [engine::Color::rgb](#api-engine-3a-3aColor-3a-3argb) | <code>const fn rgb(r: f32, g: f32, b: f32) -&gt; Self</code> | Constructs opaque RGB by supplying alpha one. Use rgba when opacity must be explicit. |
| [engine::Color::rgba](#api-engine-3a-3aColor-3a-3argba) | <code>const fn rgba(r: f32, g: f32, b: f32, a: f32) -&gt; Self</code> | Constructs straight-alpha channel data directly. It does not allocate a texture or automatically premultiply RGB by alpha. |

<a id="api-engine-3a-3aColor-3a-3aBLACK"></a>

#### `engine::Color::BLACK`

```rust
const BLACK: Self
```

Implementation bounds:

```rust
impl engine::Color
```

Opaque black: RGB zero, alpha one. Useful for clear colors and a zero additive RGB component.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L18)

<a id="api-engine-3a-3aColor-3a-3aWHITE"></a>

#### `engine::Color::WHITE`

```rust
const WHITE: Self
```

Implementation bounds:

```rust
impl engine::Color
```

Opaque white: every channel one. It is the identity color for multiplicative item modulation.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L19)

<a id="api-engine-3a-3aColor-3a-3afield-3a-3aa"></a>

#### `engine::Color::field::a`

```rust
a: f32
```

Opacity component; RGB remains straight rather than premultiplied. Item modulation multiplies sampled alpha by this value.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L14)

<a id="api-engine-3a-3aColor-3a-3afield-3a-3ab"></a>

#### `engine::Color::field::b`

```rust
b: f32
```

Blue component of straight-alpha color data. Palette construction requires finite channel values.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L13)

<a id="api-engine-3a-3aColor-3a-3afield-3a-3ag"></a>

#### `engine::Color::field::g`

```rust
g: f32
```

Green component of straight-alpha color data. It is independent of alpha until the renderer applies blending.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L12)

<a id="api-engine-3a-3aColor-3a-3afield-3a-3ar"></a>

#### `engine::Color::field::r`

```rust
r: f32
```

Red component of straight-alpha color data. Multiplicative item tint uses this channel against the sampled red value.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L11)

<a id="api-engine-3a-3aColor-3a-3amodulate"></a>

#### `engine::Color::modulate`

```rust
fn modulate(self, other: Self) -> Self
```

Implementation bounds:

```rust
impl engine::Color
```

Multiplies corresponding RGBA channels, including alpha. White is the identity; this is not additive color transformation.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L29)

<a id="api-engine-3a-3aColor-3a-3argb"></a>

#### `engine::Color::rgb`

```rust
const fn rgb(r: f32, g: f32, b: f32) -> Self
```

Implementation bounds:

```rust
impl engine::Color
```

Constructs opaque RGB by supplying alpha one. Use rgba when opacity must be explicit.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L25)

<a id="api-engine-3a-3aColor-3a-3argba"></a>

#### `engine::Color::rgba`

```rust
const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self
```

Implementation bounds:

```rust
impl engine::Color
```

Constructs straight-alpha channel data directly. It does not allocate a texture or automatically premultiply RGB by alpha.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L21)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::Color
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::Color
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::Color
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::Color
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::Color
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::Color
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::Color
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::Color
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::Color
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::Color where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::Color where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::Color where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::Color where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::Color where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::Color where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::Color where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::Color
```

</details>



## Continue

Related types: [ColorTransform](/reference/color-transform/), [BlendMode](/reference/blend-mode/), [ItemClip](/reference/item-clip/), [LayerClip](/reference/layer-clip/).

[Blend and clip](/concepts/blending-clipping/) explains composition and clip spaces. [Layers and transforms](/concepts/layers-transforms/) connects those settings to scene coordinates.
