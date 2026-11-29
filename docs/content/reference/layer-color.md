+++
title = "LayerColor"
[extra]
generated_by = "docs-generator"
+++

`LayerColor` is a color effect on everything a layer draws, set with `Renderer::set_layer_color`. It multiplies each item's finished color and then adds to it, before the result clamps and blends. Changing it never rebuilds the layer, so it suits fades that run every frame.

Identity multiplies by white and adds nothing, and every layer starts there. Multiply and add values are signed and unclamped, and the add's alpha is not used. A layer color can also grey and invert what the layer draws: the sampled color is greyed on top of the item's own [ColorTransform](@/reference/color-transform.md) and inverted when either the item or the layer inverts, before the multiply and add. Greying, inverting or adding draws the layer with the color effects shader; a multiply alone keeps the plain one.

## Use it

Each constructor names an effect, and the builder methods set the two parts directly. Set a color on every layer to fade a whole screen; the clear color is separate.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-layer-color -->

```rust
/// A screen fade: every layer moves toward one color with one small update per
/// layer. `amount` runs from zero, unchanged, to one, solid `color`.
pub fn fade_screen(
    ctx: &mut FrameContext<'_>,
    layers: &[LayerId],
    color: Color,
    amount: f32,
) -> anyhow::Result<()> {
    for layer in layers {
        ctx.renderer
            .set_layer_color(*layer, LayerColor::fade_to(color, amount))?;
    }
    Ok(())
}

/// Dim the world behind a menu, a blue tint brightened by a little red.
pub fn dim_world(ctx: &mut FrameContext<'_>, world: LayerId) -> anyhow::Result<()> {
    let dim = LayerColor::tint(Color::rgb(0.4, 0.4, 0.6)).add(Color::rgb(0.05, 0.0, 0.0));
    ctx.renderer.set_layer_color(world, dim)
}
```
<!-- END COMPILED: reference-layer-color -->

<a id="api-engine-3a-3aLayerColor"></a>

## API: `engine::LayerColor`

```rust
struct LayerColor
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L210)

Available in the checked configurations: libretro, native, wasm.

A color effect on everything a layer draws, set with
`Renderer::set_layer_color` (ADR 0051, ADR 0056).

Every item's color is computed as usual, then multiplied by `multiply` and
given `add`, and only then clamped and blended. A layer can also grey and
invert what it draws: the sample is greyed by the layer's amount on top of
the item's own and inverted when either inverts, before the item's color
and the layer's multiply and add. An inversion of the layer's and one of the
item's don't cancel. So it acts on each item as
it is drawn, exactly as if each item's `color_mod` and `ColorTransform` add
had been changed, and an additive glow on a fading layer fades with it. It
is not a picture composited over the layer: items fade one by one, so
overlapping items show through each other as their alpha drops.

Changing it never rebuilds the layer.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::LayerColor::add](#api-engine-3a-3aLayerColor-3a-3aadd) | <code>const fn add(self, color: engine::Color) -&gt; Self</code> | Replace the RGB added after the multiply. Signed and unclamped: negative values darken. Alpha is ignored. |
| [engine::LayerColor::add_color](#api-engine-3a-3aLayerColor-3a-3aadd-5fcolor) | <code>const fn add_color(self) -&gt; engine::Color</code> | The RGB added after the multiply. Its alpha is not used. |
| [engine::LayerColor::adds_color](#api-engine-3a-3aLayerColor-3a-3aadds-5fcolor) | <code>fn adds_color(self) -&gt; bool</code> | Whether this adds any color. Adding needs the shader program with the color effects math; a plain multiply costs nothing per pixel. |
| [engine::LayerColor::desaturate](#api-engine-3a-3aLayerColor-3a-3adesaturate) | <code>fn desaturate(self, amount: f32) -&gt; Self</code> | Move every item's sampled color toward its grey by `amount`, clamped to zero through one, on top of the item's own greying. |
| [engine::LayerColor::desaturate_amount](#api-engine-3a-3aLayerColor-3a-3adesaturate-5famount) | <code>const fn desaturate_amount(self) -&gt; f32</code> | How far every item's sampled color moves toward its grey, zero through one. |
| [engine::LayerColor::fade_to](#api-engine-3a-3aLayerColor-3a-3afade-5fto) | <code>fn fade_to(color: engine::Color, amount: f32) -&gt; Self</code> | Move every item's color toward `color`: zero leaves items unchanged, one paints their visible pixels solid `color`. `amount` is clamped to zero through one, and alpha is unchanged, so transparent pixels stay transparent. |
| [engine::LayerColor::grayscale_weights](#api-engine-3a-3aLayerColor-3a-3agrayscale-5fweights) | <code>const fn grayscale_weights(self) -&gt; engine::GrayscaleWeights</code> | The weights of the layer's grey, Rec. 601 unless set. |
| [engine::LayerColor::identity](#api-engine-3a-3aLayerColor-3a-3aidentity) | <code>const fn identity() -&gt; Self</code> | Leaves colors unchanged. The default. |
| [engine::LayerColor::is_inverted](#api-engine-3a-3aLayerColor-3a-3ais-5finverted) | <code>const fn is_inverted(self) -&gt; bool</code> | Whether every item's sampled color is inverted. |
| [engine::LayerColor::multiply](#api-engine-3a-3aLayerColor-3a-3amultiply) | <code>const fn multiply(self, color: engine::Color) -&gt; Self</code> | Replace the multiply. Signed and unclamped, like `color_mod`. |
| [engine::LayerColor::multiply_color](#api-engine-3a-3aLayerColor-3a-3amultiply-5fcolor) | <code>const fn multiply_color(self) -&gt; engine::Color</code> | The color each item's color is multiplied by. |
| [engine::LayerColor::needs_color_effects](#api-engine-3a-3aLayerColor-3a-3aneeds-5fcolor-5feffects) | <code>fn needs_color_effects(self) -&gt; bool</code> | Whether this needs the shader program with the color effects math: it adds, greys or inverts. A plain multiply doesn't. |
| [engine::LayerColor::opacity](#api-engine-3a-3aLayerColor-3a-3aopacity) | <code>fn opacity(alpha: f32) -&gt; Self</code> | Multiply every item's alpha by `alpha`, clamped to zero through one. |
| [engine::LayerColor::tint](#api-engine-3a-3aLayerColor-3a-3atint) | <code>const fn tint(color: engine::Color) -&gt; Self</code> | Multiply every item's color, alpha included. |
| [engine::LayerColor::with_grayscale_weights](#api-engine-3a-3aLayerColor-3a-3awith-5fgrayscale-5fweights) | <code>const fn with_grayscale_weights(self, weights: engine::GrayscaleWeights) -&gt; Self</code> | The weights of the layer's grey. An item greyed by both its own transform and the layer uses these. |
| [engine::LayerColor::with_invert](#api-engine-3a-3aLayerColor-3a-3awith-5finvert) | <code>const fn with_invert(self) -&gt; Self</code> | Invert every item's sampled color, before its own color and the layer's multiply and add. |

<a id="api-engine-3a-3aLayerColor-3a-3aadd"></a>

#### `engine::LayerColor::add`

```rust
const fn add(self, color: engine::Color) -> Self
```

Implementation bounds:

```rust
impl engine::LayerColor
```

Replace the RGB added after the multiply. Signed and unclamped:
negative values darken. Alpha is ignored.

Replaces the RGB added after the multiply while keeping the multiply. Values are signed and unclamped, so negative values darken. Alpha is ignored.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L336)

<a id="api-engine-3a-3aLayerColor-3a-3aadd-5fcolor"></a>

#### `engine::LayerColor::add_color`

```rust
const fn add_color(self) -> engine::Color
```

Implementation bounds:

```rust
impl engine::LayerColor
```

The RGB added after the multiply. Its alpha is not used.

Returns the RGB added after the multiply. Its alpha is not used.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L261)

<a id="api-engine-3a-3aLayerColor-3a-3aadds-5fcolor"></a>

#### `engine::LayerColor::adds_color`

```rust
fn adds_color(self) -> bool
```

Implementation bounds:

```rust
impl engine::LayerColor
```

Whether this adds any color. Adding needs the shader program with the
color effects math; a plain multiply costs nothing per pixel.

Reports whether any RGB is added. A layer that adds draws with the slower color effects shader; a plain multiply has no per-pixel cost.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L267)

<a id="api-engine-3a-3aLayerColor-3a-3adesaturate"></a>

#### `engine::LayerColor::desaturate`

```rust
fn desaturate(self, amount: f32) -> Self
```

Implementation bounds:

```rust
impl engine::LayerColor
```

Move every item's sampled color toward its grey by `amount`, clamped to
zero through one, on top of the item's own greying.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L302)

<a id="api-engine-3a-3aLayerColor-3a-3adesaturate-5famount"></a>

#### `engine::LayerColor::desaturate_amount`

```rust
const fn desaturate_amount(self) -> f32
```

Implementation bounds:

```rust
impl engine::LayerColor
```

How far every item's sampled color moves toward its grey, zero
through one.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L284)

<a id="api-engine-3a-3aLayerColor-3a-3afade-5fto"></a>

#### `engine::LayerColor::fade_to`

```rust
fn fade_to(color: engine::Color, amount: f32) -> Self
```

Implementation bounds:

```rust
impl engine::LayerColor
```

Move every item's color toward `color`: zero leaves items unchanged,
one paints their visible pixels solid `color`. `amount` is clamped to
zero through one, and alpha is unchanged, so transparent pixels stay
transparent.

Moves every item's RGB toward a color, from unchanged at zero to solid at one, with the amount clamped. Alpha is kept, so transparent pixels stay transparent. The color's alpha is not used.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L245)

<a id="api-engine-3a-3aLayerColor-3a-3agrayscale-5fweights"></a>

#### `engine::LayerColor::grayscale_weights`

```rust
const fn grayscale_weights(self) -> engine::GrayscaleWeights
```

Implementation bounds:

```rust
impl engine::LayerColor
```

The weights of the layer's grey, Rec. 601 unless set.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L289)

<a id="api-engine-3a-3aLayerColor-3a-3aidentity"></a>

#### `engine::LayerColor::identity`

```rust
const fn identity() -> Self
```

Implementation bounds:

```rust
impl engine::LayerColor
```

Leaves colors unchanged. The default.

Creates the default that multiplies by white and adds nothing, leaving colors unchanged.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L221)

<a id="api-engine-3a-3aLayerColor-3a-3ais-5finverted"></a>

#### `engine::LayerColor::is_inverted`

```rust
const fn is_inverted(self) -> bool
```

Implementation bounds:

```rust
impl engine::LayerColor
```

Whether every item's sampled color is inverted.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L278)

<a id="api-engine-3a-3aLayerColor-3a-3amultiply"></a>

#### `engine::LayerColor::multiply`

```rust
const fn multiply(self, color: engine::Color) -> Self
```

Implementation bounds:

```rust
impl engine::LayerColor
```

Replace the multiply. Signed and unclamped, like `color_mod`.

Replaces the multiply while keeping the add. Values are signed and unclamped, like color_mod.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L329)

<a id="api-engine-3a-3aLayerColor-3a-3amultiply-5fcolor"></a>

#### `engine::LayerColor::multiply_color`

```rust
const fn multiply_color(self) -> engine::Color
```

Implementation bounds:

```rust
impl engine::LayerColor
```

The color each item's color is multiplied by.

Returns the color each item's color is multiplied by.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L256)

<a id="api-engine-3a-3aLayerColor-3a-3aneeds-5fcolor-5feffects"></a>

#### `engine::LayerColor::needs_color_effects`

```rust
fn needs_color_effects(self) -> bool
```

Implementation bounds:

```rust
impl engine::LayerColor
```

Whether this needs the shader program with the color effects math:
it adds, greys or inverts. A plain multiply doesn't.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L273)

<a id="api-engine-3a-3aLayerColor-3a-3aopacity"></a>

#### `engine::LayerColor::opacity`

```rust
fn opacity(alpha: f32) -> Self
```

Implementation bounds:

```rust
impl engine::LayerColor
```

Multiply every item's alpha by `alpha`, clamped to zero through one.

Creates a multiply of every item's alpha, clamped to zero through one, leaving RGB unchanged. Items fade one by one, so overlaps show through each other.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L237)

<a id="api-engine-3a-3aLayerColor-3a-3atint"></a>

#### `engine::LayerColor::tint`

```rust
const fn tint(color: engine::Color) -> Self
```

Implementation bounds:

```rust
impl engine::LayerColor
```

Multiply every item's color, alpha included.

Creates a multiply of every item's color, alpha included, with nothing added.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L232)

<a id="api-engine-3a-3aLayerColor-3a-3awith-5fgrayscale-5fweights"></a>

#### `engine::LayerColor::with_grayscale_weights`

```rust
const fn with_grayscale_weights(self, weights: engine::GrayscaleWeights) -> Self
```

Implementation bounds:

```rust
impl engine::LayerColor
```

The weights of the layer's grey. An item greyed by both its own
transform and the layer uses these.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L309)

<a id="api-engine-3a-3aLayerColor-3a-3awith-5finvert"></a>

#### `engine::LayerColor::with_invert`

```rust
const fn with_invert(self) -> Self
```

Implementation bounds:

```rust
impl engine::LayerColor
```

Invert every item's sampled color, before its own color and the
layer's multiply and add.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L295)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::LayerColor::impl::core::default::Default::default](#api-engine-3a-3aLayerColor-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault) | <code>fn default() -&gt; Self</code> | Produces identity, which leaves colors unchanged. |

<a id="api-engine-3a-3aLayerColor-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault"></a>

#### `engine::LayerColor::impl::core::default::Default::default`

```rust
fn default() -> Self
```

Implementation bounds:

```rust
impl core::default::Default for engine::LayerColor
```

Produces identity, which leaves colors unchanged.

[Trait documentation: `core::default::Default`](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/color.rs#L363)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::LayerColor
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::LayerColor
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::LayerColor
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::LayerColor
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::LayerColor
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::LayerColor
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::LayerColor
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::LayerColor
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::LayerColor
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::LayerColor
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

Related types: [Color](@/reference/color.md), [ColorTransform](@/reference/color-transform.md), [LayerId](@/reference/layer-id.md), [BlendMode](@/reference/blend-mode.md).

[Layers and transforms](@/concepts/layers-transforms.md#fading-a-layer) explains how a layer color works and when to choose it over drawing on top of the frame.
