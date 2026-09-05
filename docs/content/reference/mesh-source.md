+++
title = "MeshSource"
[extra]
generated_by = "docs-generator"
+++

`MeshSource` selects an image, atlas region or palette variant for retained triangles. It parallels SpriteSource so resource lifetime and palette sharing stay consistent across quad and mesh drawing.

Atlas-region meshes use region-relative UVs within zero to one and cannot repeat-wrap. Complete image and palette sources can use the supported wrap modes. Source changes are validated with the retained geometry and wrap state before mutation commits.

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

<a id="api-engine-3a-3aMeshSource"></a>

## API: `engine::MeshSource`

```rust
enum MeshSource
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L87)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::MeshSource::AtlasRegion](#api-engine-3a-3aMeshSource-3a-3aAtlasRegion) | <code>AtlasRegion(engine::AtlasRegion)</code> | Uses a region of a shared atlas image. The region must resolve successfully; meshes additionally require bounded region-relative UVs and cannot repeat. |
| [engine::MeshSource::AtlasRegion::field::0](#api-engine-3a-3aMeshSource-3a-3aAtlasRegion-3a-3afield-3a-3a0) | <code>0: engine::AtlasRegion</code> | The owner-scoped atlas region selecting source pixels. It shares the atlas image and must pass region readiness/bounds checks. |
| [engine::MeshSource::Image](#api-engine-3a-3aMeshSource-3a-3aImage) | <code>Image(engine::Image)</code> | Uses the complete renderer-owned image. Pending images contribute no visible primitive until installation succeeds. |
| [engine::MeshSource::Image::field::0](#api-engine-3a-3aMeshSource-3a-3aImage-3a-3afield-3a-3a0) | <code>0: engine::Image</code> | The owner-scoped image used as the complete texture source. A pending resource may be retained before it becomes drawable. |
| [engine::MeshSource::PaletteVariant](#api-engine-3a-3aMeshSource-3a-3aPaletteVariant) | <code>PaletteVariant(engine::PaletteVariant)</code> | Uses CPU-converted indexed content with a selected palette/mask. Aliases share the variant's updates and owner lifetime. |
| [engine::MeshSource::PaletteVariant::field::0](#api-engine-3a-3aMeshSource-3a-3aPaletteVariant-3a-3afield-3a-3a0) | <code>0: engine::PaletteVariant</code> | The converted palette variant shared by this item. Explicit variant updates affect every item holding an alias. |

<a id="api-engine-3a-3aMeshSource-3a-3aAtlasRegion"></a>

#### `engine::MeshSource::AtlasRegion`

```rust
AtlasRegion(engine::AtlasRegion)
```

Uses a region of a shared atlas image. The region must resolve successfully; meshes additionally require bounded region-relative UVs and cannot repeat.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L89)

<a id="api-engine-3a-3aMeshSource-3a-3aAtlasRegion-3a-3afield-3a-3a0"></a>

#### `engine::MeshSource::AtlasRegion::field::0`

```rust
0: engine::AtlasRegion
```

The owner-scoped atlas region selecting source pixels. It shares the atlas image and must pass region readiness/bounds checks.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L89)

<a id="api-engine-3a-3aMeshSource-3a-3aImage"></a>

#### `engine::MeshSource::Image`

```rust
Image(engine::Image)
```

Uses the complete renderer-owned image. Pending images contribute no visible primitive until installation succeeds.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L88)

<a id="api-engine-3a-3aMeshSource-3a-3aImage-3a-3afield-3a-3a0"></a>

#### `engine::MeshSource::Image::field::0`

```rust
0: engine::Image
```

The owner-scoped image used as the complete texture source. A pending resource may be retained before it becomes drawable.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L88)

<a id="api-engine-3a-3aMeshSource-3a-3aPaletteVariant"></a>

#### `engine::MeshSource::PaletteVariant`

```rust
PaletteVariant(engine::PaletteVariant)
```

Uses CPU-converted indexed content with a selected palette/mask. Aliases share the variant's updates and owner lifetime.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L90)

<a id="api-engine-3a-3aMeshSource-3a-3aPaletteVariant-3a-3afield-3a-3a0"></a>

#### `engine::MeshSource::PaletteVariant::field::0`

```rust
0: engine::PaletteVariant
```

The converted palette variant shared by this item. Explicit variant updates affect every item holding an alias.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L90)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::MeshSource
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::MeshSource
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::MeshSource
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::MeshSource
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::MeshSource
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::MeshSource
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::MeshSource
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::MeshSource
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::MeshSource
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::MeshSource
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::MeshSource
```

```rust
impl<Q, K> equivalent::Equivalent<K> for engine::MeshSource where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::MeshSource where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::MeshSource where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::MeshSource where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::MeshSource where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::MeshSource where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::MeshSource where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::MeshSource where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::MeshSource
```

</details>



## Continue

Related types: [MeshGeometry](/reference/mesh-geometry/), [MeshInit](/reference/mesh-init/), [MeshMutation](/reference/mesh-mutation/), [Transform2D](/reference/transform2-d/).

[Meshes](/concepts/meshes/) connects geometry, UVs and retained sources. [Layers and transforms](/concepts/layers-transforms/) explains coordinate composition.
