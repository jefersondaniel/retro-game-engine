+++
title = "ItemClip"
[extra]
generated_by = "docs-generator"
+++

`ItemClip` chooses whether an item's clipping rectangle moves with its local transform or stays fixed in logical screen coordinates. This makes scrolling content and fixed UI windows expressible without host scissor APIs.

The item clip combines with the layer clip. A local clip follows the retained item's transform before projection; a screen clip bypasses that local movement. Clear the clip through the relevant mutation builder when clipping is no longer wanted.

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

<a id="api-engine-3a-3aItemClip"></a>

## API: `engine::ItemClip`

```rust
enum ItemClip
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L76)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::ItemClip::Local](#api-engine-3a-3aItemClip-3a-3aLocal) | <code>Local(engine::ClipRect)</code> | A rectangle transformed from local coordinates into logical screen bounds. Rotated clips use conservative axis-aligned bounds. |
| [engine::ItemClip::Local::field::0](#api-engine-3a-3aItemClip-3a-3aLocal-3a-3afield-3a-3a0) | <code>0: engine::ClipRect</code> | The validated clipping rectangle in the enclosing local coordinate space, transformed before projection. |
| [engine::ItemClip::Screen](#api-engine-3a-3aItemClip-3a-3aScreen) | <code>Screen(engine::ClipRect)</code> | A fixed logical screen rectangle combined with other applicable clips before backend scissoring. |
| [engine::ItemClip::Screen::field::0](#api-engine-3a-3aItemClip-3a-3aScreen-3a-3afield-3a-3a0) | <code>0: engine::ClipRect</code> | The validated clipping rectangle in logical screen space, independent of the local transform. |
| [engine::ItemClip::local](#api-engine-3a-3aItemClip-3a-3alocal) | <code>const fn local(rect: engine::ClipRect) -&gt; Self</code> | Wraps a validated rectangle in local coordinates so it follows that transform before logical-to-physical projection. |
| [engine::ItemClip::local_xywh](#api-engine-3a-3aItemClip-3a-3alocal-5fxywh) | <code>fn local_xywh(x: f32, y: f32, width: f32, height: f32) -&gt; engine::Result&lt;Self&gt;</code> | Validates positive finite dimensions and constructs a local-space clip in one call. Invalid rectangle values return an error. |
| [engine::ItemClip::screen](#api-engine-3a-3aItemClip-3a-3ascreen) | <code>const fn screen(rect: engine::ClipRect) -&gt; Self</code> | Wraps a validated rectangle in logical screen coordinates; it stays fixed relative to the viewport rather than following the local transform. |
| [engine::ItemClip::screen_xywh](#api-engine-3a-3aItemClip-3a-3ascreen-5fxywh) | <code>fn screen_xywh(x: f32, y: f32, width: f32, height: f32) -&gt; engine::Result&lt;Self&gt;</code> | Validates positive finite dimensions and constructs a logical screen-space clip. These values are not physical window pixels. |

<a id="api-engine-3a-3aItemClip-3a-3aLocal"></a>

#### `engine::ItemClip::Local`

```rust
Local(engine::ClipRect)
```

A rectangle transformed from local coordinates into logical screen bounds. Rotated clips use conservative axis-aligned bounds.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L77)

<a id="api-engine-3a-3aItemClip-3a-3aLocal-3a-3afield-3a-3a0"></a>

#### `engine::ItemClip::Local::field::0`

```rust
0: engine::ClipRect
```

The validated clipping rectangle in the enclosing local coordinate space, transformed before projection.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L77)

<a id="api-engine-3a-3aItemClip-3a-3aScreen"></a>

#### `engine::ItemClip::Screen`

```rust
Screen(engine::ClipRect)
```

A fixed logical screen rectangle combined with other applicable clips before backend scissoring.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L78)

<a id="api-engine-3a-3aItemClip-3a-3aScreen-3a-3afield-3a-3a0"></a>

#### `engine::ItemClip::Screen::field::0`

```rust
0: engine::ClipRect
```

The validated clipping rectangle in logical screen space, independent of the local transform.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L78)

<a id="api-engine-3a-3aItemClip-3a-3alocal"></a>

#### `engine::ItemClip::local`

```rust
const fn local(rect: engine::ClipRect) -> Self
```

Implementation bounds:

```rust
impl engine::ItemClip
```

Wraps a validated rectangle in local coordinates so it follows that transform before logical-to-physical projection.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L82)

<a id="api-engine-3a-3aItemClip-3a-3alocal-5fxywh"></a>

#### `engine::ItemClip::local_xywh`

```rust
fn local_xywh(x: f32, y: f32, width: f32, height: f32) -> engine::Result<Self>
```

Implementation bounds:

```rust
impl engine::ItemClip
```

Validates positive finite dimensions and constructs a local-space clip in one call. Invalid rectangle values return an error.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L86)

<a id="api-engine-3a-3aItemClip-3a-3ascreen"></a>

#### `engine::ItemClip::screen`

```rust
const fn screen(rect: engine::ClipRect) -> Self
```

Implementation bounds:

```rust
impl engine::ItemClip
```

Wraps a validated rectangle in logical screen coordinates; it stays fixed relative to the viewport rather than following the local transform.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L90)

<a id="api-engine-3a-3aItemClip-3a-3ascreen-5fxywh"></a>

#### `engine::ItemClip::screen_xywh`

```rust
fn screen_xywh(x: f32, y: f32, width: f32, height: f32) -> engine::Result<Self>
```

Implementation bounds:

```rust
impl engine::ItemClip
```

Validates positive finite dimensions and constructs a logical screen-space clip. These values are not physical window pixels.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L94)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::ItemClip
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::ItemClip
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::ItemClip
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::ItemClip
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::ItemClip
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::ItemClip
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::ItemClip
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::ItemClip
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::ItemClip
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::ItemClip where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::ItemClip where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::ItemClip where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::ItemClip where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::ItemClip where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::ItemClip where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::ItemClip where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::ItemClip
```

</details>



## Continue

Related types: [Color](/reference/color/), [ColorTransform](/reference/color-transform/), [BlendMode](/reference/blend-mode/), [LayerClip](/reference/layer-clip/).

[Blend and clip](/concepts/blending-clipping/) explains composition and clip spaces. [Layers and transforms](/concepts/layers-transforms/) connects those settings to scene coordinates.
