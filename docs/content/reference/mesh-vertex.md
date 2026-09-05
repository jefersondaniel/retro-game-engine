+++
title = "MeshVertex"
[extra]
generated_by = "docs-generator"
+++

`MeshVertex` supplies one local position, texture coordinate and color for an indexed triangle. Geometry can share a vertex between triangles, while per-vertex colors provide tint gradients without separate material objects.

Position is transformed by the mesh and then its layer. UVs use the mesh source's normalized texture space, including region-relative coordinates for atlas sources. Finite position/UV and index validation occurs when constructing MeshGeometry.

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

<a id="api-engine-3a-3aMeshVertex"></a>

## API: `engine::MeshVertex`

```rust
struct MeshVertex
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L19)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::MeshVertex::field::color](#api-engine-3a-3aMeshVertex-3a-3afield-3a-3acolor) | <code>color: engine::Color</code> | Per-vertex straight-alpha color modulation, combined with the mesh's item-wide modulation. White preserves the sampled texture color. |
| [engine::MeshVertex::field::position](#api-engine-3a-3aMeshVertex-3a-3afield-3a-3aposition) | <code>position: engine::Vec2</code> | Vertex position in mesh-local logical units, transformed by the mesh and then its layer. Values must be finite. |
| [engine::MeshVertex::field::uv](#api-engine-3a-3aMeshVertex-3a-3afield-3a-3auv) | <code>uv: engine::Vec2</code> | Normalized texture coordinate. Atlas sources require coordinates in zero through one; complete textures can use repeated sampling where configured. |

<a id="api-engine-3a-3aMeshVertex-3a-3afield-3a-3acolor"></a>

#### `engine::MeshVertex::field::color`

```rust
color: engine::Color
```

Per-vertex straight-alpha color modulation, combined with the mesh's item-wide modulation. White preserves the sampled texture color.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L22)

<a id="api-engine-3a-3aMeshVertex-3a-3afield-3a-3aposition"></a>

#### `engine::MeshVertex::field::position`

```rust
position: engine::Vec2
```

Vertex position in mesh-local logical units, transformed by the mesh and then its layer. Values must be finite.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L20)

<a id="api-engine-3a-3aMeshVertex-3a-3afield-3a-3auv"></a>

#### `engine::MeshVertex::field::uv`

```rust
uv: engine::Vec2
```

Normalized texture coordinate. Atlas sources require coordinates in zero through one; complete textures can use repeated sampling where configured.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L21)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::MeshVertex
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::MeshVertex
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::MeshVertex
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::MeshVertex
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::MeshVertex
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::MeshVertex
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::MeshVertex
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::MeshVertex
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::MeshVertex
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::MeshVertex where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::MeshVertex where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::MeshVertex where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::MeshVertex where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::MeshVertex where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::MeshVertex where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::MeshVertex where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::MeshVertex
```

</details>



## Continue

Related types: [MeshGeometry](/reference/mesh-geometry/), [MeshSource](/reference/mesh-source/), [MeshInit](/reference/mesh-init/), [MeshMutation](/reference/mesh-mutation/).

[Meshes](/concepts/meshes/) connects geometry, UVs and retained sources. [Layers and transforms](/concepts/layers-transforms/) explains coordinate composition.
