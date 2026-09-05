+++
title = "BlendMode"
[extra]
generated_by = "docs-generator"
+++

`BlendMode` controls how a rendered item combines with the pixels already in the target. Alpha blending is the ordinary sprite/text default; other modes support additive light, subtraction and explicitly weighted source/destination composition.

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L13)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::BlendMode::Add](#api-engine-3a-3aBlendMode-3a-3aAdd) | <code>Add</code> | Adds the alpha-weighted source to the destination, useful for light-like effects. The current backend shares this behavior with AddAlpha. |
| [engine::BlendMode::Add1](#api-engine-3a-3aBlendMode-3a-3aAdd1) | <code>Add1</code> | Adds the source directly with unit source and destination factors. Unlike Add, its RGB source factor is not source alpha. |
| [engine::BlendMode::AddAlpha](#api-engine-3a-3aBlendMode-3a-3aAddAlpha) | <code>AddAlpha</code> | Adds alpha-weighted source to destination. It currently shares the backend composition used by Add. |
| [engine::BlendMode::AddSrcDst](#api-engine-3a-3aBlendMode-3a-3aAddSrcDst) | <code>AddSrcDst { src: u8, dst: u8 }</code> | Additive composition with explicit byte-normalized source/destination weights. This draw-state choice may split otherwise adjacent batches. |
| [engine::BlendMode::AddSrcDst::field::dst](#api-engine-3a-3aBlendMode-3a-3aAddSrcDst-3a-3afield-3a-3adst) | <code>dst: u8</code> | Destination contribution weight from zero through 255, normalized by the backend. It controls how existing target color remains in the composition. |
| [engine::BlendMode::AddSrcDst::field::src](#api-engine-3a-3aBlendMode-3a-3aAddSrcDst-3a-3afield-3a-3asrc) | <code>src: u8</code> | Source contribution weight from zero through 255, normalized to zero through one by the backend. The selected blend family determines its combination with source alpha. |
| [engine::BlendMode::Alpha](#api-engine-3a-3aBlendMode-3a-3aAlpha) | <code>Alpha</code> | Uses conventional source-alpha composition over the destination. This is the default for retained items. |
| [engine::BlendMode::AlphaSrcDst](#api-engine-3a-3aBlendMode-3a-3aAlphaSrcDst) | <code>AlphaSrcDst { src: u8, dst: u8 }</code> | Alpha composition with explicit source/destination weights normalized from bytes. Use the named constructor to make weight intent clear. |
| [engine::BlendMode::AlphaSrcDst::field::dst](#api-engine-3a-3aBlendMode-3a-3aAlphaSrcDst-3a-3afield-3a-3adst) | <code>dst: u8</code> | Destination contribution weight from zero through 255, normalized by the backend. It controls how existing target color remains in the composition. |
| [engine::BlendMode::AlphaSrcDst::field::src](#api-engine-3a-3aBlendMode-3a-3aAlphaSrcDst-3a-3afield-3a-3asrc) | <code>src: u8</code> | Source contribution weight from zero through 255, normalized to zero through one by the backend. The selected blend family determines its combination with source alpha. |
| [engine::BlendMode::Multiply](#api-engine-3a-3aBlendMode-3a-3aMultiply) | <code>Multiply</code> | Uses destination color as the source RGB factor to darken or tint existing pixels. The backend defines separate alpha factors. |
| [engine::BlendMode::None](#api-engine-3a-3aBlendMode-3a-3aNone) | <code>None</code> | Disables blending so the drawn source replaces destination pixels. Transparent source texels are not an instruction to preserve the destination in this mode. |
| [engine::BlendMode::Subtract](#api-engine-3a-3aBlendMode-3a-3aSubtract) | <code>Subtract</code> | Subtracts alpha-weighted source color from the destination. Draw order still matters for overlapping items. |
| [engine::BlendMode::add_src_dst_u8](#api-engine-3a-3aBlendMode-3a-3aadd-5fsrc-5fdst-5fu8) | <code>const fn add_src_dst_u8(src: u8, dst: u8) -&gt; Self</code> | Builds weighted additive composition using byte source/destination weights. Item alpha and texture sampling remain separate from these explicit factors. |
| [engine::BlendMode::alpha_src_dst_u8](#api-engine-3a-3aBlendMode-3a-3aalpha-5fsrc-5fdst-5fu8) | <code>const fn alpha_src_dst_u8(src: u8, dst: u8) -&gt; Self</code> | Builds weighted alpha composition using source and destination weights expressed as bytes. Weights normalize by 255 in the backend. |

<a id="api-engine-3a-3aBlendMode-3a-3aAdd"></a>

#### `engine::BlendMode::Add`

```rust
Add
```

Adds the alpha-weighted source to the destination, useful for light-like effects. The current backend shares this behavior with AddAlpha.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L16)

<a id="api-engine-3a-3aBlendMode-3a-3aAdd1"></a>

#### `engine::BlendMode::Add1`

```rust
Add1
```

Adds the source directly with unit source and destination factors. Unlike Add, its RGB source factor is not source alpha.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L18)

<a id="api-engine-3a-3aBlendMode-3a-3aAddAlpha"></a>

#### `engine::BlendMode::AddAlpha`

```rust
AddAlpha
```

Adds alpha-weighted source to destination. It currently shares the backend composition used by Add.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L19)

<a id="api-engine-3a-3aBlendMode-3a-3aAddSrcDst"></a>

#### `engine::BlendMode::AddSrcDst`

```rust
AddSrcDst { src: u8, dst: u8 }
```

Additive composition with explicit byte-normalized source/destination weights. This draw-state choice may split otherwise adjacent batches.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L22)

<a id="api-engine-3a-3aBlendMode-3a-3aAddSrcDst-3a-3afield-3a-3adst"></a>

#### `engine::BlendMode::AddSrcDst::field::dst`

```rust
dst: u8
```

Destination contribution weight from zero through 255, normalized by the backend. It controls how existing target color remains in the composition.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L22)

<a id="api-engine-3a-3aBlendMode-3a-3aAddSrcDst-3a-3afield-3a-3asrc"></a>

#### `engine::BlendMode::AddSrcDst::field::src`

```rust
src: u8
```

Source contribution weight from zero through 255, normalized to zero through one by the backend. The selected blend family determines its combination with source alpha.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L22)

<a id="api-engine-3a-3aBlendMode-3a-3aAlpha"></a>

#### `engine::BlendMode::Alpha`

```rust
Alpha
```

Uses conventional source-alpha composition over the destination. This is the default for retained items.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L15)

<a id="api-engine-3a-3aBlendMode-3a-3aAlphaSrcDst"></a>

#### `engine::BlendMode::AlphaSrcDst`

```rust
AlphaSrcDst { src: u8, dst: u8 }
```

Alpha composition with explicit source/destination weights normalized from bytes. Use the named constructor to make weight intent clear.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L21)

<a id="api-engine-3a-3aBlendMode-3a-3aAlphaSrcDst-3a-3afield-3a-3adst"></a>

#### `engine::BlendMode::AlphaSrcDst::field::dst`

```rust
dst: u8
```

Destination contribution weight from zero through 255, normalized by the backend. It controls how existing target color remains in the composition.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L21)

<a id="api-engine-3a-3aBlendMode-3a-3aAlphaSrcDst-3a-3afield-3a-3asrc"></a>

#### `engine::BlendMode::AlphaSrcDst::field::src`

```rust
src: u8
```

Source contribution weight from zero through 255, normalized to zero through one by the backend. The selected blend family determines its combination with source alpha.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L21)

<a id="api-engine-3a-3aBlendMode-3a-3aMultiply"></a>

#### `engine::BlendMode::Multiply`

```rust
Multiply
```

Uses destination color as the source RGB factor to darken or tint existing pixels. The backend defines separate alpha factors.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L20)

<a id="api-engine-3a-3aBlendMode-3a-3aNone"></a>

#### `engine::BlendMode::None`

```rust
None
```

Disables blending so the drawn source replaces destination pixels. Transparent source texels are not an instruction to preserve the destination in this mode.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L14)

<a id="api-engine-3a-3aBlendMode-3a-3aSubtract"></a>

#### `engine::BlendMode::Subtract`

```rust
Subtract
```

Subtracts alpha-weighted source color from the destination. Draw order still matters for overlapping items.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L17)

<a id="api-engine-3a-3aBlendMode-3a-3aadd-5fsrc-5fdst-5fu8"></a>

#### `engine::BlendMode::add_src_dst_u8`

```rust
const fn add_src_dst_u8(src: u8, dst: u8) -> Self
```

Implementation bounds:

```rust
impl engine::BlendMode
```

Builds weighted additive composition using byte source/destination weights. Item alpha and texture sampling remain separate from these explicit factors.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L30)

<a id="api-engine-3a-3aBlendMode-3a-3aalpha-5fsrc-5fdst-5fu8"></a>

#### `engine::BlendMode::alpha_src_dst_u8`

```rust
const fn alpha_src_dst_u8(src: u8, dst: u8) -> Self
```

Implementation bounds:

```rust
impl engine::BlendMode
```

Builds weighted alpha composition using source and destination weights expressed as bytes. Weights normalize by 255 in the backend.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L26)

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L36)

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

```rust
impl<Q, K> equivalent::Equivalent<K> for engine::BlendMode where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::BlendMode where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::BlendMode where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::BlendMode where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::BlendMode where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::BlendMode where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::BlendMode where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::BlendMode where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::BlendMode
```

</details>



## Continue

Related types: [Color](/reference/color/), [ColorTransform](/reference/color-transform/), [ItemClip](/reference/item-clip/), [LayerClip](/reference/layer-clip/).

[Blend and clip](/concepts/blending-clipping/) explains composition and clip spaces. [Layers and transforms](/concepts/layers-transforms/) connects those settings to scene coordinates.
