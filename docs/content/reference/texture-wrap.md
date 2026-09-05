+++
title = "TextureWrap"
[extra]
generated_by = "docs-generator"
+++

`TextureWrap` controls what mesh sampling does at texture-coordinate edges. ClampToEdge uses the edge texel; Repeat tiles a complete texture for repeated surfaces. This is sampling policy rather than geometry clipping.

Atlas regions cannot repeat because sampling beyond the region could select neighboring sheet content. The renderer rejects that source/wrap combination instead of presenting it as a portable feature.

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

<a id="api-engine-3a-3aTextureWrap"></a>

## API: `engine::TextureWrap`

```rust
enum TextureWrap
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L81)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::TextureWrap::ClampToEdge](#api-engine-3a-3aTextureWrap-3a-3aClampToEdge) | <code>ClampToEdge</code> | Clamps sampling to texture edges; this is the default and the only supported atlas-region wrap behavior. |
| [engine::TextureWrap::Repeat](#api-engine-3a-3aTextureWrap-3a-3aRepeat) | <code>Repeat</code> | Repeats the complete source texture across UV intervals. Atlas-region meshes reject this mode to prevent sampling adjacent sheet content. |

<a id="api-engine-3a-3aTextureWrap-3a-3aClampToEdge"></a>

#### `engine::TextureWrap::ClampToEdge`

```rust
ClampToEdge
```

Clamps sampling to texture edges; this is the default and the only supported atlas-region wrap behavior.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L82)

<a id="api-engine-3a-3aTextureWrap-3a-3aRepeat"></a>

#### `engine::TextureWrap::Repeat`

```rust
Repeat
```

Repeats the complete source texture across UV intervals. Atlas-region meshes reject this mode to prevent sampling adjacent sheet content.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L83)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::TextureWrap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::TextureWrap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::TextureWrap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::TextureWrap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::TextureWrap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::TextureWrap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::TextureWrap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::TextureWrap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::TextureWrap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::TextureWrap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::TextureWrap
```

```rust
impl<Q, K> equivalent::Equivalent<K> for engine::TextureWrap where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::TextureWrap where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::TextureWrap where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::TextureWrap where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::TextureWrap where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::TextureWrap where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::TextureWrap where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::TextureWrap where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::TextureWrap
```

</details>



## Continue

Related types: [MeshSource](/reference/mesh-source/), [MeshGeometry](/reference/mesh-geometry/), [AtlasRegion](/reference/atlas-region/).

[Meshes](/concepts/meshes/) connects geometry, UVs and retained sources. [Layers and transforms](/concepts/layers-transforms/) explains coordinate composition.
