+++
title = "SpriteInit"
[extra]
generated_by = "docs-generator"
+++

`SpriteInit` describes a newly retained sprite's layer, transform and draw state. Its fluent setters let a game state its intent while defaults provide zero position/origin/rotation, unit scale, white modulation, alpha blending and no clip.

This is complete initialization rather than a patch: omitted properties use constructor defaults. The source image/atlas/variant is supplied to Renderer::create_sprite separately, and the resulting ItemId is retained for later updates.

## Use it

Import engine::prelude::* and call the helper with resources from the current runtime. Keep the handles your scene owns for explicit cleanup.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-sprite -->

```rust
pub struct FlagResources {
    pub image: Image,
    pub layer: LayerId,
    pub item: ItemId,
}
pub fn create_flag(ctx: &mut FrameContext<'_>) -> anyhow::Result<FlagResources> {
    let image = ctx.assets.load_image("game/flag.png");
    let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
    let item = ctx.renderer.create_sprite(
        SpriteSource::Image(image),
        SpriteInit::new(layer)
            .position(vec2(32.0, 48.0))
            .origin(vec2(8.0, 8.0)),
    )?;
    ctx.renderer
        .update_sprite(item, SpriteMutation::new().flip_h(true).z(2))?;
    Ok(FlagResources { image, layer, item })
}
```
<!-- END COMPILED: reference-sprite -->

<a id="api-engine-3a-3aSpriteInit"></a>

## API: `engine::SpriteInit`

```rust
struct SpriteInit
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L22)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::SpriteInit::blend](#api-engine-3a-3aSpriteInit-3a-3ablend) | <code>fn blend(self, blend: engine::BlendMode) -&gt; Self</code> | Chooses source/destination pixel composition. Blend compatibility can split adjacent batches; retained item ordering is preserved. The builder returns the updated initialization value for chaining. |
| [engine::SpriteInit::clear_clip](#api-engine-3a-3aSpriteInit-3a-3aclear-5fclip) | <code>fn clear_clip(self) -&gt; Self</code> | Removes this item’s clip. A layer-level clip still applies if configured. The builder returns the updated initialization value for chaining. |
| [engine::SpriteInit::clear_color_transform](#api-engine-3a-3aSpriteInit-3a-3aclear-5fcolor-5ftransform) | <code>fn clear_color_transform(self) -&gt; Self</code> | Restores identity color-transform behavior while retaining ordinary color modulation and other draw settings. The builder returns the updated initialization value for chaining. |
| [engine::SpriteInit::clip](#api-engine-3a-3aSpriteInit-3a-3aclip) | <code>fn clip(self, clip: engine::ItemClip) -&gt; Self</code> | Assigns an item-local or logical screen-space clipping rectangle. It combines with layer clipping during final scissor resolution. The builder returns the updated initialization value for chaining. |
| [engine::SpriteInit::color_mod](#api-engine-3a-3aSpriteInit-3a-3acolor-5fmod) | <code>fn color_mod(self, color_mod: engine::Color) -&gt; Self</code> | Applies straight-alpha per-item multiplication to sampled color. White preserves original colors; alpha changes opacity before blending. The builder returns the updated initialization value for chaining. |
| [engine::SpriteInit::color_transform](#api-engine-3a-3aSpriteInit-3a-3acolor-5ftransform) | <code>fn color_transform(self, color_transform: engine::ColorTransform) -&gt; Self</code> | Applies desaturation, additive RGB and inversion in the renderer’s defined order. It changes draw state rather than mutating the source image. The builder returns the updated initialization value for chaining. |
| [engine::SpriteInit::field::blend](#api-engine-3a-3aSpriteInit-3a-3afield-3a-3ablend) | <code>blend: engine::BlendMode</code> | Chooses source/destination pixel composition. Blend compatibility can split adjacent batches; retained item ordering is preserved. |
| [engine::SpriteInit::field::clip](#api-engine-3a-3aSpriteInit-3a-3afield-3a-3aclip) | <code>clip: core::option::Option&lt;engine::ItemClip&gt;</code> | Optional item-local or screen-space clip. None disables only the item clip, not a layer clip. |
| [engine::SpriteInit::field::color_mod](#api-engine-3a-3aSpriteInit-3a-3afield-3a-3acolor-5fmod) | <code>color_mod: engine::Color</code> | Applies straight-alpha per-item multiplication to sampled color. White preserves original colors; alpha changes opacity before blending. |
| [engine::SpriteInit::field::color_transform](#api-engine-3a-3aSpriteInit-3a-3afield-3a-3acolor-5ftransform) | <code>color_transform: engine::ColorTransform</code> | Per-item color-transform data. Identity leaves sampled RGB unchanged apart from ordinary modulation. |
| [engine::SpriteInit::field::flip_h](#api-engine-3a-3aSpriteInit-3a-3afield-3a-3aflip-5fh) | <code>flip_h: bool</code> | Mirrors sprite geometry horizontally in local space. Use this direct facing flag instead of coupling facing state to scale signs. |
| [engine::SpriteInit::field::flip_v](#api-engine-3a-3aSpriteInit-3a-3afield-3a-3aflip-5fv) | <code>flip_v: bool</code> | Mirrors sprite geometry vertically in local space. Other transform and source settings remain independent. |
| [engine::SpriteInit::field::layer](#api-engine-3a-3aSpriteInit-3a-3afield-3a-3alayer) | <code>layer: engine::LayerId</code> | The LayerId owning this item. Creation validates that it belongs to the current renderer. |
| [engine::SpriteInit::field::local_transform](#api-engine-3a-3aSpriteInit-3a-3afield-3a-3alocal-5ftransform) | <code>local_transform: engine::Transform2D</code> | Extra affine transform applied after the origin offset and before scale, flips, rotation and position, such as a skew for a leaning shadow. Identity by default. |
| [engine::SpriteInit::field::origin](#api-engine-3a-3aSpriteInit-3a-3afield-3a-3aorigin) | <code>origin: engine::Vec2</code> | Sets the local pivot subtracted from geometry before scale/rotation. This changes rotation/scaling behavior without moving source pixels. |
| [engine::SpriteInit::field::position](#api-engine-3a-3aSpriteInit-3a-3afield-3a-3aposition) | <code>position: engine::Vec2</code> | Places the item in logical layer coordinates before the layer transform. The value is not a physical window-pixel location. |
| [engine::SpriteInit::field::rotation](#api-engine-3a-3aSpriteInit-3a-3afield-3a-3arotation) | <code>rotation: f32</code> | Sets local rotation in radians in the engine’s y-down coordinate system. The origin is the pivot before rotation and translation. |
| [engine::SpriteInit::field::scale](#api-engine-3a-3aSpriteInit-3a-3afield-3a-3ascale) | <code>scale: engine::Vec2</code> | Sets independent local x/y scale factors. The origin is subtracted before scaling; negative scale is valid transform math. |
| [engine::SpriteInit::field::visible](#api-engine-3a-3aSpriteInit-3a-3afield-3a-3avisible) | <code>visible: bool</code> | Whether the item draws. A hidden item keeps its place in the draw order and costs nothing to draw; showing it draws it there again. |
| [engine::SpriteInit::field::z](#api-engine-3a-3aSpriteInit-3a-3afield-3a-3az) | <code>z: i32</code> | Chooses item depth within its layer. Ordering uses layer priority first, then z and insertion order; changing z can require rebuilding render order. |
| [engine::SpriteInit::flip_h](#api-engine-3a-3aSpriteInit-3a-3aflip-5fh) | <code>fn flip_h(self, flip_h: bool) -&gt; Self</code> | Mirrors sprite geometry horizontally in local space. Use this direct facing flag instead of coupling facing state to scale signs. The builder returns the updated initialization value for chaining. |
| [engine::SpriteInit::flip_v](#api-engine-3a-3aSpriteInit-3a-3aflip-5fv) | <code>fn flip_v(self, flip_v: bool) -&gt; Self</code> | Mirrors sprite geometry vertically in local space. Other transform and source settings remain independent. The builder returns the updated initialization value for chaining. |
| [engine::SpriteInit::local_transform](#api-engine-3a-3aSpriteInit-3a-3alocal-5ftransform) | <code>fn local_transform(self, transform: engine::Transform2D) -&gt; Self</code> | An extra transform applied to the item's local coordinates after the origin offset and before scale, flips, rotation, and position: for example `Transform2D::skew` for a leaning shadow, or a first scale and flip stage under the item's own. Identity by default. |
| [engine::SpriteInit::new](#api-engine-3a-3aSpriteInit-3a-3anew) | <code>fn new(layer: engine::LayerId) -&gt; Self</code> | Starts complete sprite initialization with its owning layer and standard transform/draw defaults. The texture source is supplied separately to create_sprite. |
| [engine::SpriteInit::origin](#api-engine-3a-3aSpriteInit-3a-3aorigin) | <code>fn origin(self, origin: engine::Vec2) -&gt; Self</code> | Sets the local pivot subtracted from geometry before scale/rotation. This changes rotation/scaling behavior without moving source pixels. The builder returns the updated initialization value for chaining. |
| [engine::SpriteInit::position](#api-engine-3a-3aSpriteInit-3a-3aposition) | <code>fn position(self, position: engine::Vec2) -&gt; Self</code> | Places the item in logical layer coordinates before the layer transform. The value is not a physical window-pixel location. The builder returns the updated initialization value for chaining. |
| [engine::SpriteInit::rotation](#api-engine-3a-3aSpriteInit-3a-3arotation) | <code>fn rotation(self, radians: f32) -&gt; Self</code> | Sets local rotation in radians in the engine’s y-down coordinate system. The origin is the pivot before rotation and translation. The builder returns the updated initialization value for chaining. |
| [engine::SpriteInit::scale](#api-engine-3a-3aSpriteInit-3a-3ascale) | <code>fn scale(self, scale: engine::Vec2) -&gt; Self</code> | Sets independent local x/y scale factors. The origin is subtracted before scaling; negative scale is valid transform math. The builder returns the updated initialization value for chaining. |
| [engine::SpriteInit::scale_uniform](#api-engine-3a-3aSpriteInit-3a-3ascale-5funiform) | <code>fn scale_uniform(self, scale: f32) -&gt; Self</code> | Sets the same local scale factor on both axes while preserving the other transform components. The builder returns the updated initialization value for chaining. |
| [engine::SpriteInit::visible](#api-engine-3a-3aSpriteInit-3a-3avisible) | <code>fn visible(self, visible: bool) -&gt; Self</code> | Shows or hides the item. A hidden item draws nothing and costs nothing to draw, keeps its place in the draw order, and draws there again when shown; prewarm its source if it must appear without a frame's delay. Defaults to true. The builder returns the updated initialization value for chaining. |
| [engine::SpriteInit::z](#api-engine-3a-3aSpriteInit-3a-3az) | <code>fn z(self, z: i32) -&gt; Self</code> | Chooses item depth within its layer. Ordering uses layer priority first, then z and insertion order; changing z can require rebuilding render order. The builder returns the updated initialization value for chaining. |

<a id="api-engine-3a-3aSpriteInit-3a-3ablend"></a>

#### `engine::SpriteInit::blend`

```rust
fn blend(self, blend: engine::BlendMode) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteInit
```

Chooses source/destination pixel composition. Blend compatibility can split adjacent batches; retained item ordering is preserved. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L125)

<a id="api-engine-3a-3aSpriteInit-3a-3aclear-5fclip"></a>

#### `engine::SpriteInit::clear_clip`

```rust
fn clear_clip(self) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteInit
```

Removes this item’s clip. A layer-level clip still applies if configured. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L140)

<a id="api-engine-3a-3aSpriteInit-3a-3aclear-5fcolor-5ftransform"></a>

#### `engine::SpriteInit::clear_color_transform`

```rust
fn clear_color_transform(self) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteInit
```

Restores identity color-transform behavior while retaining ordinary color modulation and other draw settings. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L120)

<a id="api-engine-3a-3aSpriteInit-3a-3aclip"></a>

#### `engine::SpriteInit::clip`

```rust
fn clip(self, clip: engine::ItemClip) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteInit
```

Assigns an item-local or logical screen-space clipping rectangle. It combines with layer clipping during final scissor resolution. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L130)

<a id="api-engine-3a-3aSpriteInit-3a-3acolor-5fmod"></a>

#### `engine::SpriteInit::color_mod`

```rust
fn color_mod(self, color_mod: engine::Color) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteInit
```

Applies straight-alpha per-item multiplication to sampled color. White preserves original colors; alpha changes opacity before blending. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L110)

<a id="api-engine-3a-3aSpriteInit-3a-3acolor-5ftransform"></a>

#### `engine::SpriteInit::color_transform`

```rust
fn color_transform(self, color_transform: engine::ColorTransform) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteInit
```

Applies desaturation, additive RGB and inversion in the renderer’s defined order. It changes draw state rather than mutating the source image. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L115)

<a id="api-engine-3a-3aSpriteInit-3a-3afield-3a-3ablend"></a>

#### `engine::SpriteInit::field::blend`

```rust
blend: engine::BlendMode
```

Chooses source/destination pixel composition. Blend compatibility can split adjacent batches; retained item ordering is preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L34)

<a id="api-engine-3a-3aSpriteInit-3a-3afield-3a-3aclip"></a>

#### `engine::SpriteInit::field::clip`

```rust
clip: core::option::Option<engine::ItemClip>
```

Optional item-local or screen-space clip. None disables only the item clip, not a layer clip.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L35)

<a id="api-engine-3a-3aSpriteInit-3a-3afield-3a-3acolor-5fmod"></a>

#### `engine::SpriteInit::field::color_mod`

```rust
color_mod: engine::Color
```

Applies straight-alpha per-item multiplication to sampled color. White preserves original colors; alpha changes opacity before blending.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L32)

<a id="api-engine-3a-3aSpriteInit-3a-3afield-3a-3acolor-5ftransform"></a>

#### `engine::SpriteInit::field::color_transform`

```rust
color_transform: engine::ColorTransform
```

Per-item color-transform data. Identity leaves sampled RGB unchanged apart from ordinary modulation.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L33)

<a id="api-engine-3a-3aSpriteInit-3a-3afield-3a-3aflip-5fh"></a>

#### `engine::SpriteInit::field::flip_h`

```rust
flip_h: bool
```

Mirrors sprite geometry horizontally in local space. Use this direct facing flag instead of coupling facing state to scale signs.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L30)

<a id="api-engine-3a-3aSpriteInit-3a-3afield-3a-3aflip-5fv"></a>

#### `engine::SpriteInit::field::flip_v`

```rust
flip_v: bool
```

Mirrors sprite geometry vertically in local space. Other transform and source settings remain independent.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L31)

<a id="api-engine-3a-3aSpriteInit-3a-3afield-3a-3alayer"></a>

#### `engine::SpriteInit::field::layer`

```rust
layer: engine::LayerId
```

The LayerId owning this item. Creation validates that it belongs to the current renderer.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L23)

<a id="api-engine-3a-3aSpriteInit-3a-3afield-3a-3alocal-5ftransform"></a>

#### `engine::SpriteInit::field::local_transform`

```rust
local_transform: engine::Transform2D
```

Extra affine transform applied after the origin offset and before scale, flips, rotation and position, such as a skew for a leaning shadow. Identity by default.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L29)

<a id="api-engine-3a-3aSpriteInit-3a-3afield-3a-3aorigin"></a>

#### `engine::SpriteInit::field::origin`

```rust
origin: engine::Vec2
```

Sets the local pivot subtracted from geometry before scale/rotation. This changes rotation/scaling behavior without moving source pixels.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L28)

<a id="api-engine-3a-3aSpriteInit-3a-3afield-3a-3aposition"></a>

#### `engine::SpriteInit::field::position`

```rust
position: engine::Vec2
```

Places the item in logical layer coordinates before the layer transform. The value is not a physical window-pixel location.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L25)

<a id="api-engine-3a-3aSpriteInit-3a-3afield-3a-3arotation"></a>

#### `engine::SpriteInit::field::rotation`

```rust
rotation: f32
```

Sets local rotation in radians in the engine’s y-down coordinate system. The origin is the pivot before rotation and translation.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L27)

<a id="api-engine-3a-3aSpriteInit-3a-3afield-3a-3ascale"></a>

#### `engine::SpriteInit::field::scale`

```rust
scale: engine::Vec2
```

Sets independent local x/y scale factors. The origin is subtracted before scaling; negative scale is valid transform math.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L26)

<a id="api-engine-3a-3aSpriteInit-3a-3afield-3a-3avisible"></a>

#### `engine::SpriteInit::field::visible`

```rust
visible: bool
```

Whether the item draws. A hidden item keeps its place in the draw
order and costs nothing to draw; showing it draws it there again.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L38)

<a id="api-engine-3a-3aSpriteInit-3a-3afield-3a-3az"></a>

#### `engine::SpriteInit::field::z`

```rust
z: i32
```

Chooses item depth within its layer. Ordering uses layer priority first, then z and insertion order; changing z can require rebuilding render order.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L24)

<a id="api-engine-3a-3aSpriteInit-3a-3aflip-5fh"></a>

#### `engine::SpriteInit::flip_h`

```rust
fn flip_h(self, flip_h: bool) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteInit
```

Mirrors sprite geometry horizontally in local space. Use this direct facing flag instead of coupling facing state to scale signs. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L100)

<a id="api-engine-3a-3aSpriteInit-3a-3aflip-5fv"></a>

#### `engine::SpriteInit::flip_v`

```rust
fn flip_v(self, flip_v: bool) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteInit
```

Mirrors sprite geometry vertically in local space. Other transform and source settings remain independent. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L105)

<a id="api-engine-3a-3aSpriteInit-3a-3alocal-5ftransform"></a>

#### `engine::SpriteInit::local_transform`

```rust
fn local_transform(self, transform: engine::Transform2D) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteInit
```

An extra transform applied to the item's local coordinates after the
origin offset and before scale, flips, rotation, and position: for
example `Transform2D::skew` for a leaning shadow, or a first scale and
flip stage under the item's own. Identity by default.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L95)

<a id="api-engine-3a-3aSpriteInit-3a-3anew"></a>

#### `engine::SpriteInit::new`

```rust
fn new(layer: engine::LayerId) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteInit
```

Starts complete sprite initialization with its owning layer and standard transform/draw defaults. The texture source is supplied separately to create_sprite.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L42)

<a id="api-engine-3a-3aSpriteInit-3a-3aorigin"></a>

#### `engine::SpriteInit::origin`

```rust
fn origin(self, origin: engine::Vec2) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteInit
```

Sets the local pivot subtracted from geometry before scale/rotation. This changes rotation/scaling behavior without moving source pixels. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L86)

<a id="api-engine-3a-3aSpriteInit-3a-3aposition"></a>

#### `engine::SpriteInit::position`

```rust
fn position(self, position: engine::Vec2) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteInit
```

Places the item in logical layer coordinates before the layer transform. The value is not a physical window-pixel location. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L66)

<a id="api-engine-3a-3aSpriteInit-3a-3arotation"></a>

#### `engine::SpriteInit::rotation`

```rust
fn rotation(self, radians: f32) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteInit
```

Sets local rotation in radians in the engine’s y-down coordinate system. The origin is the pivot before rotation and translation. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L81)

<a id="api-engine-3a-3aSpriteInit-3a-3ascale"></a>

#### `engine::SpriteInit::scale`

```rust
fn scale(self, scale: engine::Vec2) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteInit
```

Sets independent local x/y scale factors. The origin is subtracted before scaling; negative scale is valid transform math. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L71)

<a id="api-engine-3a-3aSpriteInit-3a-3ascale-5funiform"></a>

#### `engine::SpriteInit::scale_uniform`

```rust
fn scale_uniform(self, scale: f32) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteInit
```

Sets the same local scale factor on both axes while preserving the other transform components. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L76)

<a id="api-engine-3a-3aSpriteInit-3a-3avisible"></a>

#### `engine::SpriteInit::visible`

```rust
fn visible(self, visible: bool) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteInit
```

Shows or hides the item. A hidden item draws nothing and costs nothing to draw, keeps its place in the draw order, and draws there again when shown; prewarm its source if it must appear without a frame's delay. Defaults to true. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L135)

<a id="api-engine-3a-3aSpriteInit-3a-3az"></a>

#### `engine::SpriteInit::z`

```rust
fn z(self, z: i32) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteInit
```

Chooses item depth within its layer. Ordering uses layer priority first, then z and insertion order; changing z can require rebuilding render order. The builder returns the updated initialization value for chaining.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L61)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::SpriteInit
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::SpriteInit
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::SpriteInit
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::SpriteInit
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::SpriteInit
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::SpriteInit
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::SpriteInit
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::SpriteInit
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

Related types: [Renderer](@/reference/renderer.md), [LayerId](@/reference/layer-id.md), [ItemId](@/reference/item-id.md), [SpriteMutation](@/reference/sprite-mutation.md).

[Move a sprite](@/tutorials/move-a-sprite.md) builds retained items step by step. [Layers and transforms](@/concepts/layers-transforms.md) explains ordering and cameras.
