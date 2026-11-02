+++
title = "MeshInit"
[extra]
generated_by = "docs-generator"
+++

`MeshInit` combines a layer, texture source and validated geometry with optional transform and draw settings. It is the complete description passed to Renderer::create_mesh, not a per-frame draw command.

Defaults use clamped wrap, zero position/origin/rotation/z, unit scale, white modulation and alpha blend. Use MeshMutation for later partial updates so unchanged geometry and source remain retained.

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

<a id="api-engine-3a-3aMeshInit"></a>

## API: `engine::MeshInit`

```rust
struct MeshInit
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L142)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::MeshInit::blend](#api-engine-3a-3aMeshInit-3a-3ablend) | <code>fn blend(self, blend: engine::BlendMode) -&gt; Self</code> | Chooses source/destination pixel composition. Blend compatibility can split adjacent batches; retained item ordering is preserved. The builder returns the updated initialization value for chaining. |
| [engine::MeshInit::clear_clip](#api-engine-3a-3aMeshInit-3a-3aclear-5fclip) | <code>fn clear_clip(self) -&gt; Self</code> | Removes this item’s clip. A layer-level clip still applies if configured. The builder returns the updated initialization value for chaining. |
| [engine::MeshInit::clear_color_transform](#api-engine-3a-3aMeshInit-3a-3aclear-5fcolor-5ftransform) | <code>fn clear_color_transform(self) -&gt; Self</code> | Restores identity color-transform behavior while retaining ordinary color modulation and other draw settings. The builder returns the updated initialization value for chaining. |
| [engine::MeshInit::clip](#api-engine-3a-3aMeshInit-3a-3aclip) | <code>fn clip(self, clip: engine::ItemClip) -&gt; Self</code> | Assigns an item-local or logical screen-space clipping rectangle. It combines with layer clipping during final scissor resolution. The builder returns the updated initialization value for chaining. |
| [engine::MeshInit::color_mod](#api-engine-3a-3aMeshInit-3a-3acolor-5fmod) | <code>fn color_mod(self, color: engine::Color) -&gt; Self</code> | Applies straight-alpha per-item multiplication to sampled color. White preserves original colors; alpha changes opacity before blending. The builder returns the updated initialization value for chaining. |
| [engine::MeshInit::color_transform](#api-engine-3a-3aMeshInit-3a-3acolor-5ftransform) | <code>fn color_transform(self, color_transform: engine::ColorTransform) -&gt; Self</code> | Applies desaturation, additive RGB and inversion in the renderer’s defined order. It changes draw state rather than mutating the source image. The builder returns the updated initialization value for chaining. |
| [engine::MeshInit::field::blend](#api-engine-3a-3aMeshInit-3a-3afield-3a-3ablend) | <code>blend: engine::BlendMode</code> | Chooses source/destination pixel composition. Blend compatibility can split adjacent batches; retained item ordering is preserved. |
| [engine::MeshInit::field::clip](#api-engine-3a-3aMeshInit-3a-3afield-3a-3aclip) | <code>clip: core::option::Option&lt;engine::ItemClip&gt;</code> | Optional item-local or screen-space clip. None disables only the item clip, not a layer clip. |
| [engine::MeshInit::field::color_mod](#api-engine-3a-3aMeshInit-3a-3afield-3a-3acolor-5fmod) | <code>color_mod: engine::Color</code> | Applies straight-alpha per-item multiplication to sampled color. White preserves original colors; alpha changes opacity before blending. |
| [engine::MeshInit::field::color_transform](#api-engine-3a-3aMeshInit-3a-3afield-3a-3acolor-5ftransform) | <code>color_transform: engine::ColorTransform</code> | Per-item color-transform data. Identity leaves sampled RGB unchanged apart from ordinary modulation. |
| [engine::MeshInit::field::geometry](#api-engine-3a-3aMeshInit-3a-3afield-3a-3ageometry) | <code>geometry: engine::MeshGeometry</code> | Validated triangle geometry retained by the mesh. Source-specific UV constraints are checked during creation. |
| [engine::MeshInit::field::layer](#api-engine-3a-3aMeshInit-3a-3afield-3a-3alayer) | <code>layer: engine::LayerId</code> | The LayerId owning this item. Creation validates that it belongs to the current renderer. |
| [engine::MeshInit::field::local_transform](#api-engine-3a-3aMeshInit-3a-3afield-3a-3alocal-5ftransform) | <code>local_transform: engine::Transform2D</code> | Extra affine transform applied after the origin offset and before scale, flips, rotation and position, such as a skew for a leaning shadow. Identity by default. |
| [engine::MeshInit::field::origin](#api-engine-3a-3aMeshInit-3a-3afield-3a-3aorigin) | <code>origin: engine::Vec2</code> | Sets the local pivot subtracted from geometry before scale/rotation. This changes rotation/scaling behavior without moving source pixels. |
| [engine::MeshInit::field::position](#api-engine-3a-3aMeshInit-3a-3afield-3a-3aposition) | <code>position: engine::Vec2</code> | Places the item in logical layer coordinates before the layer transform. The value is not a physical window-pixel location. |
| [engine::MeshInit::field::rotation](#api-engine-3a-3aMeshInit-3a-3afield-3a-3arotation) | <code>rotation: f32</code> | Sets local rotation in radians in the engine’s y-down coordinate system. The origin is the pivot before rotation and translation. |
| [engine::MeshInit::field::scale](#api-engine-3a-3aMeshInit-3a-3afield-3a-3ascale) | <code>scale: engine::Vec2</code> | Sets independent local x/y scale factors. The origin is subtracted before scaling; negative scale is valid transform math. |
| [engine::MeshInit::field::source](#api-engine-3a-3aMeshInit-3a-3afield-3a-3asource) | <code>source: engine::MeshSource</code> | Texture source retained by the item; pending sources can remain invisible until ready. |
| [engine::MeshInit::field::visible](#api-engine-3a-3aMeshInit-3a-3afield-3a-3avisible) | <code>visible: bool</code> | Whether the item draws. A hidden item keeps its place in the draw order and costs nothing to draw; showing it draws it there again. |
| [engine::MeshInit::field::wrap](#api-engine-3a-3aMeshInit-3a-3afield-3a-3awrap) | <code>wrap: engine::TextureWrap</code> | Selects edge clamping or repeat sampling. Sprite-region meshes reject repeat; the resulting source/wrap combination is validated before mutation. |
| [engine::MeshInit::field::z](#api-engine-3a-3aMeshInit-3a-3afield-3a-3az) | <code>z: i32</code> | Chooses item depth within its layer. Ordering uses layer priority first, then z and insertion order; changing z can require rebuilding render order. |
| [engine::MeshInit::local_transform](#api-engine-3a-3aMeshInit-3a-3alocal-5ftransform) | <code>fn local_transform(self, transform: engine::Transform2D) -&gt; Self</code> | An extra transform applied to the item's local coordinates after the origin offset and before scale, flips, rotation, and position: for example `Transform2D::skew` for a leaning shadow, or a first scale and flip stage under the item's own. Identity by default. |
| [engine::MeshInit::new](#api-engine-3a-3aMeshInit-3a-3anew) | <code>fn new(layer: engine::LayerId, source: engine::MeshSource, geometry: engine::MeshGeometry) -&gt; Self</code> | Starts complete mesh initialization with a layer, source and validated geometry. Defaults include clamped wrap, unit scale and alpha blending. |
| [engine::MeshInit::origin](#api-engine-3a-3aMeshInit-3a-3aorigin) | <code>fn origin(self, origin: engine::Vec2) -&gt; Self</code> | Sets the local pivot subtracted from geometry before scale/rotation. This changes rotation/scaling behavior without moving source pixels. The builder returns the updated initialization value for chaining. |
| [engine::MeshInit::position](#api-engine-3a-3aMeshInit-3a-3aposition) | <code>fn position(self, position: engine::Vec2) -&gt; Self</code> | Places the item in logical layer coordinates before the layer transform. The value is not a physical window-pixel location. The builder returns the updated initialization value for chaining. |
| [engine::MeshInit::rotation](#api-engine-3a-3aMeshInit-3a-3arotation) | <code>fn rotation(self, radians: f32) -&gt; Self</code> | Sets local rotation in radians in the engine’s y-down coordinate system. The origin is the pivot before rotation and translation. The builder returns the updated initialization value for chaining. |
| [engine::MeshInit::scale](#api-engine-3a-3aMeshInit-3a-3ascale) | <code>fn scale(self, scale: engine::Vec2) -&gt; Self</code> | Sets independent local x/y scale factors. The origin is subtracted before scaling; negative scale is valid transform math. The builder returns the updated initialization value for chaining. |
| [engine::MeshInit::scale_uniform](#api-engine-3a-3aMeshInit-3a-3ascale-5funiform) | <code>fn scale_uniform(self, scale: f32) -&gt; Self</code> | Sets the same local scale factor on both axes while preserving the other transform components. The builder returns the updated initialization value for chaining. |
| [engine::MeshInit::visible](#api-engine-3a-3aMeshInit-3a-3avisible) | <code>fn visible(self, visible: bool) -&gt; Self</code> | Shows or hides the item. A hidden item draws nothing and costs nothing to draw, keeps its place in the draw order, and draws there again when shown; prewarm its source if it must appear without a frame's delay. Defaults to true. The builder returns the updated initialization value for chaining. |
| [engine::MeshInit::wrap](#api-engine-3a-3aMeshInit-3a-3awrap) | <code>fn wrap(self, wrap: engine::TextureWrap) -&gt; Self</code> | Selects edge clamping or repeat sampling. Sprite-region meshes reject repeat; the resulting source/wrap combination is validated before mutation. The builder returns the updated initialization value for chaining. |
| [engine::MeshInit::z](#api-engine-3a-3aMeshInit-3a-3az) | <code>fn z(self, z: i32) -&gt; Self</code> | Chooses item depth within its layer. Ordering uses layer priority first, then z and insertion order; changing z can require rebuilding render order. The builder returns the updated initialization value for chaining. |

<a id="api-engine-3a-3aMeshInit-3a-3ablend"></a>

#### `engine::MeshInit::blend`

```rust
fn blend(self, blend: engine::BlendMode) -> Self
```

Implementation bounds:

```rust
impl engine::MeshInit
```

Chooses source/destination pixel composition. Blend compatibility can split adjacent batches; retained item ordering is preserved. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L242)

<a id="api-engine-3a-3aMeshInit-3a-3aclear-5fclip"></a>

#### `engine::MeshInit::clear_clip`

```rust
fn clear_clip(self) -> Self
```

Implementation bounds:

```rust
impl engine::MeshInit
```

Removes this item’s clip. A layer-level clip still applies if configured. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L257)

<a id="api-engine-3a-3aMeshInit-3a-3aclear-5fcolor-5ftransform"></a>

#### `engine::MeshInit::clear_color_transform`

```rust
fn clear_color_transform(self) -> Self
```

Implementation bounds:

```rust
impl engine::MeshInit
```

Restores identity color-transform behavior while retaining ordinary color modulation and other draw settings. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L237)

<a id="api-engine-3a-3aMeshInit-3a-3aclip"></a>

#### `engine::MeshInit::clip`

```rust
fn clip(self, clip: engine::ItemClip) -> Self
```

Implementation bounds:

```rust
impl engine::MeshInit
```

Assigns an item-local or logical screen-space clipping rectangle. It combines with layer clipping during final scissor resolution. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L247)

<a id="api-engine-3a-3aMeshInit-3a-3acolor-5fmod"></a>

#### `engine::MeshInit::color_mod`

```rust
fn color_mod(self, color: engine::Color) -> Self
```

Implementation bounds:

```rust
impl engine::MeshInit
```

Applies straight-alpha per-item multiplication to sampled color. White preserves original colors; alpha changes opacity before blending. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L227)

<a id="api-engine-3a-3aMeshInit-3a-3acolor-5ftransform"></a>

#### `engine::MeshInit::color_transform`

```rust
fn color_transform(self, color_transform: engine::ColorTransform) -> Self
```

Implementation bounds:

```rust
impl engine::MeshInit
```

Applies desaturation, additive RGB and inversion in the renderer’s defined order. It changes draw state rather than mutating the source image. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L232)

<a id="api-engine-3a-3aMeshInit-3a-3afield-3a-3ablend"></a>

#### `engine::MeshInit::field::blend`

```rust
blend: engine::BlendMode
```

Chooses source/destination pixel composition. Blend compatibility can split adjacent batches; retained item ordering is preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L155)

<a id="api-engine-3a-3aMeshInit-3a-3afield-3a-3aclip"></a>

#### `engine::MeshInit::field::clip`

```rust
clip: core::option::Option<engine::ItemClip>
```

Optional item-local or screen-space clip. None disables only the item clip, not a layer clip.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L156)

<a id="api-engine-3a-3aMeshInit-3a-3afield-3a-3acolor-5fmod"></a>

#### `engine::MeshInit::field::color_mod`

```rust
color_mod: engine::Color
```

Applies straight-alpha per-item multiplication to sampled color. White preserves original colors; alpha changes opacity before blending.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L153)

<a id="api-engine-3a-3aMeshInit-3a-3afield-3a-3acolor-5ftransform"></a>

#### `engine::MeshInit::field::color_transform`

```rust
color_transform: engine::ColorTransform
```

Per-item color-transform data. Identity leaves sampled RGB unchanged apart from ordinary modulation.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L154)

<a id="api-engine-3a-3aMeshInit-3a-3afield-3a-3ageometry"></a>

#### `engine::MeshInit::field::geometry`

```rust
geometry: engine::MeshGeometry
```

Validated triangle geometry retained by the mesh. Source-specific UV constraints are checked during creation.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L145)

<a id="api-engine-3a-3aMeshInit-3a-3afield-3a-3alayer"></a>

#### `engine::MeshInit::field::layer`

```rust
layer: engine::LayerId
```

The LayerId owning this item. Creation validates that it belongs to the current renderer.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L143)

<a id="api-engine-3a-3aMeshInit-3a-3afield-3a-3alocal-5ftransform"></a>

#### `engine::MeshInit::field::local_transform`

```rust
local_transform: engine::Transform2D
```

Extra affine transform applied after the origin offset and before scale, flips, rotation and position, such as a skew for a leaning shadow. Identity by default.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L152)

<a id="api-engine-3a-3aMeshInit-3a-3afield-3a-3aorigin"></a>

#### `engine::MeshInit::field::origin`

```rust
origin: engine::Vec2
```

Sets the local pivot subtracted from geometry before scale/rotation. This changes rotation/scaling behavior without moving source pixels.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L151)

<a id="api-engine-3a-3aMeshInit-3a-3afield-3a-3aposition"></a>

#### `engine::MeshInit::field::position`

```rust
position: engine::Vec2
```

Places the item in logical layer coordinates before the layer transform. The value is not a physical window-pixel location.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L148)

<a id="api-engine-3a-3aMeshInit-3a-3afield-3a-3arotation"></a>

#### `engine::MeshInit::field::rotation`

```rust
rotation: f32
```

Sets local rotation in radians in the engine’s y-down coordinate system. The origin is the pivot before rotation and translation.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L150)

<a id="api-engine-3a-3aMeshInit-3a-3afield-3a-3ascale"></a>

#### `engine::MeshInit::field::scale`

```rust
scale: engine::Vec2
```

Sets independent local x/y scale factors. The origin is subtracted before scaling; negative scale is valid transform math.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L149)

<a id="api-engine-3a-3aMeshInit-3a-3afield-3a-3asource"></a>

#### `engine::MeshInit::field::source`

```rust
source: engine::MeshSource
```

Texture source retained by the item; pending sources can remain invisible until ready.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L144)

<a id="api-engine-3a-3aMeshInit-3a-3afield-3a-3avisible"></a>

#### `engine::MeshInit::field::visible`

```rust
visible: bool
```

Whether the item draws. A hidden item keeps its place in the draw
order and costs nothing to draw; showing it draws it there again.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L159)

<a id="api-engine-3a-3aMeshInit-3a-3afield-3a-3awrap"></a>

#### `engine::MeshInit::field::wrap`

```rust
wrap: engine::TextureWrap
```

Selects edge clamping or repeat sampling. Sprite-region meshes reject repeat; the resulting source/wrap combination is validated before mutation.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L146)

<a id="api-engine-3a-3aMeshInit-3a-3afield-3a-3az"></a>

#### `engine::MeshInit::field::z`

```rust
z: i32
```

Chooses item depth within its layer. Ordering uses layer priority first, then z and insertion order; changing z can require rebuilding render order.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L147)

<a id="api-engine-3a-3aMeshInit-3a-3alocal-5ftransform"></a>

#### `engine::MeshInit::local_transform`

```rust
fn local_transform(self, transform: engine::Transform2D) -> Self
```

Implementation bounds:

```rust
impl engine::MeshInit
```

An extra transform applied to the item's local coordinates after the
origin offset and before scale, flips, rotation, and position: for
example `Transform2D::skew` for a leaning shadow, or a first scale and
flip stage under the item's own. Identity by default.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L222)

<a id="api-engine-3a-3aMeshInit-3a-3anew"></a>

#### `engine::MeshInit::new`

```rust
fn new(layer: engine::LayerId, source: engine::MeshSource, geometry: engine::MeshGeometry) -> Self
```

Implementation bounds:

```rust
impl engine::MeshInit
```

Starts complete mesh initialization with a layer, source and validated geometry. Defaults include clamped wrap, unit scale and alpha blending.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L163)

<a id="api-engine-3a-3aMeshInit-3a-3aorigin"></a>

#### `engine::MeshInit::origin`

```rust
fn origin(self, origin: engine::Vec2) -> Self
```

Implementation bounds:

```rust
impl engine::MeshInit
```

Sets the local pivot subtracted from geometry before scale/rotation. This changes rotation/scaling behavior without moving source pixels. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L213)

<a id="api-engine-3a-3aMeshInit-3a-3aposition"></a>

#### `engine::MeshInit::position`

```rust
fn position(self, position: engine::Vec2) -> Self
```

Implementation bounds:

```rust
impl engine::MeshInit
```

Places the item in logical layer coordinates before the layer transform. The value is not a physical window-pixel location. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L193)

<a id="api-engine-3a-3aMeshInit-3a-3arotation"></a>

#### `engine::MeshInit::rotation`

```rust
fn rotation(self, radians: f32) -> Self
```

Implementation bounds:

```rust
impl engine::MeshInit
```

Sets local rotation in radians in the engine’s y-down coordinate system. The origin is the pivot before rotation and translation. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L208)

<a id="api-engine-3a-3aMeshInit-3a-3ascale"></a>

#### `engine::MeshInit::scale`

```rust
fn scale(self, scale: engine::Vec2) -> Self
```

Implementation bounds:

```rust
impl engine::MeshInit
```

Sets independent local x/y scale factors. The origin is subtracted before scaling; negative scale is valid transform math. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L198)

<a id="api-engine-3a-3aMeshInit-3a-3ascale-5funiform"></a>

#### `engine::MeshInit::scale_uniform`

```rust
fn scale_uniform(self, scale: f32) -> Self
```

Implementation bounds:

```rust
impl engine::MeshInit
```

Sets the same local scale factor on both axes while preserving the other transform components. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L203)

<a id="api-engine-3a-3aMeshInit-3a-3avisible"></a>

#### `engine::MeshInit::visible`

```rust
fn visible(self, visible: bool) -> Self
```

Implementation bounds:

```rust
impl engine::MeshInit
```

Shows or hides the item. A hidden item draws nothing and costs nothing to draw, keeps its place in the draw order, and draws there again when shown; prewarm its source if it must appear without a frame's delay. Defaults to true. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L252)

<a id="api-engine-3a-3aMeshInit-3a-3awrap"></a>

#### `engine::MeshInit::wrap`

```rust
fn wrap(self, wrap: engine::TextureWrap) -> Self
```

Implementation bounds:

```rust
impl engine::MeshInit
```

Selects edge clamping or repeat sampling. Sprite-region meshes reject repeat; the resulting source/wrap combination is validated before mutation. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L183)

<a id="api-engine-3a-3aMeshInit-3a-3az"></a>

#### `engine::MeshInit::z`

```rust
fn z(self, z: i32) -> Self
```

Implementation bounds:

```rust
impl engine::MeshInit
```

Chooses item depth within its layer. Ordering uses layer priority first, then z and insertion order; changing z can require rebuilding render order. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L188)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::MeshInit
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::MeshInit
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::MeshInit
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::MeshInit
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::MeshInit
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::MeshInit
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::MeshInit
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::MeshInit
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

Related types: [MeshGeometry](/reference/mesh-geometry/), [MeshSource](/reference/mesh-source/), [MeshMutation](/reference/mesh-mutation/), [Transform2D](/reference/transform2-d/).

[Meshes](/concepts/meshes/) connects geometry, UVs and retained sources. [Layers and transforms](/concepts/layers-transforms/) explains coordinate composition.
