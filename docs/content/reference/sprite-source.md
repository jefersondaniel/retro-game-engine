+++
title = "SpriteSource"
[extra]
generated_by = "docs-generator"
+++

`SpriteSource` chooses the resource supplying a sprite's textured quad: a complete image, an atlas region or a palette variant. All variants share the same item transform, ordering, clipping and color APIs.

Switching source is the basic mechanism for frame animation and palette swaps. It does not recreate the retained item or change its ID. A pending or failed resource draws nothing until it is renderable; source handles remain owned by their resource owners.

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

<a id="api-engine-3a-3aSpriteSource"></a>

## API: `engine::SpriteSource`

```rust
enum SpriteSource
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L15)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::SpriteSource::Image](#api-engine-3a-3aSpriteSource-3a-3aImage) | <code>Image(engine::Image)</code> | Uses the complete renderer-owned image. Pending images contribute no visible primitive until installation succeeds. |
| [engine::SpriteSource::Image::field::0](#api-engine-3a-3aSpriteSource-3a-3aImage-3a-3afield-3a-3a0) | <code>0: engine::Image</code> | The owner-scoped image used as the complete texture source. A pending resource may be retained before it becomes drawable. |
| [engine::SpriteSource::PaletteVariant](#api-engine-3a-3aSpriteSource-3a-3aPaletteVariant) | <code>PaletteVariant(engine::PaletteVariant)</code> | Draws indexed content through a selected palette/mask, looked up on the GPU. Aliases share the variant's updates and owner lifetime. |
| [engine::SpriteSource::PaletteVariant::field::0](#api-engine-3a-3aSpriteSource-3a-3aPaletteVariant-3a-3afield-3a-3a0) | <code>0: engine::PaletteVariant</code> | The palette variant shared by this item. Explicit variant updates affect every item holding an alias. |
| [engine::SpriteSource::SpriteRegion](#api-engine-3a-3aSpriteSource-3a-3aSpriteRegion) | <code>SpriteRegion(engine::SpriteRegion)</code> | Uses a region of a sprite sheet's image. The region must resolve successfully; meshes additionally require bounded region-relative UVs and cannot repeat. |
| [engine::SpriteSource::SpriteRegion::field::0](#api-engine-3a-3aSpriteSource-3a-3aSpriteRegion-3a-3afield-3a-3a0) | <code>0: engine::SpriteRegion</code> | The owner-scoped sprite region selecting source pixels. It shares the sheet's image and must pass region readiness/bounds checks. |

<a id="api-engine-3a-3aSpriteSource-3a-3aImage"></a>

#### `engine::SpriteSource::Image`

```rust
Image(engine::Image)
```

Uses the complete renderer-owned image. Pending images contribute no visible primitive until installation succeeds.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L16)

<a id="api-engine-3a-3aSpriteSource-3a-3aImage-3a-3afield-3a-3a0"></a>

#### `engine::SpriteSource::Image::field::0`

```rust
0: engine::Image
```

The owner-scoped image used as the complete texture source. A pending resource may be retained before it becomes drawable.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L16)

<a id="api-engine-3a-3aSpriteSource-3a-3aPaletteVariant"></a>

#### `engine::SpriteSource::PaletteVariant`

```rust
PaletteVariant(engine::PaletteVariant)
```

Draws indexed content through a selected palette/mask, looked up on the GPU. Aliases share the variant's updates and owner lifetime.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L18)

<a id="api-engine-3a-3aSpriteSource-3a-3aPaletteVariant-3a-3afield-3a-3a0"></a>

#### `engine::SpriteSource::PaletteVariant::field::0`

```rust
0: engine::PaletteVariant
```

The palette variant shared by this item. Explicit variant updates affect every item holding an alias.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L18)

<a id="api-engine-3a-3aSpriteSource-3a-3aSpriteRegion"></a>

#### `engine::SpriteSource::SpriteRegion`

```rust
SpriteRegion(engine::SpriteRegion)
```

Uses a region of a sprite sheet's image. The region must resolve successfully; meshes additionally require bounded region-relative UVs and cannot repeat.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L17)

<a id="api-engine-3a-3aSpriteSource-3a-3aSpriteRegion-3a-3afield-3a-3a0"></a>

#### `engine::SpriteSource::SpriteRegion::field::0`

```rust
0: engine::SpriteRegion
```

The owner-scoped sprite region selecting source pixels. It shares the sheet's image and must pass region readiness/bounds checks.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite.rs#L17)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::SpriteSource
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::SpriteSource
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::SpriteSource
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::SpriteSource
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::SpriteSource
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::SpriteSource
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::SpriteSource
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::SpriteSource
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

Related types: [Image](@/reference/image.md), [SpriteRegion](@/reference/sprite-region.md), [PaletteVariant](@/reference/palette-variant.md), [SpriteInit](@/reference/sprite-init.md).

[Move a character](@/tutorials/move-a-sprite.md) builds retained items step by step. [Layers and transforms](@/concepts/layers-transforms.md) explains ordering and cameras.
