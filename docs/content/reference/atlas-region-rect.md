+++
title = "AtlasRegionRect"
[extra]
generated_by = "docs-generator"
+++

`AtlasRegionRect` expresses a source rectangle in integer image pixels. It separates metadata's pixel bounds from sprite transforms and normalized mesh UVs. Width and height must be nonzero.

The constructor validates rectangle shape; atlas_region additionally validates that the rectangle fits the image when its dimensions are known. A valid rectangle value therefore does not by itself prove a region fits a particular sheet.

## Use it

Import engine::prelude::* and call the helper with resources from the current runtime. Keep the handles your scene owns for explicit cleanup.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-atlas -->

```rust
pub struct AtlasFrame {
    pub atlas: Atlas,
    pub region: AtlasRegion,
}
pub fn atlas_frame(ctx: &mut FrameContext<'_>, sheet: Image) -> anyhow::Result<AtlasFrame> {
    let atlas = ctx.renderer.create_atlas(sheet)?;
    let region = ctx
        .renderer
        .atlas_region(&atlas, AtlasRegionRect::new(0, 0, 16, 16)?)?;
    match ctx.renderer.atlas_region_status(region)? {
        ResourceStatus::Failed => eprintln!("{:?}", ctx.renderer.atlas_region_error(region)?),
        _ => {} // Pending regions can already be assigned to retained sprites.
    }
    Ok(AtlasFrame { atlas, region })
}
```
<!-- END COMPILED: reference-atlas -->

<a id="api-engine-3a-3aAtlasRegionRect"></a>

## API: `engine::AtlasRegionRect`

```rust
struct AtlasRegionRect
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas.rs#L51)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::AtlasRegionRect::field::height](#api-engine-3a-3aAtlasRegionRect-3a-3afield-3a-3aheight) | <code>height: u32</code> | Positive vertical extent in source-image pixels; containment is checked against the owning resource where applicable. |
| [engine::AtlasRegionRect::field::width](#api-engine-3a-3aAtlasRegionRect-3a-3afield-3a-3awidth) | <code>width: u32</code> | Positive horizontal extent in source-image pixels; zero-sized checked rectangles are rejected. |
| [engine::AtlasRegionRect::field::x](#api-engine-3a-3aAtlasRegionRect-3a-3afield-3a-3ax) | <code>x: u32</code> | Left coordinate in source-image pixels. It is not an already projected physical scissor coordinate. |
| [engine::AtlasRegionRect::field::y](#api-engine-3a-3aAtlasRegionRect-3a-3afield-3a-3ay) | <code>y: u32</code> | Top coordinate in source-image pixels, increasing downward. |
| [engine::AtlasRegionRect::new](#api-engine-3a-3aAtlasRegionRect-3a-3anew) | <code>fn new(x: u32, y: u32, width: u32, height: u32) -&gt; engine::Result&lt;Self&gt;</code> | Checks that source-pixel width and height are nonzero. Region creation later checks overflow and containment against the associated image. |

<a id="api-engine-3a-3aAtlasRegionRect-3a-3afield-3a-3aheight"></a>

#### `engine::AtlasRegionRect::field::height`

```rust
height: u32
```

Positive vertical extent in source-image pixels; containment is checked against the owning resource where applicable.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas.rs#L55)

<a id="api-engine-3a-3aAtlasRegionRect-3a-3afield-3a-3awidth"></a>

#### `engine::AtlasRegionRect::field::width`

```rust
width: u32
```

Positive horizontal extent in source-image pixels; zero-sized checked rectangles are rejected.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas.rs#L54)

<a id="api-engine-3a-3aAtlasRegionRect-3a-3afield-3a-3ax"></a>

#### `engine::AtlasRegionRect::field::x`

```rust
x: u32
```

Left coordinate in source-image pixels. It is not an already projected physical scissor coordinate.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas.rs#L52)

<a id="api-engine-3a-3aAtlasRegionRect-3a-3afield-3a-3ay"></a>

#### `engine::AtlasRegionRect::field::y`

```rust
y: u32
```

Top coordinate in source-image pixels, increasing downward.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas.rs#L53)

<a id="api-engine-3a-3aAtlasRegionRect-3a-3anew"></a>

#### `engine::AtlasRegionRect::new`

```rust
fn new(x: u32, y: u32, width: u32, height: u32) -> engine::Result<Self>
```

Implementation bounds:

```rust
impl engine::AtlasRegionRect
```

Checks that source-pixel width and height are nonzero. Region creation later checks overflow and containment against the associated image.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas.rs#L59)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::AtlasRegionRect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::AtlasRegionRect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::AtlasRegionRect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::AtlasRegionRect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::AtlasRegionRect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::AtlasRegionRect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::AtlasRegionRect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::AtlasRegionRect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::AtlasRegionRect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::AtlasRegionRect
```

```rust
impl<Q, K> equivalent::Equivalent<K> for engine::AtlasRegionRect where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::AtlasRegionRect where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::AtlasRegionRect where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::AtlasRegionRect where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::AtlasRegionRect where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::AtlasRegionRect where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::AtlasRegionRect where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::AtlasRegionRect where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::AtlasRegionRect
```

</details>



## Continue

Related types: [Atlas](/reference/atlas/), [AtlasRegion](/reference/atlas-region/), [SpriteSource](/reference/sprite-source/).

[Animate a spritesheet](/tutorials/animate-a-spritesheet/) creates and switches regions. [Atlases and sprites](/concepts/atlases-sprites/) explains pending validation and ownership.
