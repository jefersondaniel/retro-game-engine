+++
title = "ColorTransform"
[extra]
generated_by = "docs-generator"
+++

`ColorTransform` expresses per-item desaturation, additive RGB and inversion effects without a custom shader. The renderer applies these operations in a defined order around color modulation, preserving sampled alpha separately.

Identity adds no RGB, performs no inversion and desaturates by zero. Additive color ignores its alpha component; desaturation is clamped to zero through one. Fluent operations change one component without erasing the others.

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

<a id="api-engine-3a-3aColorTransform"></a>

## API: `engine::ColorTransform`

```rust
struct ColorTransform
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L40)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::ColorTransform::add](#api-engine-3a-3aColorTransform-3a-3aadd) | <code>const fn add(self, add: engine::Color) -&gt; Self</code> | Replaces additive RGB while preserving inversion/desaturation. Input alpha is ignored for the additive operation. |
| [engine::ColorTransform::add_color](#api-engine-3a-3aColorTransform-3a-3aadd-5fcolor) | <code>const fn add_color(self) -&gt; engine::Color</code> | Returns the additive RGB component. Its alpha is not used to modify opacity. |
| [engine::ColorTransform::desaturate](#api-engine-3a-3aColorTransform-3a-3adesaturate) | <code>fn desaturate(self, amount: f32) -&gt; Self</code> | Replaces desaturation with a value clamped to zero through one, preserving the other effect components. |
| [engine::ColorTransform::desaturate_amount](#api-engine-3a-3aColorTransform-3a-3adesaturate-5famount) | <code>const fn desaturate_amount(self) -&gt; f32</code> | Returns the clamped desaturation fraction, where zero preserves sampled color and one uses grayscale luminance. |
| [engine::ColorTransform::flash](#api-engine-3a-3aColorTransform-3a-3aflash) | <code>const fn flash(add: engine::Color) -&gt; Self</code> | Creates an additive RGB flash while preserving sampled alpha. The supplied color's alpha does not become an opacity adjustment. |
| [engine::ColorTransform::grayscale](#api-engine-3a-3aColorTransform-3a-3agrayscale) | <code>fn grayscale(amount: f32) -&gt; Self</code> | Creates a desaturation effect with amount clamped to zero through one. Other components start at identity. |
| [engine::ColorTransform::identity](#api-engine-3a-3aColorTransform-3a-3aidentity) | <code>const fn identity() -&gt; Self</code> | Creates zero additive RGB, no inversion and zero desaturation. Ordinary item modulation still applies separately. |
| [engine::ColorTransform::inverted](#api-engine-3a-3aColorTransform-3a-3ainverted) | <code>const fn inverted() -&gt; Self</code> | Creates inversion with no additive RGB or desaturation. Inversion affects RGB, not sampled alpha. |
| [engine::ColorTransform::is_identity](#api-engine-3a-3aColorTransform-3a-3ais-5fidentity) | <code>fn is_identity(self) -&gt; bool</code> | Whether the transform leaves colors unchanged. Renderers draw these with a cheaper shader that skips the add, invert, and desaturate math. |
| [engine::ColorTransform::is_inverted](#api-engine-3a-3aColorTransform-3a-3ais-5finverted) | <code>const fn is_inverted(self) -&gt; bool</code> | Reports whether the inversion component is active, without evaluating a sampled pixel. |
| [engine::ColorTransform::with_invert](#api-engine-3a-3aColorTransform-3a-3awith-5finvert) | <code>const fn with_invert(self) -&gt; Self</code> | Enables RGB inversion without discarding additive color or desaturation settings. |
| [engine::ColorTransform::without_invert](#api-engine-3a-3aColorTransform-3a-3awithout-5finvert) | <code>const fn without_invert(self) -&gt; Self</code> | Disables inversion while preserving additive color and desaturation. |

<a id="api-engine-3a-3aColorTransform-3a-3aadd"></a>

#### `engine::ColorTransform::add`

```rust
const fn add(self, add: engine::Color) -> Self
```

Implementation bounds:

```rust
impl engine::ColorTransform
```

Replaces additive RGB while preserving inversion/desaturation. Input alpha is ignored for the additive operation.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L97)

<a id="api-engine-3a-3aColorTransform-3a-3aadd-5fcolor"></a>

#### `engine::ColorTransform::add_color`

```rust
const fn add_color(self) -> engine::Color
```

Implementation bounds:

```rust
impl engine::ColorTransform
```

Returns the additive RGB component. Its alpha is not used to modify opacity.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L75)

<a id="api-engine-3a-3aColorTransform-3a-3adesaturate"></a>

#### `engine::ColorTransform::desaturate`

```rust
fn desaturate(self, amount: f32) -> Self
```

Implementation bounds:

```rust
impl engine::ColorTransform
```

Replaces desaturation with a value clamped to zero through one, preserving the other effect components.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L102)

<a id="api-engine-3a-3aColorTransform-3a-3adesaturate-5famount"></a>

#### `engine::ColorTransform::desaturate_amount`

```rust
const fn desaturate_amount(self) -> f32
```

Implementation bounds:

```rust
impl engine::ColorTransform
```

Returns the clamped desaturation fraction, where zero preserves sampled color and one uses grayscale luminance.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L93)

<a id="api-engine-3a-3aColorTransform-3a-3aflash"></a>

#### `engine::ColorTransform::flash`

```rust
const fn flash(add: engine::Color) -> Self
```

Implementation bounds:

```rust
impl engine::ColorTransform
```

Creates an additive RGB flash while preserving sampled alpha. The supplied color's alpha does not become an opacity adjustment.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L55)

<a id="api-engine-3a-3aColorTransform-3a-3agrayscale"></a>

#### `engine::ColorTransform::grayscale`

```rust
fn grayscale(amount: f32) -> Self
```

Implementation bounds:

```rust
impl engine::ColorTransform
```

Creates a desaturation effect with amount clamped to zero through one. Other components start at identity.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L63)

<a id="api-engine-3a-3aColorTransform-3a-3aidentity"></a>

#### `engine::ColorTransform::identity`

```rust
const fn identity() -> Self
```

Implementation bounds:

```rust
impl engine::ColorTransform
```

Creates zero additive RGB, no inversion and zero desaturation. Ordinary item modulation still applies separately.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L47)

<a id="api-engine-3a-3aColorTransform-3a-3ainverted"></a>

#### `engine::ColorTransform::inverted`

```rust
const fn inverted() -> Self
```

Implementation bounds:

```rust
impl engine::ColorTransform
```

Creates inversion with no additive RGB or desaturation. Inversion affects RGB, not sampled alpha.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L67)

<a id="api-engine-3a-3aColorTransform-3a-3ais-5fidentity"></a>

#### `engine::ColorTransform::is_identity`

```rust
fn is_identity(self) -> bool
```

Implementation bounds:

```rust
impl engine::ColorTransform
```

Whether the transform leaves colors unchanged. Renderers draw these
with a cheaper shader that skips the add, invert, and desaturate math.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L81)

<a id="api-engine-3a-3aColorTransform-3a-3ais-5finverted"></a>

#### `engine::ColorTransform::is_inverted`

```rust
const fn is_inverted(self) -> bool
```

Implementation bounds:

```rust
impl engine::ColorTransform
```

Reports whether the inversion component is active, without evaluating a sampled pixel.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L89)

<a id="api-engine-3a-3aColorTransform-3a-3awith-5finvert"></a>

#### `engine::ColorTransform::with_invert`

```rust
const fn with_invert(self) -> Self
```

Implementation bounds:

```rust
impl engine::ColorTransform
```

Enables RGB inversion without discarding additive color or desaturation settings.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L107)

<a id="api-engine-3a-3aColorTransform-3a-3awithout-5finvert"></a>

#### `engine::ColorTransform::without_invert`

```rust
const fn without_invert(self) -> Self
```

Implementation bounds:

```rust
impl engine::ColorTransform
```

Disables inversion while preserving additive color and desaturation.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L112)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::ColorTransform::impl::core::default::Default::default](#api-engine-3a-3aColorTransform-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault) | <code>fn default() -&gt; Self</code> | Produces identity color effects with zero desaturation/additive RGB and no inversion. |

<a id="api-engine-3a-3aColorTransform-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault"></a>

#### `engine::ColorTransform::impl::core::default::Default::default`

```rust
fn default() -> Self
```

Implementation bounds:

```rust
impl core::default::Default for engine::ColorTransform
```

Produces identity color effects with zero desaturation/additive RGB and no inversion.

[Trait documentation: `core::default::Default`](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L119)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::ColorTransform
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::ColorTransform
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::ColorTransform
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::ColorTransform
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::ColorTransform
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::ColorTransform
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::ColorTransform
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::ColorTransform
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::ColorTransform
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::ColorTransform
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

Related types: [Color](/reference/color/), [BlendMode](/reference/blend-mode/), [ItemClip](/reference/item-clip/), [LayerClip](/reference/layer-clip/).

[Blend and clip](/concepts/blending-clipping/) explains composition and clip spaces. [Layers and transforms](/concepts/layers-transforms/) connects those settings to scene coordinates.
