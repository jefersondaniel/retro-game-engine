+++
title = "BlendWeight"
[extra]
generated_by = "docs-generator"
+++

`BlendWeight` is one weight of a [`BlendMode::AlphaSrcDst`](/reference/blend-mode/) blend: how much of the sprite, or of the screen behind it, survives, from `0.0` to `1.0`. The weight is kept at full float precision, so content that counts weights in other units than 255ths, such as out of 256, keeps its exact values: the source is scaled in the shader, not rounded to a byte first.

Weights compare and hash by their value, so blend modes stay usable as batching keys: two items with the same weights can share a draw. A weight outside `0.0..=1.0`, or not finite, is refused when it is made.

## Use it

The helper draws a sprite with weights written out of 256, as a content format might store them.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-blend-weight -->

```rust
/// A translucent draw whose weights count out of 256, as some content formats
/// write them: `208` and `48` stay exactly 0.8125 and 0.1875.
pub fn weighted_out_of_256(
    ctx: &mut FrameContext<'_>,
    item: ItemId,
    src: u16,
    dst: u16,
) -> anyhow::Result<()> {
    let weight = |value: u16| (f32::from(value) / 256.0).min(1.0);
    let blend = BlendMode::alpha_src_dst(weight(src), weight(dst))?;
    ctx.renderer
        .update_sprite(item, SpriteMutation::new().blend(blend))
}
```
<!-- END COMPILED: reference-blend-weight -->

<a id="api-engine-3a-3aBlendWeight"></a>

## API: `engine::BlendWeight`

```rust
struct BlendWeight
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L65)

Available in the checked configurations: libretro, native, wasm.

A weight of [`BlendMode::AlphaSrcDst`], from `0.0` to `1.0` (ADR 0059).

Weights are kept as given, so a format whose weights count in units
other than 255ths (for example 256ths) keeps its exact values: the
source is scaled in the shader at full float precision. Two weights are
equal, and hash alike, when they are the same number, so a blend mode
stays usable as a batching key.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::BlendWeight::ONE](#api-engine-3a-3aBlendWeight-3a-3aONE) | <code>const ONE: Self</code> | Full weight. |
| [engine::BlendWeight::ZERO](#api-engine-3a-3aBlendWeight-3a-3aZERO) | <code>const ZERO: Self</code> | No weight: the term drops out. |
| [engine::BlendWeight::from_u8](#api-engine-3a-3aBlendWeight-3a-3afrom-5fu8) | <code>const fn from_u8(weight: u8) -&gt; Self</code> | A weight in `0..=255` units, 255 being `1.0`. |
| [engine::BlendWeight::get](#api-engine-3a-3aBlendWeight-3a-3aget) | <code>const fn get(self) -&gt; f32</code> | The weight, from `0.0` to `1.0`. |
| [engine::BlendWeight::new](#api-engine-3a-3aBlendWeight-3a-3anew) | <code>fn new(weight: f32) -&gt; engine::Result&lt;Self&gt;</code> | A weight from `0.0` to `1.0`. Fails on one outside that range or not finite. |

<a id="api-engine-3a-3aBlendWeight-3a-3aONE"></a>

#### `engine::BlendWeight::ONE`

```rust
const ONE: Self
```

Implementation bounds:

```rust
impl engine::BlendWeight
```

Full weight.

Full weight: the term counts in full.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L71)

<a id="api-engine-3a-3aBlendWeight-3a-3aZERO"></a>

#### `engine::BlendWeight::ZERO`

```rust
const ZERO: Self
```

Implementation bounds:

```rust
impl engine::BlendWeight
```

No weight: the term drops out.

No weight: the term drops out of the blend.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L69)

<a id="api-engine-3a-3aBlendWeight-3a-3afrom-5fu8"></a>

#### `engine::BlendWeight::from_u8`

```rust
const fn from_u8(weight: u8) -> Self
```

Implementation bounds:

```rust
impl engine::BlendWeight
```

A weight in `0..=255` units, 255 being `1.0`.

Converts a weight in 0..=255 units, where 255 is 1.0.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L85)

<a id="api-engine-3a-3aBlendWeight-3a-3aget"></a>

#### `engine::BlendWeight::get`

```rust
const fn get(self) -> f32
```

Implementation bounds:

```rust
impl engine::BlendWeight
```

The weight, from `0.0` to `1.0`.

Returns the weight, from 0.0 to 1.0.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L90)

<a id="api-engine-3a-3aBlendWeight-3a-3anew"></a>

#### `engine::BlendWeight::new`

```rust
fn new(weight: f32) -> engine::Result<Self>
```

Implementation bounds:

```rust
impl engine::BlendWeight
```

A weight from `0.0` to `1.0`. Fails on one outside that range or not
finite.

Validates a weight: finite, from 0.0 to 1.0. A negative zero becomes zero, so equal weights hash alike.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L75)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::BlendWeight::impl::core::cmp::PartialEq::eq](#api-engine-3a-3aBlendWeight-3a-3aimpl-3a-3acore-3a-3acmp-3a-3aPartialEq-3a-3aeq) | <code>fn eq(&amp;self, other: &amp;Self) -&gt; bool</code> | Implementation of [core::cmp::PartialEq](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html). |
| [engine::BlendWeight::impl::core::hash::Hash::hash](#api-engine-3a-3aBlendWeight-3a-3aimpl-3a-3acore-3a-3ahash-3a-3aHash-3a-3ahash) | <code>fn hash&lt;H: core::hash::Hasher&gt;(&amp;self, state: &amp;mut H)</code> | Implementation of [core::hash::Hash](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html). |

<a id="api-engine-3a-3aBlendWeight-3a-3aimpl-3a-3acore-3a-3acmp-3a-3aPartialEq-3a-3aeq"></a>

#### `engine::BlendWeight::impl::core::cmp::PartialEq::eq`

```rust
fn eq(&self, other: &Self) -> bool
```

Implementation bounds:

```rust
impl core::cmp::PartialEq for engine::BlendWeight
```



[Trait documentation: `core::cmp::PartialEq`](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L96)

<a id="api-engine-3a-3aBlendWeight-3a-3aimpl-3a-3acore-3a-3ahash-3a-3aHash-3a-3ahash"></a>

#### `engine::BlendWeight::impl::core::hash::Hash::hash`

```rust
fn hash<H: core::hash::Hasher>(&self, state: &mut H)
```

Implementation bounds:

```rust
impl core::hash::Hash for engine::BlendWeight
```



[Trait documentation: `core::hash::Hash`](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/draw_state.rs#L104)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::BlendWeight
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::BlendWeight
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::BlendWeight
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::BlendWeight
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::BlendWeight
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::BlendWeight
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::BlendWeight
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::BlendWeight
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::BlendWeight
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::BlendWeight
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::BlendWeight
```

```rust
impl<Q, K> equivalent::Equivalent<K> for Q where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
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

Related types: [BlendMode](/reference/blend-mode/), [Color](/reference/color/).

[Blend and clip](/concepts/blending-clipping/) explains the weighted blend's equation.
