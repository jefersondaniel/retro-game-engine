+++
title = "GrayscaleWeights"
[extra]
generated_by = "docs-generator"
+++

`GrayscaleWeights` decides how a `ColorTransform` desaturation weighs red, green and blue into gray. The default is Rec.601 luma; palette-style effects authored for other content often use their own weights.

Custom weights are finite, non-negative, and sum to one, so white stays white. Weights are per item and travel with the color transform, so changing them every frame costs no texture upload.

## Use it

The helper builds a palette-style flash, `(color + add) * mul`, as `color_mod = mul` with an add of `add * mul`, half-desaturated with custom gray weights, and draws a shadow sprite with a weighted blend that only darkens its visible pixels.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-palette-effect -->

```rust
/// A palette-style flash, `(color + add) * mul` over a half-gray sprite, and a
/// translucent shadow that darkens only the shadow's visible pixels.
pub fn hit_flash(ctx: &mut FrameContext<'_>, item: ItemId, shadow: ItemId) -> anyhow::Result<()> {
    let (add, mul) = (Color::rgb(0.25, 0.0, 0.0), 1.5);
    let gray = GrayscaleWeights::new(0.3125, 0.4375, 0.25)?;
    ctx.renderer.update_sprite(
        item,
        SpriteMutation::new()
            .color_mod(Color::rgb(mul, mul, mul))
            .color_transform(
                ColorTransform::identity()
                    .add(Color::rgb(add.r * mul, add.g * mul, add.b * mul))
                    .desaturate(0.5)
                    .with_grayscale_weights(gray),
            ),
    )?;
    ctx.renderer.update_sprite(
        shadow,
        SpriteMutation::new().blend(BlendMode::alpha_src_dst_u8(0, 160)),
    )
}
```
<!-- END COMPILED: reference-palette-effect -->

<a id="api-engine-3a-3aGrayscaleWeights"></a>

## API: `engine::GrayscaleWeights`

```rust
struct GrayscaleWeights
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L50)

Available in the checked configurations: libretro, native, wasm.

How desaturation weighs red, green, and blue into gray. The weights sum
to 1, so white stays white.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::GrayscaleWeights::REC_601](#api-engine-3a-3aGrayscaleWeights-3a-3aREC-5f601) | <code>const REC_601: Self</code> | ITU-R BT.601 luma: 0.299, 0.587, 0.114. The default. |
| [engine::GrayscaleWeights::blue](#api-engine-3a-3aGrayscaleWeights-3a-3ablue) | <code>fn blue(self) -&gt; f32</code> | Returns the blue weight, the remainder of the red and green weights. |
| [engine::GrayscaleWeights::green](#api-engine-3a-3aGrayscaleWeights-3a-3agreen) | <code>const fn green(self) -&gt; f32</code> | Returns the green weight. |
| [engine::GrayscaleWeights::new](#api-engine-3a-3aGrayscaleWeights-3a-3anew) | <code>fn new(red: f32, green: f32, blue: f32) -&gt; engine::Result&lt;Self&gt;</code> | Custom weights. Each must be finite and non-negative, and together they must sum to 1 (within 0.001). |
| [engine::GrayscaleWeights::red](#api-engine-3a-3aGrayscaleWeights-3a-3ared) | <code>const fn red(self) -&gt; f32</code> | Returns the red weight. |

<a id="api-engine-3a-3aGrayscaleWeights-3a-3aREC-5f601"></a>

#### `engine::GrayscaleWeights::REC_601`

```rust
const REC_601: Self
```

Implementation bounds:

```rust
impl engine::GrayscaleWeights
```

ITU-R BT.601 luma: 0.299, 0.587, 0.114. The default.

ITU-R BT.601 luma weights 0.299, 0.587, 0.114; the default for every ColorTransform.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L57)

<a id="api-engine-3a-3aGrayscaleWeights-3a-3ablue"></a>

#### `engine::GrayscaleWeights::blue`

```rust
fn blue(self) -> f32
```

Implementation bounds:

```rust
impl engine::GrayscaleWeights
```

Returns the blue weight, the remainder of the red and green weights.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L86)

<a id="api-engine-3a-3aGrayscaleWeights-3a-3agreen"></a>

#### `engine::GrayscaleWeights::green`

```rust
const fn green(self) -> f32
```

Implementation bounds:

```rust
impl engine::GrayscaleWeights
```

Returns the green weight.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L82)

<a id="api-engine-3a-3aGrayscaleWeights-3a-3anew"></a>

#### `engine::GrayscaleWeights::new`

```rust
fn new(red: f32, green: f32, blue: f32) -> engine::Result<Self>
```

Implementation bounds:

```rust
impl engine::GrayscaleWeights
```

Custom weights. Each must be finite and non-negative, and together
they must sum to 1 (within 0.001).

Validates custom weights: each finite and non-negative, together summing to 1 within 0.001, so white stays white.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L64)

<a id="api-engine-3a-3aGrayscaleWeights-3a-3ared"></a>

#### `engine::GrayscaleWeights::red`

```rust
const fn red(self) -> f32
```

Implementation bounds:

```rust
impl engine::GrayscaleWeights
```

Returns the red weight.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L78)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::GrayscaleWeights::impl::core::default::Default::default](#api-engine-3a-3aGrayscaleWeights-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault) | <code>fn default() -&gt; Self</code> | Returns Rec.601 luma weights. |

<a id="api-engine-3a-3aGrayscaleWeights-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault"></a>

#### `engine::GrayscaleWeights::impl::core::default::Default::default`

```rust
fn default() -> Self
```

Implementation bounds:

```rust
impl core::default::Default for engine::GrayscaleWeights
```

Returns Rec.601 luma weights.

[Trait documentation: `core::default::Default`](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L92)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::GrayscaleWeights
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::GrayscaleWeights
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::GrayscaleWeights
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::GrayscaleWeights
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::GrayscaleWeights
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::GrayscaleWeights
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::GrayscaleWeights
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::GrayscaleWeights
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::GrayscaleWeights
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::GrayscaleWeights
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

Related types: [ColorTransform](@/reference/color-transform.md), [Color](@/reference/color.md), [BlendMode](@/reference/blend-mode.md).

[Blend and clip](@/concepts/blending-clipping.md) explains the color transform order and composition.
