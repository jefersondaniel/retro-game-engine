+++
title = "Transform2D"
[extra]
generated_by = "docs-generator"
+++

`Transform2D` represents a portable affine transform for logical 2D coordinates. Layers use it to move a camera or a group of retained items without individually rewriting every item's position. Sprites and meshes also take one as `local_transform`, applied before their own scale, flips, and rotation, for shapes those cannot make: `Transform2D::skew` slants an image, for example into a shadow leaning away from a light ([Extra shapes](@/concepts/atlases-sprites.md#extra-shapes-local-transform)).

The engine uses y-down coordinates and radians for rotation. Translation, scale, rotation and skew constructors describe mathematical transforms; they are not animation controllers. Keep the camera position in game state and derive the layer transform from it.

## Use it

The camera helper translates a layer left by 32 logical units. Its items retain their own local positions.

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

<a id="api-engine-3a-3aTransform2D"></a>

## API: `engine::Transform2D`

```rust
struct Transform2D
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/transform.rs#L14)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::Transform2D::field::m11](#api-engine-3a-3aTransform2D-3a-3afield-3a-3am11) | <code>m11: f32</code> | First diagonal coefficient of the linear transform; identity uses one. Prefer named constructors when editing matrix coefficients is not the task. |
| [engine::Transform2D::field::m12](#api-engine-3a-3aTransform2D-3a-3afield-3a-3am12) | <code>m12: f32</code> | Cross-axis coefficient contributing input x to transformed y. It participates in rotation, skew or composed scaling. |
| [engine::Transform2D::field::m21](#api-engine-3a-3aTransform2D-3a-3afield-3a-3am21) | <code>m21: f32</code> | Cross-axis coefficient contributing input y to transformed x. It participates in rotation, skew or composed scaling. |
| [engine::Transform2D::field::m22](#api-engine-3a-3aTransform2D-3a-3afield-3a-3am22) | <code>m22: f32</code> | Second diagonal coefficient of the linear transform; identity uses one. Translation is stored separately. |
| [engine::Transform2D::field::tx](#api-engine-3a-3aTransform2D-3a-3afield-3a-3atx) | <code>tx: f32</code> | Translation added to the transformed x coordinate, in the coordinate space where this transform is applied. |
| [engine::Transform2D::field::ty](#api-engine-3a-3aTransform2D-3a-3afield-3a-3aty) | <code>ty: f32</code> | Translation added to the transformed y coordinate, in the coordinate space where this transform is applied. |
| [engine::Transform2D::identity](#api-engine-3a-3aTransform2D-3a-3aidentity) | <code>const fn identity() -&gt; Self</code> | Creates a transform that preserves every point. Use it to remove a camera/group transform explicitly. |
| [engine::Transform2D::rotation](#api-engine-3a-3aTransform2D-3a-3arotation) | <code>fn rotation(radians: f32) -&gt; Self</code> | Creates a rotation in radians under the engine's y-down coordinate convention. This is an affine transform, not an animation clock. |
| [engine::Transform2D::scale](#api-engine-3a-3aTransform2D-3a-3ascale) | <code>const fn scale(scale: engine::Vec2) -&gt; Self</code> | Creates independent x/y scaling about the coordinate origin. Compose or position your geometry deliberately when a different pivot is required. |
| [engine::Transform2D::scale_uniform](#api-engine-3a-3aTransform2D-3a-3ascale-5funiform) | <code>const fn scale_uniform(scale: f32) -&gt; Self</code> | Creates equal x/y scaling about the coordinate origin, preserving aspect ratio. |
| [engine::Transform2D::skew](#api-engine-3a-3aTransform2D-3a-3askew) | <code>const fn skew(skew: engine::Vec2) -&gt; Self</code> | Skew: `x += y * skew.x` and `y += x * skew.y`. A shadow leaning with the light uses `skew(vec2(k, 0.0))`. |
| [engine::Transform2D::transform_point](#api-engine-3a-3aTransform2D-3a-3atransform-5fpoint) | <code>fn transform_point(self, point: engine::Vec2) -&gt; engine::Vec2</code> | Applies the affine matrix and translation to a point. It produces logical transformed coordinates without performing viewport projection. |
| [engine::Transform2D::translation](#api-engine-3a-3aTransform2D-3a-3atranslation) | <code>const fn translation(offset: engine::Vec2) -&gt; Self</code> | Creates a transform that adds the given logical offset. Moving a world layer by the negative camera position implements a simple camera. |

<a id="api-engine-3a-3aTransform2D-3a-3afield-3a-3am11"></a>

#### `engine::Transform2D::field::m11`

```rust
m11: f32
```

First diagonal coefficient of the linear transform; identity uses one. Prefer named constructors when editing matrix coefficients is not the task.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/transform.rs#L15)

<a id="api-engine-3a-3aTransform2D-3a-3afield-3a-3am12"></a>

#### `engine::Transform2D::field::m12`

```rust
m12: f32
```

Cross-axis coefficient contributing input x to transformed y. It participates in rotation, skew or composed scaling.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/transform.rs#L16)

<a id="api-engine-3a-3aTransform2D-3a-3afield-3a-3am21"></a>

#### `engine::Transform2D::field::m21`

```rust
m21: f32
```

Cross-axis coefficient contributing input y to transformed x. It participates in rotation, skew or composed scaling.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/transform.rs#L17)

<a id="api-engine-3a-3aTransform2D-3a-3afield-3a-3am22"></a>

#### `engine::Transform2D::field::m22`

```rust
m22: f32
```

Second diagonal coefficient of the linear transform; identity uses one. Translation is stored separately.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/transform.rs#L18)

<a id="api-engine-3a-3aTransform2D-3a-3afield-3a-3atx"></a>

#### `engine::Transform2D::field::tx`

```rust
tx: f32
```

Translation added to the transformed x coordinate, in the coordinate space where this transform is applied.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/transform.rs#L19)

<a id="api-engine-3a-3aTransform2D-3a-3afield-3a-3aty"></a>

#### `engine::Transform2D::field::ty`

```rust
ty: f32
```

Translation added to the transformed y coordinate, in the coordinate space where this transform is applied.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/transform.rs#L20)

<a id="api-engine-3a-3aTransform2D-3a-3aidentity"></a>

#### `engine::Transform2D::identity`

```rust
const fn identity() -> Self
```

Implementation bounds:

```rust
impl engine::Transform2D
```

Creates a transform that preserves every point. Use it to remove a camera/group transform explicitly.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/transform.rs#L24)

<a id="api-engine-3a-3aTransform2D-3a-3arotation"></a>

#### `engine::Transform2D::rotation`

```rust
fn rotation(radians: f32) -> Self
```

Implementation bounds:

```rust
impl engine::Transform2D
```

Creates a rotation in radians under the engine's y-down coordinate convention. This is an affine transform, not an animation clock.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/transform.rs#L65)

<a id="api-engine-3a-3aTransform2D-3a-3ascale"></a>

#### `engine::Transform2D::scale`

```rust
const fn scale(scale: engine::Vec2) -> Self
```

Implementation bounds:

```rust
impl engine::Transform2D
```

Creates independent x/y scaling about the coordinate origin. Compose or position your geometry deliberately when a different pivot is required.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/transform.rs#L43)

<a id="api-engine-3a-3aTransform2D-3a-3ascale-5funiform"></a>

#### `engine::Transform2D::scale_uniform`

```rust
const fn scale_uniform(scale: f32) -> Self
```

Implementation bounds:

```rust
impl engine::Transform2D
```

Creates equal x/y scaling about the coordinate origin, preserving aspect ratio.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/transform.rs#L51)

<a id="api-engine-3a-3aTransform2D-3a-3askew"></a>

#### `engine::Transform2D::skew`

```rust
const fn skew(skew: engine::Vec2) -> Self
```

Implementation bounds:

```rust
impl engine::Transform2D
```

Skew: `x += y * skew.x` and `y += x * skew.y`. A shadow leaning
with the light uses `skew(vec2(k, 0.0))`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/transform.rs#L57)

<a id="api-engine-3a-3aTransform2D-3a-3atransform-5fpoint"></a>

#### `engine::Transform2D::transform_point`

```rust
fn transform_point(self, point: engine::Vec2) -> engine::Vec2
```

Implementation bounds:

```rust
impl engine::Transform2D
```

Applies the affine matrix and translation to a point. It produces logical transformed coordinates without performing viewport projection.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/transform.rs#L81)

<a id="api-engine-3a-3aTransform2D-3a-3atranslation"></a>

#### `engine::Transform2D::translation`

```rust
const fn translation(offset: engine::Vec2) -> Self
```

Implementation bounds:

```rust
impl engine::Transform2D
```

Creates a transform that adds the given logical offset. Moving a world layer by the negative camera position implements a simple camera.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/transform.rs#L35)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::Transform2D::impl::core::default::Default::default](#api-engine-3a-3aTransform2D-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault) | <code>fn default() -&gt; Self</code> | Produces the identity affine transform, preserving point coordinates. |
| [engine::Transform2D::impl::core::ops::Mul::Output](#api-engine-3a-3aTransform2D-3a-3aimpl-3a-3acore-3a-3aops-3a-3aMul-3a-3aOutput) | <code>type Output = engine::Transform2D</code> | A composed Transform2D rather than a transformed point; use transform_point to apply it to coordinates. |
| [engine::Transform2D::impl::core::ops::Mul::mul](#api-engine-3a-3aTransform2D-3a-3aimpl-3a-3acore-3a-3aops-3a-3aMul-3a-3amul) | <code>fn mul(self, rhs: Self) -&gt; &lt;Self as core::ops::Mul&gt;::Output</code> | Composes affine transforms with the right-hand transform applied first. The resulting translation includes the left transform’s effect on the right translation. |

<a id="api-engine-3a-3aTransform2D-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault"></a>

#### `engine::Transform2D::impl::core::default::Default::default`

```rust
fn default() -> Self
```

Implementation bounds:

```rust
impl core::default::Default for engine::Transform2D
```

Produces the identity affine transform, preserving point coordinates.

[Trait documentation: `core::default::Default`](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/transform.rs#L111)

<a id="api-engine-3a-3aTransform2D-3a-3aimpl-3a-3acore-3a-3aops-3a-3aMul-3a-3aOutput"></a>

#### `engine::Transform2D::impl::core::ops::Mul::Output`

```rust
type Output = engine::Transform2D
```

Implementation bounds:

```rust
impl core::ops::Mul for engine::Transform2D
```

A composed Transform2D rather than a transformed point; use transform_point to apply it to coordinates.

[Trait documentation: `core::ops::Mul`](https://doc.rust-lang.org/stable/core/ops/trait.Mul.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/transform.rs#L117)

<a id="api-engine-3a-3aTransform2D-3a-3aimpl-3a-3acore-3a-3aops-3a-3aMul-3a-3amul"></a>

#### `engine::Transform2D::impl::core::ops::Mul::mul`

```rust
fn mul(self, rhs: Self) -> <Self as core::ops::Mul>::Output
```

Implementation bounds:

```rust
impl core::ops::Mul for engine::Transform2D
```

Composes affine transforms with the right-hand transform applied first. The resulting translation includes the left transform’s effect on the right translation.

[Trait documentation: `core::ops::Mul`](https://doc.rust-lang.org/stable/core/ops/trait.Mul.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/transform.rs#L119)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::Transform2D
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::Transform2D
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::Transform2D
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::Transform2D
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::Transform2D
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::Transform2D
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::Transform2D
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::Transform2D
```

[Trait documentation](https://doc.rust-lang.org/stable/core/ops/trait.Mul.html)

```rust
impl core::ops::Mul for engine::Transform2D
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::Transform2D
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::Transform2D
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

Related types: [MeshGeometry](@/reference/mesh-geometry.md), [MeshSource](@/reference/mesh-source.md), [MeshInit](@/reference/mesh-init.md), [MeshMutation](@/reference/mesh-mutation.md).

[Meshes](@/concepts/meshes.md) connects geometry, UVs and retained sources. [Layers and transforms](@/concepts/layers-transforms.md) explains coordinate composition.
