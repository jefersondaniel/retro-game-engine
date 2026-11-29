+++
title = "MeshGeometry"
[extra]
generated_by = "docs-generator"
+++

`MeshGeometry` stores validated indexed triangles with local positions, UVs and vertex colors. Use it when a rectangular sprite cannot express the geometry you need, while keeping the same retained layering and resource model.

Construction checks finite positions/UVs, complete triangles, vertex references and portable size/index bounds. Geometry is immutable shared data: replace it through MeshMutation to change the vertex count or the triangles, or edit a mesh's vertices in place with `Renderer::update_mesh_vertices`. Atlas-region meshes additionally constrain UVs to the region and reject repeating wrap.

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

<a id="api-engine-3a-3aMeshGeometry"></a>

## API: `engine::MeshGeometry`

```rust
struct MeshGeometry
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L65)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::MeshGeometry::indexed_triangles](#api-engine-3a-3aMeshGeometry-3a-3aindexed-5ftriangles) | <code>fn indexed_triangles(vertices: alloc::vec::Vec&lt;engine::MeshVertex&gt;, indices: alloc::vec::Vec&lt;u32&gt;) -&gt; engine::Result&lt;Self&gt;</code> | Validates nonempty indexed triangles, finite positions/UVs, in-bounds references and portable vertex/index limits before retaining geometry. Sprite-region UV restrictions are checked with the source during item creation/update. |
| [engine::MeshGeometry::indices](#api-engine-3a-3aMeshGeometry-3a-3aindices) | <code>fn indices(&amp;self) -&gt; &amp;[u32]</code> | Borrows triangle indices in drawing order. Every consecutive group of three forms a triangle referencing the validated vertex array. |
| [engine::MeshGeometry::revision](#api-engine-3a-3aMeshGeometry-3a-3arevision) | <code>fn revision(&amp;self) -&gt; u64</code> | A number that stands for the vertices and indices held: two geometries with the same revision hold the same ones. A new geometry gets a new number, an edit of a mesh's vertices that changes them gets another, and a clone keeps its number. |
| [engine::MeshGeometry::vertices](#api-engine-3a-3aMeshGeometry-3a-3avertices) | <code>fn vertices(&amp;self) -&gt; &amp;[engine::MeshVertex]</code> | Borrows the validated vertices without allocating or mutating retained geometry. Build replacement geometry when positions or UVs must change. |

<a id="api-engine-3a-3aMeshGeometry-3a-3aindexed-5ftriangles"></a>

#### `engine::MeshGeometry::indexed_triangles`

```rust
fn indexed_triangles(vertices: alloc::vec::Vec<engine::MeshVertex>, indices: alloc::vec::Vec<u32>) -> engine::Result<Self>
```

Implementation bounds:

```rust
impl engine::MeshGeometry
```

Validates nonempty indexed triangles, finite positions/UVs, in-bounds references and portable vertex/index limits before retaining geometry. Sprite-region UV restrictions are checked with the source during item creation/update.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L93)

<a id="api-engine-3a-3aMeshGeometry-3a-3aindices"></a>

#### `engine::MeshGeometry::indices`

```rust
fn indices(&self) -> &[u32]
```

Implementation bounds:

```rust
impl engine::MeshGeometry
```

Borrows triangle indices in drawing order. Every consecutive group of three forms a triangle referencing the validated vertex array.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L135)

<a id="api-engine-3a-3aMeshGeometry-3a-3arevision"></a>

#### `engine::MeshGeometry::revision`

```rust
fn revision(&self) -> u64
```

Implementation bounds:

```rust
impl engine::MeshGeometry
```

A number that stands for the vertices and indices held: two
geometries with the same revision hold the same ones. A new geometry
gets a new number, an edit of a mesh's vertices that changes them
gets another, and a clone keeps its number.

For a host that keeps something derived from a mesh from frame to
frame, as textures have revisions for the same use (ADR 0045): it can
tell that a mesh is the one it saw without reading its vertices.
Where the vertices are stored says nothing: a mesh edited in place
swaps between two buffers.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L149)

<a id="api-engine-3a-3aMeshGeometry-3a-3avertices"></a>

#### `engine::MeshGeometry::vertices`

```rust
fn vertices(&self) -> &[engine::MeshVertex]
```

Implementation bounds:

```rust
impl engine::MeshGeometry
```

Borrows the validated vertices without allocating or mutating retained geometry. Build replacement geometry when positions or UVs must change.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L131)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::MeshGeometry::impl::core::cmp::PartialEq::eq](#api-engine-3a-3aMeshGeometry-3a-3aimpl-3a-3acore-3a-3acmp-3a-3aPartialEq-3a-3aeq) | <code>fn eq(&amp;self, other: &amp;Self) -&gt; bool</code> | Implementation of [core::cmp::PartialEq](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html). |

<a id="api-engine-3a-3aMeshGeometry-3a-3aimpl-3a-3acore-3a-3acmp-3a-3aPartialEq-3a-3aeq"></a>

#### `engine::MeshGeometry::impl::core::cmp::PartialEq::eq`

```rust
fn eq(&self, other: &Self) -> bool
```

Implementation bounds:

```rust
impl core::cmp::PartialEq for engine::MeshGeometry
```



[Trait documentation: `core::cmp::PartialEq`](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L80)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::MeshGeometry
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::MeshGeometry
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::MeshGeometry
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::MeshGeometry
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::MeshGeometry
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::MeshGeometry
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::MeshGeometry
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::MeshGeometry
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

Related types: [MeshSource](@/reference/mesh-source.md), [MeshInit](@/reference/mesh-init.md), [MeshMutation](@/reference/mesh-mutation.md), [Transform2D](@/reference/transform2-d.md).

[Meshes](@/concepts/meshes.md) connects geometry, UVs and retained sources. [Layers and transforms](@/concepts/layers-transforms.md) explains coordinate composition.
