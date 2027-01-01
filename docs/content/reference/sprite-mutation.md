+++
title = "SpriteMutation"
[extra]
generated_by = "docs-generator"
+++

`SpriteMutation` is a partial update to an existing retained sprite. Only requested properties change, so a movement update cannot accidentally reset its source, color, origin or clip. The empty mutation is a no-op.

Use explicit clear operations to remove clips or color transforms. For animation replace source; for facing use flip_h/flip_v. Apply the mutation through Renderer::update_sprite to an ItemId created as a sprite.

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

<a id="api-engine-3a-3aSpriteMutation"></a>

## API: `engine::SpriteMutation`

```rust
struct SpriteMutation
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L147)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::SpriteMutation::blend](#api-engine-3a-3aSpriteMutation-3a-3ablend) | <code>fn blend(self, blend: engine::BlendMode) -&gt; Self</code> | Chooses source/destination pixel composition. Blend compatibility can split adjacent batches; retained item ordering is preserved. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::SpriteMutation::clear_clip](#api-engine-3a-3aSpriteMutation-3a-3aclear-5fclip) | <code>fn clear_clip(self) -&gt; Self</code> | Removes this item’s clip. A layer-level clip still applies if configured. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::SpriteMutation::clear_color_transform](#api-engine-3a-3aSpriteMutation-3a-3aclear-5fcolor-5ftransform) | <code>fn clear_color_transform(self) -&gt; Self</code> | Restores identity color-transform behavior while retaining ordinary color modulation and other draw settings. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::SpriteMutation::clip](#api-engine-3a-3aSpriteMutation-3a-3aclip) | <code>fn clip(self, clip: engine::ItemClip) -&gt; Self</code> | Assigns an item-local or logical screen-space clipping rectangle. It combines with layer clipping during final scissor resolution. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::SpriteMutation::color_mod](#api-engine-3a-3aSpriteMutation-3a-3acolor-5fmod) | <code>fn color_mod(self, color: engine::Color) -&gt; Self</code> | Applies straight-alpha per-item multiplication to sampled color. White preserves original colors; alpha changes opacity before blending. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::SpriteMutation::color_transform](#api-engine-3a-3aSpriteMutation-3a-3acolor-5ftransform) | <code>fn color_transform(self, color_transform: engine::ColorTransform) -&gt; Self</code> | Applies desaturation, additive RGB and inversion in the renderer’s defined order. It changes draw state rather than mutating the source image. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::SpriteMutation::flip_h](#api-engine-3a-3aSpriteMutation-3a-3aflip-5fh) | <code>fn flip_h(self, flip_h: bool) -&gt; Self</code> | Mirrors sprite geometry horizontally in local space. Use this direct facing flag instead of coupling facing state to scale signs. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::SpriteMutation::flip_v](#api-engine-3a-3aSpriteMutation-3a-3aflip-5fv) | <code>fn flip_v(self, flip_v: bool) -&gt; Self</code> | Mirrors sprite geometry vertically in local space. Other transform and source settings remain independent. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::SpriteMutation::local_transform](#api-engine-3a-3aSpriteMutation-3a-3alocal-5ftransform) | <code>fn local_transform(self, transform: engine::Transform2D) -&gt; Self</code> | An extra transform applied to the item's local coordinates after the origin offset and before scale, flips, rotation, and position: for example `Transform2D::skew` for a leaning shadow, or a first scale and flip stage under the item's own. Identity by default. |
| [engine::SpriteMutation::new](#api-engine-3a-3aSpriteMutation-3a-3anew) | <code>fn new() -&gt; Self</code> | Creates an empty partial update; applying it leaves the retained item unchanged. |
| [engine::SpriteMutation::origin](#api-engine-3a-3aSpriteMutation-3a-3aorigin) | <code>fn origin(self, origin: engine::Vec2) -&gt; Self</code> | Sets the local pivot subtracted from geometry before scale/rotation. This changes rotation/scaling behavior without moving source pixels. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::SpriteMutation::position](#api-engine-3a-3aSpriteMutation-3a-3aposition) | <code>fn position(self, position: engine::Vec2) -&gt; Self</code> | Places the item in logical layer coordinates before the layer transform. The value is not a physical window-pixel location. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::SpriteMutation::rotation](#api-engine-3a-3aSpriteMutation-3a-3arotation) | <code>fn rotation(self, radians: f32) -&gt; Self</code> | Sets local rotation in radians in the engine’s y-down coordinate system. The origin is the pivot before rotation and translation. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::SpriteMutation::scale](#api-engine-3a-3aSpriteMutation-3a-3ascale) | <code>fn scale(self, scale: engine::Vec2) -&gt; Self</code> | Sets independent local x/y scale factors. The origin is subtracted before scaling; negative scale is valid transform math. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::SpriteMutation::scale_uniform](#api-engine-3a-3aSpriteMutation-3a-3ascale-5funiform) | <code>fn scale_uniform(self, scale: f32) -&gt; Self</code> | Sets the same local scale factor on both axes while preserving the other transform components. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::SpriteMutation::source](#api-engine-3a-3aSpriteMutation-3a-3asource) | <code>fn source(self, source: engine::SpriteSource) -&gt; Self</code> | Replaces the texture resource while retaining the item ID and unmentioned state. The owner validates liveness and source-specific restrictions before applying the patch. |
| [engine::SpriteMutation::visible](#api-engine-3a-3aSpriteMutation-3a-3avisible) | <code>fn visible(self, visible: bool) -&gt; Self</code> | Shows or hides the item without destroying it, so pooled items can be reused; the item keeps its place in the draw order. An item draws only while it and its layer are visible. Only this selected patch property changes; unmentioned fields are preserved. |
| [engine::SpriteMutation::z](#api-engine-3a-3aSpriteMutation-3a-3az) | <code>fn z(self, z: i32) -&gt; Self</code> | Chooses item depth within its layer. Ordering uses layer priority first, then z and insertion order; changing z can require rebuilding render order. Only this selected patch property changes; unmentioned fields are preserved. |

<a id="api-engine-3a-3aSpriteMutation-3a-3ablend"></a>

#### `engine::SpriteMutation::blend`

```rust
fn blend(self, blend: engine::BlendMode) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteMutation
```

Chooses source/destination pixel composition. Blend compatibility can split adjacent batches; retained item ordering is preserved. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L238)

<a id="api-engine-3a-3aSpriteMutation-3a-3aclear-5fclip"></a>

#### `engine::SpriteMutation::clear_clip`

```rust
fn clear_clip(self) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteMutation
```

Removes this item’s clip. A layer-level clip still applies if configured. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L253)

<a id="api-engine-3a-3aSpriteMutation-3a-3aclear-5fcolor-5ftransform"></a>

#### `engine::SpriteMutation::clear_color_transform`

```rust
fn clear_color_transform(self) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteMutation
```

Restores identity color-transform behavior while retaining ordinary color modulation and other draw settings. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L233)

<a id="api-engine-3a-3aSpriteMutation-3a-3aclip"></a>

#### `engine::SpriteMutation::clip`

```rust
fn clip(self, clip: engine::ItemClip) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteMutation
```

Assigns an item-local or logical screen-space clipping rectangle. It combines with layer clipping during final scissor resolution. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L243)

<a id="api-engine-3a-3aSpriteMutation-3a-3acolor-5fmod"></a>

#### `engine::SpriteMutation::color_mod`

```rust
fn color_mod(self, color: engine::Color) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteMutation
```

Applies straight-alpha per-item multiplication to sampled color. White preserves original colors; alpha changes opacity before blending. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L223)

<a id="api-engine-3a-3aSpriteMutation-3a-3acolor-5ftransform"></a>

#### `engine::SpriteMutation::color_transform`

```rust
fn color_transform(self, color_transform: engine::ColorTransform) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteMutation
```

Applies desaturation, additive RGB and inversion in the renderer’s defined order. It changes draw state rather than mutating the source image. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L228)

<a id="api-engine-3a-3aSpriteMutation-3a-3aflip-5fh"></a>

#### `engine::SpriteMutation::flip_h`

```rust
fn flip_h(self, flip_h: bool) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteMutation
```

Mirrors sprite geometry horizontally in local space. Use this direct facing flag instead of coupling facing state to scale signs. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L213)

<a id="api-engine-3a-3aSpriteMutation-3a-3aflip-5fv"></a>

#### `engine::SpriteMutation::flip_v`

```rust
fn flip_v(self, flip_v: bool) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteMutation
```

Mirrors sprite geometry vertically in local space. Other transform and source settings remain independent. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L218)

<a id="api-engine-3a-3aSpriteMutation-3a-3alocal-5ftransform"></a>

#### `engine::SpriteMutation::local_transform`

```rust
fn local_transform(self, transform: engine::Transform2D) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteMutation
```

An extra transform applied to the item's local coordinates after the
origin offset and before scale, flips, rotation, and position: for
example `Transform2D::skew` for a leaning shadow, or a first scale and
flip stage under the item's own. Identity by default.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L208)

<a id="api-engine-3a-3aSpriteMutation-3a-3anew"></a>

#### `engine::SpriteMutation::new`

```rust
fn new() -> Self
```

Implementation bounds:

```rust
impl engine::SpriteMutation
```

Creates an empty partial update; applying it leaves the retained item unchanged.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L165)

<a id="api-engine-3a-3aSpriteMutation-3a-3aorigin"></a>

#### `engine::SpriteMutation::origin`

```rust
fn origin(self, origin: engine::Vec2) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteMutation
```

Sets the local pivot subtracted from geometry before scale/rotation. This changes rotation/scaling behavior without moving source pixels. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L199)

<a id="api-engine-3a-3aSpriteMutation-3a-3aposition"></a>

#### `engine::SpriteMutation::position`

```rust
fn position(self, position: engine::Vec2) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteMutation
```

Places the item in logical layer coordinates before the layer transform. The value is not a physical window-pixel location. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L179)

<a id="api-engine-3a-3aSpriteMutation-3a-3arotation"></a>

#### `engine::SpriteMutation::rotation`

```rust
fn rotation(self, radians: f32) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteMutation
```

Sets local rotation in radians in the engine’s y-down coordinate system. The origin is the pivot before rotation and translation. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L194)

<a id="api-engine-3a-3aSpriteMutation-3a-3ascale"></a>

#### `engine::SpriteMutation::scale`

```rust
fn scale(self, scale: engine::Vec2) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteMutation
```

Sets independent local x/y scale factors. The origin is subtracted before scaling; negative scale is valid transform math. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L189)

<a id="api-engine-3a-3aSpriteMutation-3a-3ascale-5funiform"></a>

#### `engine::SpriteMutation::scale_uniform`

```rust
fn scale_uniform(self, scale: f32) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteMutation
```

Sets the same local scale factor on both axes while preserving the other transform components. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L184)

<a id="api-engine-3a-3aSpriteMutation-3a-3asource"></a>

#### `engine::SpriteMutation::source`

```rust
fn source(self, source: engine::SpriteSource) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteMutation
```

Replaces the texture resource while retaining the item ID and unmentioned state. The owner validates liveness and source-specific restrictions before applying the patch.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L169)

<a id="api-engine-3a-3aSpriteMutation-3a-3avisible"></a>

#### `engine::SpriteMutation::visible`

```rust
fn visible(self, visible: bool) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteMutation
```

Shows or hides the item without destroying it, so pooled items can be reused; the item keeps its place in the draw order. An item draws only while it and its layer are visible. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L248)

<a id="api-engine-3a-3aSpriteMutation-3a-3az"></a>

#### `engine::SpriteMutation::z`

```rust
fn z(self, z: i32) -> Self
```

Implementation bounds:

```rust
impl engine::SpriteMutation
```

Chooses item depth within its layer. Ordering uses layer priority first, then z and insertion order; changing z can require rebuilding render order. Only this selected patch property changes; unmentioned fields are preserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L174)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::SpriteMutation
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::SpriteMutation
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::SpriteMutation
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::SpriteMutation
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::SpriteMutation
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::SpriteMutation
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::SpriteMutation
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::SpriteMutation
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

Related types: [Renderer](@/reference/renderer.md), [LayerId](@/reference/layer-id.md), [ItemId](@/reference/item-id.md), [SpriteInit](@/reference/sprite-init.md).

[Move a character](@/tutorials/move-a-sprite.md) builds retained items step by step. [Layers and transforms](@/concepts/layers-transforms.md) explains ordering and cameras.
