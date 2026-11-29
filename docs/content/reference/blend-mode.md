+++
title = "BlendMode"
[extra]
generated_by = "docs-generator"
+++

`BlendMode` controls how a rendered item combines with the pixels already in the target. Alpha blending is the ordinary sprite/text default; other modes support additive light, subtraction, multiplication and explicitly weighted source/destination composition. In every mode a fully transparent pixel leaves the screen unchanged, so a sprite's transparent background never shows, whatever the mode ([Blend modes](@/concepts/blending-clipping.md#blend-modes)).

Blend mode belongs to retained draw state, not the image resource. It can change batching boundaries because adjacent items must have compatible blending to share a draw. Preserve item order when choosing effects; the engine does not reorder overlapping objects to optimize a mode.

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

<a id="api-engine-3a-3aBlendMode"></a>

## API: `engine::BlendMode`

```rust
enum BlendMode
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L20)

Available in the checked configurations: libretro, native, wasm.

How an item's color combines with what is already drawn (ADR 0032).

`S` is the item's color after the color transform, `a` its alpha
(texture alpha times `color_mod` alpha), and `D` the destination. Every
mode weights the source by `a`, so fully transparent texels leave the
destination unchanged in every mode: masked sprites never touch their
bounding rectangle. Results clamp to `0.0..=1.0`.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::BlendMode::Add](#api-engine-3a-3aBlendMode-3a-3aAdd) | <code>Add</code> | `D + S·a`. |
| [engine::BlendMode::Alpha](#api-engine-3a-3aBlendMode-3a-3aAlpha) | <code>Alpha</code> | `S·a + D·(1 - a)`, standard transparency. The default. |
| [engine::BlendMode::AlphaSrcDst](#api-engine-3a-3aBlendMode-3a-3aAlphaSrcDst) | <code>AlphaSrcDst { src: engine::BlendWeight, dst: engine::BlendWeight }</code> | `S·src + D·dst` where opaque, blending toward `D` as `a` falls (ADR 0059). `(ONE, ONE)` equals `Add`, and `(1 - w, w)` is a translucent draw with weight `w` on the destination. |
| [engine::BlendMode::AlphaSrcDst::field::dst](#api-engine-3a-3aBlendMode-3a-3aAlphaSrcDst-3a-3afield-3a-3adst) | <code>dst: engine::BlendWeight</code> | Destination weight from 0.0 to 1.0. It applies under opaque texels; transparent texels keep the full destination. |
| [engine::BlendMode::AlphaSrcDst::field::src](#api-engine-3a-3aBlendMode-3a-3aAlphaSrcDst-3a-3afield-3a-3asrc) | <code>src: engine::BlendWeight</code> | Source weight from 0.0 to 1.0, kept at full float precision. It multiplies the alpha-weighted source color. |
| [engine::BlendMode::Multiply](#api-engine-3a-3aBlendMode-3a-3aMultiply) | <code>Multiply</code> | `D·S` where opaque, blending toward `D` as `a` falls. |
| [engine::BlendMode::None](#api-engine-3a-3aBlendMode-3a-3aNone) | <code>None</code> | Replace: writes `S·a` and `a`, ignoring the destination. |
| [engine::BlendMode::Subtract](#api-engine-3a-3aBlendMode-3a-3aSubtract) | <code>Subtract</code> | `D - S·a`. |
| [engine::BlendMode::alpha_src_dst](#api-engine-3a-3aBlendMode-3a-3aalpha-5fsrc-5fdst) | <code>fn alpha_src_dst(src: f32, dst: f32) -&gt; engine::Result&lt;Self&gt;</code> | [`BlendMode::AlphaSrcDst`](@/reference/blend-mode.md#api-engine-3a-3aBlendMode-3a-3aAlphaSrcDst) with source and destination weights from `0.0` to `1.0`. Fails on a weight outside that range or not finite. |
| [engine::BlendMode::alpha_src_dst_u8](#api-engine-3a-3aBlendMode-3a-3aalpha-5fsrc-5fdst-5fu8) | <code>const fn alpha_src_dst_u8(src: u8, dst: u8) -&gt; Self</code> | [`BlendMode::AlphaSrcDst`](@/reference/blend-mode.md#api-engine-3a-3aBlendMode-3a-3aAlphaSrcDst) with source and destination weights in `0..=255` units (255 is 1.0). |

<a id="api-engine-3a-3aBlendMode-3a-3aAdd"></a>

#### `engine::BlendMode::Add`

```rust
Add
```

`D + S·a`.

Adds the alpha-weighted source to the destination, useful for light-like effects. Transparent texels add nothing.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L26)

<a id="api-engine-3a-3aBlendMode-3a-3aAlpha"></a>

#### `engine::BlendMode::Alpha`

```rust
Alpha
```

`S·a + D·(1 - a)`, standard transparency. The default.

Uses conventional source-alpha composition over the destination. This is the default for retained items.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L24)

<a id="api-engine-3a-3aBlendMode-3a-3aAlphaSrcDst"></a>

#### `engine::BlendMode::AlphaSrcDst`

```rust
AlphaSrcDst { src: engine::BlendWeight, dst: engine::BlendWeight }
```

`S·src + D·dst` where opaque, blending toward `D` as `a` falls
(ADR 0059). `(ONE, ONE)` equals `Add`, and `(1 - w, w)` is a
translucent draw with weight `w` on the destination.

Weighted blend S·src + D·dst on opaque texels, fading toward the unchanged destination as source alpha falls, so masked sprites never darken their bounding rectangle. Different weights split batches.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L34)

<a id="api-engine-3a-3aBlendMode-3a-3aAlphaSrcDst-3a-3afield-3a-3adst"></a>

#### `engine::BlendMode::AlphaSrcDst::field::dst`

```rust
dst: engine::BlendWeight
```

Destination weight from 0.0 to 1.0. It applies under opaque texels; transparent texels keep the full destination.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L34)

<a id="api-engine-3a-3aBlendMode-3a-3aAlphaSrcDst-3a-3afield-3a-3asrc"></a>

#### `engine::BlendMode::AlphaSrcDst::field::src`

```rust
src: engine::BlendWeight
```

Source weight from 0.0 to 1.0, kept at full float precision. It multiplies the alpha-weighted source color.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L34)

<a id="api-engine-3a-3aBlendMode-3a-3aMultiply"></a>

#### `engine::BlendMode::Multiply`

```rust
Multiply
```

`D·S` where opaque, blending toward `D` as `a` falls.

Multiplies the destination by the source color to darken or tint existing pixels, fading toward the unchanged destination as source alpha falls.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L30)

<a id="api-engine-3a-3aBlendMode-3a-3aNone"></a>

#### `engine::BlendMode::None`

```rust
None
```

Replace: writes `S·a` and `a`, ignoring the destination.

Disables blending: the item writes its premultiplied color and alpha over the destination. Transparent texels write zero rather than preserving the destination.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L22)

<a id="api-engine-3a-3aBlendMode-3a-3aSubtract"></a>

#### `engine::BlendMode::Subtract`

```rust
Subtract
```

`D - S·a`.

Subtracts alpha-weighted source color from the destination. Draw order still matters for overlapping items.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L28)

<a id="api-engine-3a-3aBlendMode-3a-3aalpha-5fsrc-5fdst"></a>

#### `engine::BlendMode::alpha_src_dst`

```rust
fn alpha_src_dst(src: f32, dst: f32) -> engine::Result<Self>
```

Implementation bounds:

```rust
impl engine::BlendMode
```

[`BlendMode::AlphaSrcDst`](@/reference/blend-mode.md#api-engine-3a-3aBlendMode-3a-3aAlphaSrcDst) with source and destination weights from
`0.0` to `1.0`. Fails on a weight outside that range or not finite.

Builds a weighted blend from source and destination weights from 0.0 to 1.0, kept exact, for weights in units other than 255ths. Fails on a weight outside that range or not finite.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L49)

<a id="api-engine-3a-3aBlendMode-3a-3aalpha-5fsrc-5fdst-5fu8"></a>

#### `engine::BlendMode::alpha_src_dst_u8`

```rust
const fn alpha_src_dst_u8(src: u8, dst: u8) -> Self
```

Implementation bounds:

```rust
impl engine::BlendMode
```

[`BlendMode::AlphaSrcDst`](@/reference/blend-mode.md#api-engine-3a-3aBlendMode-3a-3aAlphaSrcDst) with source and destination weights in
`0..=255` units (255 is 1.0).

Builds a weighted blend from source and destination weights in 0..=255 units, where 255 is 1.0. (255, 255) equals Add; (255 - w, w) is a translucent draw.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L40)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::BlendMode::impl::core::default::Default::default](#api-engine-3a-3aBlendMode-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault) | <code>fn default() -&gt; Self</code> | Chooses Alpha composition, the conventional source-over mode used by retained items. |

<a id="api-engine-3a-3aBlendMode-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault"></a>

#### `engine::BlendMode::impl::core::default::Default::default`

```rust
fn default() -> Self
```

Implementation bounds:

```rust
impl core::default::Default for engine::BlendMode
```

Chooses Alpha composition, the conventional source-over mode used by retained items.

[Trait documentation: `core::default::Default`](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L110)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::BlendMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::BlendMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::BlendMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::BlendMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::BlendMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::BlendMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::BlendMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::BlendMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::BlendMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::BlendMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::BlendMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::BlendMode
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

Related types: [Color](@/reference/color.md), [ColorTransform](@/reference/color-transform.md), [ItemClip](@/reference/item-clip.md), [LayerClip](@/reference/layer-clip.md).

[Blend and clip](@/concepts/blending-clipping.md) explains composition and clip spaces. [Layers and transforms](@/concepts/layers-transforms.md) connects those settings to scene coordinates.
