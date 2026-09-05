+++
title = "ClipRect"
[extra]
generated_by = "docs-generator"
+++

`ClipRect` describes a finite positive rectangle whose coordinate space is supplied by ItemClip or LayerClip. It is useful for panels, viewports and HUD boundaries without changing the source texture or mesh geometry.

The constructor rejects nonfinite coordinates and nonpositive dimensions. A transformed clip becomes conservative screen-aligned bounds for backend scissoring; it is not an arbitrary rotated mask or stencil shape.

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

<a id="api-engine-3a-3aClipRect"></a>

## API: `engine::ClipRect`

```rust
struct ClipRect
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L42)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::ClipRect::field::height](#api-engine-3a-3aClipRect-3a-3afield-3a-3aheight) | <code>height: f32</code> | Positive vertical extent in the coordinate space selected by its clip wrapper; containment is checked against the owning resource where applicable. |
| [engine::ClipRect::field::width](#api-engine-3a-3aClipRect-3a-3afield-3a-3awidth) | <code>width: f32</code> | Positive horizontal extent in the coordinate space selected by its clip wrapper; zero-sized checked rectangles are rejected. |
| [engine::ClipRect::field::x](#api-engine-3a-3aClipRect-3a-3afield-3a-3ax) | <code>x: f32</code> | Left coordinate in the coordinate space selected by its clip wrapper. It is not an already projected physical scissor coordinate. |
| [engine::ClipRect::field::y](#api-engine-3a-3aClipRect-3a-3afield-3a-3ay) | <code>y: f32</code> | Top coordinate in the coordinate space selected by its clip wrapper, increasing downward. |
| [engine::ClipRect::xywh](#api-engine-3a-3aClipRect-3a-3axywh) | <code>fn xywh(x: f32, y: f32, width: f32, height: f32) -&gt; engine::Result&lt;Self&gt;</code> | Validates finite coordinates and strictly positive width/height. Coordinate space is chosen later by the ItemClip or LayerClip wrapper. |

<a id="api-engine-3a-3aClipRect-3a-3afield-3a-3aheight"></a>

#### `engine::ClipRect::field::height`

```rust
height: f32
```

Positive vertical extent in the coordinate space selected by its clip wrapper; containment is checked against the owning resource where applicable.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L46)

<a id="api-engine-3a-3aClipRect-3a-3afield-3a-3awidth"></a>

#### `engine::ClipRect::field::width`

```rust
width: f32
```

Positive horizontal extent in the coordinate space selected by its clip wrapper; zero-sized checked rectangles are rejected.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L45)

<a id="api-engine-3a-3aClipRect-3a-3afield-3a-3ax"></a>

#### `engine::ClipRect::field::x`

```rust
x: f32
```

Left coordinate in the coordinate space selected by its clip wrapper. It is not an already projected physical scissor coordinate.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L43)

<a id="api-engine-3a-3aClipRect-3a-3afield-3a-3ay"></a>

#### `engine::ClipRect::field::y`

```rust
y: f32
```

Top coordinate in the coordinate space selected by its clip wrapper, increasing downward.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L44)

<a id="api-engine-3a-3aClipRect-3a-3axywh"></a>

#### `engine::ClipRect::xywh`

```rust
fn xywh(x: f32, y: f32, width: f32, height: f32) -> engine::Result<Self>
```

Implementation bounds:

```rust
impl engine::ClipRect
```

Validates finite coordinates and strictly positive width/height. Coordinate space is chosen later by the ItemClip or LayerClip wrapper.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L50)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::ClipRect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::ClipRect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::ClipRect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::ClipRect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::ClipRect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::ClipRect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::ClipRect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::ClipRect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::ClipRect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::ClipRect where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::ClipRect where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::ClipRect where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::ClipRect where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::ClipRect where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::ClipRect where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::ClipRect where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::ClipRect
```

</details>



## Continue

Related types: [Color](/reference/color/), [ColorTransform](/reference/color-transform/), [BlendMode](/reference/blend-mode/), [ItemClip](/reference/item-clip/).

[Blend and clip](/concepts/blending-clipping/) explains composition and clip spaces. [Layers and transforms](/concepts/layers-transforms/) connects those settings to scene coordinates.
