+++
title = "MeshVertex"
[extra]
generated_by = "docs-generator"
+++

`MeshVertex` supplies one local position, texture coordinate and color for an indexed triangle. Geometry can share a vertex between triangles, while per-vertex colors provide tint gradients without separate material objects.

Position is transformed by the mesh and then its layer. UVs use the mesh source's normalized texture space, including region-relative coordinates for atlas sources. Finite position/UV, positive `w` and index validation occurs when constructing MeshGeometry.

`MeshVertex::new` draws flat, with `w` 1. A surface turned in depth, such as a card flipping, gives each corner its projected position and a `w` that grows with its distance: the texture is then mapped in perspective instead of bending along the triangles' shared edge (ADR 0058).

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
            MeshVertex::new(vec2(0.0, 0.0), vec2(0.0, 0.0), Color::WHITE),
            MeshVertex::new(vec2(32.0, 0.0), vec2(1.0, 0.0), Color::WHITE),
            MeshVertex::new(vec2(0.0, 32.0), vec2(0.0, 1.0), Color::WHITE),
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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L34)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::MeshVertex::field::color](#api-engine-3a-3aMeshVertex-3a-3afield-3a-3acolor) | <code>color: engine::Color</code> | Per-vertex straight-alpha color modulation, combined with the mesh's item-wide modulation. White preserves the sampled texture color. |
| [engine::MeshVertex::field::position](#api-engine-3a-3aMeshVertex-3a-3afield-3a-3aposition) | <code>position: engine::Vec2</code> | Vertex position in mesh-local logical units, transformed by the mesh and then its layer. Values must be finite. |
| [engine::MeshVertex::field::uv](#api-engine-3a-3aMeshVertex-3a-3afield-3a-3auv) | <code>uv: engine::Vec2</code> | Normalized texture coordinate. Sprite-region sources require coordinates in zero through one; whole images can use repeated sampling where configured. |
| [engine::MeshVertex::field::w](#api-engine-3a-3aMeshVertex-3a-3afield-3a-3aw) | <code>w: f32</code> | Homogeneous weight, greater than 0; 1 for flat drawing. For a surface seen in perspective, the vertex's depth over the depth at which it is drawn at its size: UVs and colors are interpolated perspective-correct by it, as the GPU interpolates by clip-space `w`. |
| [engine::MeshVertex::new](#api-engine-3a-3aMeshVertex-3a-3anew) | <code>fn new(position: engine::Vec2, uv: engine::Vec2, color: engine::Color) -&gt; Self</code> | A vertex at `position` sampling `uv`, tinted `color`, drawn flat (`w` 1). |
| [engine::MeshVertex::w](#api-engine-3a-3aMeshVertex-3a-3aw) | <code>fn w(self, w: f32) -&gt; Self</code> | The same vertex with homogeneous weight `w`, for perspective-correct interpolation; see [`MeshVertex::w`](@/reference/mesh-vertex.md#api-engine-3a-3aMeshVertex). |

<a id="api-engine-3a-3aMeshVertex-3a-3afield-3a-3acolor"></a>

#### `engine::MeshVertex::field::color`

```rust
color: engine::Color
```

Per-vertex straight-alpha color modulation, combined with the mesh's item-wide modulation. White preserves the sampled texture color.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L37)

<a id="api-engine-3a-3aMeshVertex-3a-3afield-3a-3aposition"></a>

#### `engine::MeshVertex::field::position`

```rust
position: engine::Vec2
```

Vertex position in mesh-local logical units, transformed by the mesh and then its layer. Values must be finite.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L35)

<a id="api-engine-3a-3aMeshVertex-3a-3afield-3a-3auv"></a>

#### `engine::MeshVertex::field::uv`

```rust
uv: engine::Vec2
```

Normalized texture coordinate. Sprite-region sources require coordinates in zero through one; whole images can use repeated sampling where configured.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L36)

<a id="api-engine-3a-3aMeshVertex-3a-3afield-3a-3aw"></a>

#### `engine::MeshVertex::field::w`

```rust
w: f32
```

Homogeneous weight, greater than 0; 1 for flat drawing. For a surface
seen in perspective, the vertex's depth over the depth at which it is
drawn at its size: UVs and colors are interpolated perspective-correct by
it, as the GPU interpolates by clip-space `w`.

Homogeneous weight, greater than zero; 1 draws flat. For a surface seen in perspective, give each vertex its depth relative to the depth drawn at its size: the GPU then interpolates UVs and colors perspective-correct across each triangle. It never moves the vertex; position stays the projected position.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L42)

<a id="api-engine-3a-3aMeshVertex-3a-3anew"></a>

#### `engine::MeshVertex::new`

```rust
fn new(position: engine::Vec2, uv: engine::Vec2, color: engine::Color) -> Self
```

Implementation bounds:

```rust
impl engine::MeshVertex
```

A vertex at `position` sampling `uv`, tinted `color`, drawn flat (`w` 1).

Creates a vertex at a position, sampling a texture coordinate, tinted by a color, drawn flat with w 1. Geometry validation still happens when MeshGeometry is built.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L47)

<a id="api-engine-3a-3aMeshVertex-3a-3aw"></a>

#### `engine::MeshVertex::w`

```rust
fn w(self, w: f32) -> Self
```

Implementation bounds:

```rust
impl engine::MeshVertex
```

The same vertex with homogeneous weight `w`, for perspective-correct
interpolation; see [`MeshVertex::w`](@/reference/mesh-vertex.md#api-engine-3a-3aMeshVertex).

Returns the vertex with another homogeneous weight, for perspective-correct texture mapping. MeshGeometry rejects a weight that is not finite and greater than zero.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L58)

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
