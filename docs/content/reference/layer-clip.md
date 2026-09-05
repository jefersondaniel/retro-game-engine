+++
title = "LayerClip"
[extra]
generated_by = "docs-generator"
+++

`LayerClip` constrains every item in a layer using either layer coordinates or logical screen coordinates. It complements layer transforms: world-space content can move while a screen-space viewport boundary stays still.

Clips combine with per-item clipping and are projected by the host. Rotated transformed rectangles use conservative axis-aligned bounds, so this type does not promise a rotated stencil mask.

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

<a id="api-engine-3a-3aLayerClip"></a>

## API: `engine::LayerClip`

```rust
enum LayerClip
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L100)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::LayerClip::Layer](#api-engine-3a-3aLayerClip-3a-3aLayer) | <code>Layer(engine::ClipRect)</code> | A rectangle transformed from layer coordinates into logical screen bounds. Rotated clips use conservative axis-aligned bounds. |
| [engine::LayerClip::Layer::field::0](#api-engine-3a-3aLayerClip-3a-3aLayer-3a-3afield-3a-3a0) | <code>0: engine::ClipRect</code> | The validated clipping rectangle in the enclosing layer coordinate space, transformed before projection. |
| [engine::LayerClip::Screen](#api-engine-3a-3aLayerClip-3a-3aScreen) | <code>Screen(engine::ClipRect)</code> | A fixed logical screen rectangle combined with other applicable clips before backend scissoring. |
| [engine::LayerClip::Screen::field::0](#api-engine-3a-3aLayerClip-3a-3aScreen-3a-3afield-3a-3a0) | <code>0: engine::ClipRect</code> | The validated clipping rectangle in logical screen space, independent of the local transform. |
| [engine::LayerClip::layer](#api-engine-3a-3aLayerClip-3a-3alayer) | <code>const fn layer(rect: engine::ClipRect) -&gt; Self</code> | Wraps a validated rectangle in layer coordinates so it follows that transform before logical-to-physical projection. |
| [engine::LayerClip::layer_xywh](#api-engine-3a-3aLayerClip-3a-3alayer-5fxywh) | <code>fn layer_xywh(x: f32, y: f32, width: f32, height: f32) -&gt; engine::Result&lt;Self&gt;</code> | Validates positive finite dimensions and constructs a layer-space clip in one call. Invalid rectangle values return an error. |
| [engine::LayerClip::screen](#api-engine-3a-3aLayerClip-3a-3ascreen) | <code>const fn screen(rect: engine::ClipRect) -&gt; Self</code> | Wraps a validated rectangle in logical screen coordinates; it stays fixed relative to the viewport rather than following the local transform. |
| [engine::LayerClip::screen_xywh](#api-engine-3a-3aLayerClip-3a-3ascreen-5fxywh) | <code>fn screen_xywh(x: f32, y: f32, width: f32, height: f32) -&gt; engine::Result&lt;Self&gt;</code> | Validates positive finite dimensions and constructs a logical screen-space clip. These values are not physical window pixels. |

<a id="api-engine-3a-3aLayerClip-3a-3aLayer"></a>

#### `engine::LayerClip::Layer`

```rust
Layer(engine::ClipRect)
```

A rectangle transformed from layer coordinates into logical screen bounds. Rotated clips use conservative axis-aligned bounds.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L101)

<a id="api-engine-3a-3aLayerClip-3a-3aLayer-3a-3afield-3a-3a0"></a>

#### `engine::LayerClip::Layer::field::0`

```rust
0: engine::ClipRect
```

The validated clipping rectangle in the enclosing layer coordinate space, transformed before projection.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L101)

<a id="api-engine-3a-3aLayerClip-3a-3aScreen"></a>

#### `engine::LayerClip::Screen`

```rust
Screen(engine::ClipRect)
```

A fixed logical screen rectangle combined with other applicable clips before backend scissoring.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L102)

<a id="api-engine-3a-3aLayerClip-3a-3aScreen-3a-3afield-3a-3a0"></a>

#### `engine::LayerClip::Screen::field::0`

```rust
0: engine::ClipRect
```

The validated clipping rectangle in logical screen space, independent of the local transform.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L102)

<a id="api-engine-3a-3aLayerClip-3a-3alayer"></a>

#### `engine::LayerClip::layer`

```rust
const fn layer(rect: engine::ClipRect) -> Self
```

Implementation bounds:

```rust
impl engine::LayerClip
```

Wraps a validated rectangle in layer coordinates so it follows that transform before logical-to-physical projection.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L106)

<a id="api-engine-3a-3aLayerClip-3a-3alayer-5fxywh"></a>

#### `engine::LayerClip::layer_xywh`

```rust
fn layer_xywh(x: f32, y: f32, width: f32, height: f32) -> engine::Result<Self>
```

Implementation bounds:

```rust
impl engine::LayerClip
```

Validates positive finite dimensions and constructs a layer-space clip in one call. Invalid rectangle values return an error.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L110)

<a id="api-engine-3a-3aLayerClip-3a-3ascreen"></a>

#### `engine::LayerClip::screen`

```rust
const fn screen(rect: engine::ClipRect) -> Self
```

Implementation bounds:

```rust
impl engine::LayerClip
```

Wraps a validated rectangle in logical screen coordinates; it stays fixed relative to the viewport rather than following the local transform.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L114)

<a id="api-engine-3a-3aLayerClip-3a-3ascreen-5fxywh"></a>

#### `engine::LayerClip::screen_xywh`

```rust
fn screen_xywh(x: f32, y: f32, width: f32, height: f32) -> engine::Result<Self>
```

Implementation bounds:

```rust
impl engine::LayerClip
```

Validates positive finite dimensions and constructs a logical screen-space clip. These values are not physical window pixels.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L118)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::LayerClip
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::LayerClip
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::LayerClip
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::LayerClip
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::LayerClip
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::LayerClip
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::LayerClip
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::LayerClip
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::LayerClip
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::LayerClip where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::LayerClip where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::LayerClip where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::LayerClip where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::LayerClip where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::LayerClip where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::LayerClip where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::LayerClip
```

</details>



## Continue

Related types: [Color](/reference/color/), [ColorTransform](/reference/color-transform/), [BlendMode](/reference/blend-mode/), [ItemClip](/reference/item-clip/).

[Blend and clip](/concepts/blending-clipping/) explains composition and clip spaces. [Layers and transforms](/concepts/layers-transforms/) connects those settings to scene coordinates.
