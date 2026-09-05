+++
title = "MeshGeometry"
[extra]
generated_by = "docs-generator"
+++

`MeshGeometry` stores validated indexed triangles with local positions, UVs and vertex colors. Use it when a rectangular sprite cannot express the geometry you need, while keeping the same retained layering and resource model.

Construction checks finite positions/UVs, complete triangles, vertex references and portable size/index bounds. Geometry is immutable shared data; replace it through MeshMutation to change shape. Atlas-region meshes additionally constrain UVs to the region and reject repeating wrap.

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

<a id="api-engine-3a-3aMeshGeometry"></a>

## API: `engine::MeshGeometry`

```rust
struct MeshGeometry
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L26)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::MeshGeometry::indexed_triangles](#api-engine-3a-3aMeshGeometry-3a-3aindexed-5ftriangles) | <code>fn indexed_triangles(vertices: alloc::vec::Vec&lt;engine::MeshVertex&gt;, indices: alloc::vec::Vec&lt;u32&gt;) -&gt; engine::Result&lt;Self&gt;</code> | Validates nonempty indexed triangles, finite positions/UVs, in-bounds references and portable vertex/index limits before retaining geometry. Atlas-specific UV restrictions are checked with the source during item creation/update. |
| [engine::MeshGeometry::indices](#api-engine-3a-3aMeshGeometry-3a-3aindices) | <code>fn indices(&amp;self) -&gt; &amp;[u32]</code> | Borrows triangle indices in drawing order. Every consecutive group of three forms a triangle referencing the validated vertex array. |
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

Validates nonempty indexed triangles, finite positions/UVs, in-bounds references and portable vertex/index limits before retaining geometry. Atlas-specific UV restrictions are checked with the source during item creation/update.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L32)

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L75)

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L71)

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
impl<T, U> core::convert::Into<U> for engine::MeshGeometry where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::MeshGeometry where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::MeshGeometry where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::MeshGeometry where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::MeshGeometry where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::MeshGeometry where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::MeshGeometry where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::MeshGeometry
```

</details>



## Continue

Related types: [MeshSource](/reference/mesh-source/), [MeshInit](/reference/mesh-init/), [MeshMutation](/reference/mesh-mutation/), [Transform2D](/reference/transform2-d/).

[Meshes](/concepts/meshes/) connects geometry, UVs and retained sources. [Layers and transforms](/concepts/layers-transforms/) explains coordinate composition.
