+++
title = "TextureWrap"
[extra]
generated_by = "docs-generator"
+++

`TextureWrap` controls what mesh sampling does at texture-coordinate edges along an axis. ClampToEdge uses the edge texel; Repeat tiles a complete texture for repeated surfaces. `MeshInit::wrap` takes one `TextureWrap` for both axes, or a `MeshWrap` with one across (`horizontal`) and one down (`vertical`), for a picture that repeats one way and keeps its edges the other, such as a floor strip repeated across. This is sampling policy rather than geometry clipping. A linearly filtered image (`ImageData::with_filter`) blends its last texels with its first across each repeat, and nothing past an edge that clamps, as repeating hardware would, on every host and at any size: the engine samples a copy bordered with the image's opposite edges rather than relying on GPU repeat, which GLES 2 and WebGL 1 allow only for sizes that are powers of two. Along an axis where the image is too large for that border, the shader blends across the repeat's edge itself.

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

<a id="api-engine-3a-3aTextureWrap"></a>

## API: `engine::TextureWrap`

```rust
enum TextureWrap
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L165)

Available in the checked configurations: libretro, native, wasm.

What sampling does past a texture's edge along one axis.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::TextureWrap::ClampToEdge](#api-engine-3a-3aTextureWrap-3a-3aClampToEdge) | <code>ClampToEdge</code> | Clamps sampling to texture edges; this is the default and the only supported sprite-region wrap behavior. |
| [engine::TextureWrap::Repeat](#api-engine-3a-3aTextureWrap-3a-3aRepeat) | <code>Repeat</code> | Repeats the whole source image across UV intervals. Sprite-region meshes reject this mode to prevent sampling adjacent sheet content. |

<a id="api-engine-3a-3aTextureWrap-3a-3aClampToEdge"></a>

#### `engine::TextureWrap::ClampToEdge`

```rust
ClampToEdge
```

Clamps sampling to texture edges; this is the default and the only supported sprite-region wrap behavior.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L166)

<a id="api-engine-3a-3aTextureWrap-3a-3aRepeat"></a>

#### `engine::TextureWrap::Repeat`

```rust
Repeat
```

Repeats the whole source image across UV intervals. Sprite-region meshes reject this mode to prevent sampling adjacent sheet content.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L167)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::TextureWrap::impl::core::convert::From&lt;engine::TextureWrap&gt;::from](#api-engine-3a-3aTextureWrap-3a-3aimpl-3a-3acore-3a-3aconvert-3a-3aFrom-3cengine-3a-3aTextureWrap-3e-3a-3afrom) | <code>fn from(wrap: engine::TextureWrap) -&gt; Self</code> | Implementation of [core::convert::From](https://doc.rust-lang.org/stable/core/convert/trait.From.html). |

<a id="api-engine-3a-3aTextureWrap-3a-3aimpl-3a-3acore-3a-3aconvert-3a-3aFrom-3cengine-3a-3aTextureWrap-3e-3a-3afrom"></a>

#### `engine::TextureWrap::impl::core::convert::From<engine::TextureWrap>::from`

```rust
fn from(wrap: engine::TextureWrap) -> Self
```

Implementation bounds:

```rust
impl core::convert::From<engine::TextureWrap> for engine::MeshWrap
```



[Trait documentation: `core::convert::From`](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L208)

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

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl core::convert::From<engine::TextureWrap> for engine::MeshWrap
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
impl<Q, K> equivalent::Equivalent<K> for Q where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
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



<a id="api-engine-3a-3aMeshWrap"></a>

## API: `engine::MeshWrap`

```rust
struct MeshWrap
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L175)

Available in the checked configurations: libretro, native, wasm.

How a mesh samples past its texture's edges, along each axis: across
(`u`) and down (`v`), as GL's `S` and `T` wrap modes and Bevy's
`address_mode_u` and `address_mode_v` do. A `TextureWrap` converts into
one that wraps both ways.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::MeshWrap::CLAMP_TO_EDGE](#api-engine-3a-3aMeshWrap-3a-3aCLAMP-5fTO-5fEDGE) | <code>const CLAMP_TO_EDGE: Self</code> | Clamped both ways, the default. |
| [engine::MeshWrap::REPEAT](#api-engine-3a-3aMeshWrap-3a-3aREPEAT) | <code>const REPEAT: Self</code> | Repeating both ways. |
| [engine::MeshWrap::both](#api-engine-3a-3aMeshWrap-3a-3aboth) | <code>const fn both(wrap: engine::TextureWrap) -&gt; Self</code> | The same along both axes. |
| [engine::MeshWrap::field::horizontal](#api-engine-3a-3aMeshWrap-3a-3afield-3a-3ahorizontal) | <code>horizontal: engine::TextureWrap</code> | Along `u`, across the texture: a floor strip repeats this way. |
| [engine::MeshWrap::field::vertical](#api-engine-3a-3aMeshWrap-3a-3afield-3a-3avertical) | <code>vertical: engine::TextureWrap</code> | Along `v`, down the texture. |
| [engine::MeshWrap::new](#api-engine-3a-3aMeshWrap-3a-3anew) | <code>const fn new(horizontal: engine::TextureWrap, vertical: engine::TextureWrap) -&gt; Self</code> | A wrap across (`horizontal`) and one down (`vertical`). |
| [engine::MeshWrap::repeats](#api-engine-3a-3aMeshWrap-3a-3arepeats) | <code>fn repeats(self) -&gt; bool</code> | Whether either axis repeats. |

<a id="api-engine-3a-3aMeshWrap-3a-3aCLAMP-5fTO-5fEDGE"></a>

#### `engine::MeshWrap::CLAMP_TO_EDGE`

```rust
const CLAMP_TO_EDGE: Self
```

Implementation bounds:

```rust
impl engine::MeshWrap
```

Clamped both ways, the default.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L184)

<a id="api-engine-3a-3aMeshWrap-3a-3aREPEAT"></a>

#### `engine::MeshWrap::REPEAT`

```rust
const REPEAT: Self
```

Implementation bounds:

```rust
impl engine::MeshWrap
```

Repeating both ways.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L186)

<a id="api-engine-3a-3aMeshWrap-3a-3aboth"></a>

#### `engine::MeshWrap::both`

```rust
const fn both(wrap: engine::TextureWrap) -> Self
```

Implementation bounds:

```rust
impl engine::MeshWrap
```

The same along both axes.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L197)

<a id="api-engine-3a-3aMeshWrap-3a-3afield-3a-3ahorizontal"></a>

#### `engine::MeshWrap::field::horizontal`

```rust
horizontal: engine::TextureWrap
```

Along `u`, across the texture: a floor strip repeats this way.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L177)

<a id="api-engine-3a-3aMeshWrap-3a-3afield-3a-3avertical"></a>

#### `engine::MeshWrap::field::vertical`

```rust
vertical: engine::TextureWrap
```

Along `v`, down the texture.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L179)

<a id="api-engine-3a-3aMeshWrap-3a-3anew"></a>

#### `engine::MeshWrap::new`

```rust
const fn new(horizontal: engine::TextureWrap, vertical: engine::TextureWrap) -> Self
```

Implementation bounds:

```rust
impl engine::MeshWrap
```

A wrap across (`horizontal`) and one down (`vertical`).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L189)

<a id="api-engine-3a-3aMeshWrap-3a-3arepeats"></a>

#### `engine::MeshWrap::repeats`

```rust
fn repeats(self) -> bool
```

Implementation bounds:

```rust
impl engine::MeshWrap
```

Whether either axis repeats.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L202)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::MeshWrap::impl::core::convert::From&lt;engine::TextureWrap&gt;::from](#api-engine-3a-3aMeshWrap-3a-3aimpl-3a-3acore-3a-3aconvert-3a-3aFrom-3cengine-3a-3aTextureWrap-3e-3a-3afrom) | <code>fn from(wrap: engine::TextureWrap) -&gt; Self</code> | Implementation of [core::convert::From](https://doc.rust-lang.org/stable/core/convert/trait.From.html). |

<a id="api-engine-3a-3aMeshWrap-3a-3aimpl-3a-3acore-3a-3aconvert-3a-3aFrom-3cengine-3a-3aTextureWrap-3e-3a-3afrom"></a>

#### `engine::MeshWrap::impl::core::convert::From<engine::TextureWrap>::from`

```rust
fn from(wrap: engine::TextureWrap) -> Self
```

Implementation bounds:

```rust
impl core::convert::From<engine::TextureWrap> for engine::MeshWrap
```



[Trait documentation: `core::convert::From`](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/mesh.rs#L208)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::MeshWrap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::MeshWrap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::MeshWrap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl core::convert::From<engine::TextureWrap> for engine::MeshWrap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::MeshWrap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::MeshWrap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::MeshWrap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::MeshWrap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::MeshWrap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::MeshWrap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::MeshWrap
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::MeshWrap
```

```rust
impl<Q, K> equivalent::Equivalent<K> for Q where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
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

Related types: [MeshSource](/reference/mesh-source/), [MeshGeometry](/reference/mesh-geometry/), [SpriteRegion](/reference/sprite-region/).

[Meshes](/concepts/meshes/) connects geometry, UVs and retained sources. [Layers and transforms](/concepts/layers-transforms/) explains coordinate composition.
