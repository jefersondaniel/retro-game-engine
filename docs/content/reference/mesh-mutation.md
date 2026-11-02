+++
title = "MeshMutation"
[extra]
generated_by = "docs-generator"
+++

`MeshMutation` replaces only the selected parts of a retained mesh: geometry, source, wrap, transform or draw state. This keeps deformation or movement updates separate from creation and preserves the item's identity.

Validation considers the resulting combination, including sprite-region UV and wrap restrictions, before committing. An empty mutation does nothing; explicit clear methods remove clips and color transforms.

## Use it

The triangle uses a complete image with clamped UVs. Supply an existing layer and image from this runtime; the helper returns a retained ItemId.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-mesh -->

```rust
pub fn triangle(
    ctx: &mut FrameContext<'_>,
    layer: LayerId,
    image: Image,
) -> anyhow::Result<ItemId> {
    let geometry = MeshGeometry::indexed_triangles(
        vec![
            MeshVertex {
                position: vec2(0.0, 0.0),
                uv: vec2(0.0, 0.0),
                color: Color::WHITE,
            },
            MeshVertex {
                position: vec2(32.0, 0.0),
                uv: vec2(1.0, 0.0),
                color: Color::WHITE,
            },
            MeshVertex {
                position: vec2(0.0, 32.0),
                uv: vec2(0.0, 1.0),
                color: Color::WHITE,
            },
        ],
        vec![0, 1, 2],
    )?;
    let item = ctx.renderer.create_mesh(
        MeshInit::new(layer, MeshSource::Image(image), geometry).wrap(TextureWrap::ClampToEdge),
    )?;
    ctx.renderer
        .update_mesh(item, MeshMutation::new().position(vec2(16.0, 16.0)))?;
    Ok(item)
}
```
<!-- END COMPILED: reference-mesh -->

<a id="api-engine-3a-3aMeshMutation"></a>

## API: `engine::MeshMutation`

```rust
struct MeshMutation
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L248)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::MeshMutation::blend](#api-engine-3a-3aMeshMutation-3a-3ablend) | <code>fn blend(self, blend: engine::BlendMode) -&gt; Self</code> | Chooses source/destination pixel composition. Blend compatibility can split adjacent batches; retained item ordering is preserved. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::MeshMutation::clear_clip](#api-engine-3a-3aMeshMutation-3a-3aclear-5fclip) | <code>fn clear_clip(self) -&gt; Self</code> | Removes this item’s clip. A layer-level clip still applies if configured. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::MeshMutation::clear_color_transform](#api-engine-3a-3aMeshMutation-3a-3aclear-5fcolor-5ftransform) | <code>fn clear_color_transform(self) -&gt; Self</code> | Restores identity color-transform behavior while retaining ordinary color modulation and other draw settings. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::MeshMutation::clip](#api-engine-3a-3aMeshMutation-3a-3aclip) | <code>fn clip(self, clip: engine::ItemClip) -&gt; Self</code> | Assigns an item-local or logical screen-space clipping rectangle. It combines with layer clipping during final scissor resolution. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::MeshMutation::color_mod](#api-engine-3a-3aMeshMutation-3a-3acolor-5fmod) | <code>fn color_mod(self, color: engine::Color) -&gt; Self</code> | Applies straight-alpha per-item multiplication to sampled color. White preserves original colors; alpha changes opacity before blending. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::MeshMutation::color_transform](#api-engine-3a-3aMeshMutation-3a-3acolor-5ftransform) | <code>fn color_transform(self, color_transform: engine::ColorTransform) -&gt; Self</code> | Applies desaturation, additive RGB and inversion in the renderer’s defined order. It changes draw state rather than mutating the source image. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::MeshMutation::geometry](#api-engine-3a-3aMeshMutation-3a-3ageometry) | <code>fn geometry(self, geometry: engine::MeshGeometry) -&gt; Self</code> | Replaces the validated indexed triangles. The resulting UVs are rechecked against the selected source and wrap mode. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::MeshMutation::local_transform](#api-engine-3a-3aMeshMutation-3a-3alocal-5ftransform) | <code>fn local_transform(self, transform: engine::Transform2D) -&gt; Self</code> | An extra transform applied to the item's local coordinates after the origin offset and before scale, flips, rotation, and position: for example `Transform2D::skew` for a leaning shadow, or a first scale and flip stage under the item's own. Identity by default. |
| [engine::MeshMutation::new](#api-engine-3a-3aMeshMutation-3a-3anew) | <code>fn new() -&gt; Self</code> | Creates an empty partial update; applying it leaves the retained item unchanged. |
| [engine::MeshMutation::origin](#api-engine-3a-3aMeshMutation-3a-3aorigin) | <code>fn origin(self, origin: engine::Vec2) -&gt; Self</code> | Sets the local pivot subtracted from geometry before scale/rotation. This changes rotation/scaling behavior without moving source pixels. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::MeshMutation::position](#api-engine-3a-3aMeshMutation-3a-3aposition) | <code>fn position(self, position: engine::Vec2) -&gt; Self</code> | Places the item in logical layer coordinates before the layer transform. The value is not a physical window-pixel location. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::MeshMutation::rotation](#api-engine-3a-3aMeshMutation-3a-3arotation) | <code>fn rotation(self, radians: f32) -&gt; Self</code> | Sets local rotation in radians in the engine’s y-down coordinate system. The origin is the pivot before rotation and translation. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::MeshMutation::scale](#api-engine-3a-3aMeshMutation-3a-3ascale) | <code>fn scale(self, scale: engine::Vec2) -&gt; Self</code> | Sets independent local x/y scale factors. The origin is subtracted before scaling; negative scale is valid transform math. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::MeshMutation::scale_uniform](#api-engine-3a-3aMeshMutation-3a-3ascale-5funiform) | <code>fn scale_uniform(self, scale: f32) -&gt; Self</code> | Sets the same local scale factor on both axes while preserving the other transform components. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::MeshMutation::source](#api-engine-3a-3aMeshMutation-3a-3asource) | <code>fn source(self, source: engine::MeshSource) -&gt; Self</code> | Replaces the texture resource while retaining the item ID and unmentioned state. The owner validates liveness and source-specific restrictions before applying the patch. |
| [engine::MeshMutation::visible](#api-engine-3a-3aMeshMutation-3a-3avisible) | <code>fn visible(self, visible: bool) -&gt; Self</code> | Shows or hides the item without destroying it, so pooled items can be reused; the item keeps its place in the draw order. An item draws only while it and its layer are visible. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::MeshMutation::wrap](#api-engine-3a-3aMeshMutation-3a-3awrap) | <code>fn wrap(self, wrap: engine::TextureWrap) -&gt; Self</code> | Selects edge clamping or repeat sampling. Sprite-region meshes reject repeat; the resulting source/wrap combination is validated before mutation. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::MeshMutation::z](#api-engine-3a-3aMeshMutation-3a-3az) | <code>fn z(self, z: i32) -&gt; Self</code> | Chooses item depth within its layer. Ordering uses layer priority first, then z and insertion order; changing z can require rebuilding render order. Only this selected patch property changes; unmentioned fields are preserved. |

<a id="api-engine-3a-3aMeshMutation-3a-3ablend"></a>

#### `engine::MeshMutation::blend`

```rust
fn blend(self, blend: engine::BlendMode) -> Self
```

Implementation bounds:

```rust
impl engine::MeshMutation
```

Chooses source/destination pixel composition. Blend compatibility can split adjacent batches; retained item ordering is preserved. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L339)

<a id="api-engine-3a-3aMeshMutation-3a-3aclear-5fclip"></a>

#### `engine::MeshMutation::clear_clip`

```rust
fn clear_clip(self) -> Self
```

Implementation bounds:

```rust
impl engine::MeshMutation
```

Removes this item’s clip. A layer-level clip still applies if configured. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L354)

<a id="api-engine-3a-3aMeshMutation-3a-3aclear-5fcolor-5ftransform"></a>

#### `engine::MeshMutation::clear_color_transform`

```rust
fn clear_color_transform(self) -> Self
```

Implementation bounds:

```rust
impl engine::MeshMutation
```

Restores identity color-transform behavior while retaining ordinary color modulation and other draw settings. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L334)

<a id="api-engine-3a-3aMeshMutation-3a-3aclip"></a>

#### `engine::MeshMutation::clip`

```rust
fn clip(self, clip: engine::ItemClip) -> Self
```

Implementation bounds:

```rust
impl engine::MeshMutation
```

Assigns an item-local or logical screen-space clipping rectangle. It combines with layer clipping during final scissor resolution. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L344)

<a id="api-engine-3a-3aMeshMutation-3a-3acolor-5fmod"></a>

#### `engine::MeshMutation::color_mod`

```rust
fn color_mod(self, color: engine::Color) -> Self
```

Implementation bounds:

```rust
impl engine::MeshMutation
```

Applies straight-alpha per-item multiplication to sampled color. White preserves original colors; alpha changes opacity before blending. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L324)

<a id="api-engine-3a-3aMeshMutation-3a-3acolor-5ftransform"></a>

#### `engine::MeshMutation::color_transform`

```rust
fn color_transform(self, color_transform: engine::ColorTransform) -> Self
```

Implementation bounds:

```rust
impl engine::MeshMutation
```

Applies desaturation, additive RGB and inversion in the renderer’s defined order. It changes draw state rather than mutating the source image. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L329)

<a id="api-engine-3a-3aMeshMutation-3a-3ageometry"></a>

#### `engine::MeshMutation::geometry`

```rust
fn geometry(self, geometry: engine::MeshGeometry) -> Self
```

Implementation bounds:

```rust
impl engine::MeshMutation
```

Replaces the validated indexed triangles. The resulting UVs are rechecked against the selected source and wrap mode. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L275)

<a id="api-engine-3a-3aMeshMutation-3a-3alocal-5ftransform"></a>

#### `engine::MeshMutation::local_transform`

```rust
fn local_transform(self, transform: engine::Transform2D) -> Self
```

Implementation bounds:

```rust
impl engine::MeshMutation
```

An extra transform applied to the item's local coordinates after the
origin offset and before scale, flips, rotation, and position: for
example `Transform2D::skew` for a leaning shadow, or a first scale and
flip stage under the item's own. Identity by default.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L319)

<a id="api-engine-3a-3aMeshMutation-3a-3anew"></a>

#### `engine::MeshMutation::new`

```rust
fn new() -> Self
```

Implementation bounds:

```rust
impl engine::MeshMutation
```

Creates an empty partial update; applying it leaves the retained item unchanged.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L266)

<a id="api-engine-3a-3aMeshMutation-3a-3aorigin"></a>

#### `engine::MeshMutation::origin`

```rust
fn origin(self, origin: engine::Vec2) -> Self
```

Implementation bounds:

```rust
impl engine::MeshMutation
```

Sets the local pivot subtracted from geometry before scale/rotation. This changes rotation/scaling behavior without moving source pixels. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L310)

<a id="api-engine-3a-3aMeshMutation-3a-3aposition"></a>

#### `engine::MeshMutation::position`

```rust
fn position(self, position: engine::Vec2) -> Self
```

Implementation bounds:

```rust
impl engine::MeshMutation
```

Places the item in logical layer coordinates before the layer transform. The value is not a physical window-pixel location. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L290)

<a id="api-engine-3a-3aMeshMutation-3a-3arotation"></a>

#### `engine::MeshMutation::rotation`

```rust
fn rotation(self, radians: f32) -> Self
```

Implementation bounds:

```rust
impl engine::MeshMutation
```

Sets local rotation in radians in the engine’s y-down coordinate system. The origin is the pivot before rotation and translation. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L305)

<a id="api-engine-3a-3aMeshMutation-3a-3ascale"></a>

#### `engine::MeshMutation::scale`

```rust
fn scale(self, scale: engine::Vec2) -> Self
```

Implementation bounds:

```rust
impl engine::MeshMutation
```

Sets independent local x/y scale factors. The origin is subtracted before scaling; negative scale is valid transform math. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L295)

<a id="api-engine-3a-3aMeshMutation-3a-3ascale-5funiform"></a>

#### `engine::MeshMutation::scale_uniform`

```rust
fn scale_uniform(self, scale: f32) -> Self
```

Implementation bounds:

```rust
impl engine::MeshMutation
```

Sets the same local scale factor on both axes while preserving the other transform components. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L300)

<a id="api-engine-3a-3aMeshMutation-3a-3asource"></a>

#### `engine::MeshMutation::source`

```rust
fn source(self, source: engine::MeshSource) -> Self
```

Implementation bounds:

```rust
impl engine::MeshMutation
```

Replaces the texture resource while retaining the item ID and unmentioned state. The owner validates liveness and source-specific restrictions before applying the patch.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L270)

<a id="api-engine-3a-3aMeshMutation-3a-3avisible"></a>

#### `engine::MeshMutation::visible`

```rust
fn visible(self, visible: bool) -> Self
```

Implementation bounds:

```rust
impl engine::MeshMutation
```

Shows or hides the item without destroying it, so pooled items can be reused; the item keeps its place in the draw order. An item draws only while it and its layer are visible. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L349)

<a id="api-engine-3a-3aMeshMutation-3a-3awrap"></a>

#### `engine::MeshMutation::wrap`

```rust
fn wrap(self, wrap: engine::TextureWrap) -> Self
```

Implementation bounds:

```rust
impl engine::MeshMutation
```

Selects edge clamping or repeat sampling. Sprite-region meshes reject repeat; the resulting source/wrap combination is validated before mutation. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L280)

<a id="api-engine-3a-3aMeshMutation-3a-3az"></a>

#### `engine::MeshMutation::z`

```rust
fn z(self, z: i32) -> Self
```

Implementation bounds:

```rust
impl engine::MeshMutation
```

Chooses item depth within its layer. Ordering uses layer priority first, then z and insertion order; changing z can require rebuilding render order. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L285)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::MeshMutation
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::MeshMutation
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::MeshMutation
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::MeshMutation
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::MeshMutation
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::MeshMutation
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::MeshMutation
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::MeshMutation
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

Related types: [MeshGeometry](/reference/mesh-geometry/), [MeshSource](/reference/mesh-source/), [MeshInit](/reference/mesh-init/), [Transform2D](/reference/transform2-d/).

[Meshes](/concepts/meshes/) connects geometry, UVs and retained sources. [Layers and transforms](/concepts/layers-transforms/) explains coordinate composition.
