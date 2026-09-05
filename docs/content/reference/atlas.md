+++
title = "Atlas"
[extra]
generated_by = "docs-generator"
+++

`Atlas` associates region resources with one image. It gives parsed spritesheet rectangles a common owner relationship without prescribing a named XML/JSON atlas format or an animation system.

An atlas may be created before its image is ready. Regions wait for dimensions to become available and then validate their bounds. Destroying the atlas removes its regions and dependent items; the source image has its own unload operation.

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

<a id="api-engine-3a-3aAtlas"></a>

## API: `engine::Atlas`

```rust
struct Atlas
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas.rs#L17)

Available in the checked configurations: android, libretro, native, wasm.

### Owner operations

| Operation | Signature | Description |
| --- | --- | --- |
| [`engine::Renderer::atlas_image`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3aatlas-5fimage) | <code>fn atlas_image(&amp;self, atlas: engine::Atlas) -&gt; engine::Result&lt;engine::Image&gt;</code> | Returns the image associated with the atlas after owner/liveness validation. It is the same shared image handle, not newly loaded pixels. |
| [`engine::Renderer::atlas_region`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3aatlas-5fregion) | <code>fn atlas_region(&amp;mut self, atlas: &amp;engine::Atlas, rect: engine::AtlasRegionRect) -&gt; engine::Result&lt;engine::AtlasRegion&gt;</code> | Creates one region and validates its bounds immediately when the source is ready. Pending images defer bounds validation; failed regions remain queryable and draw nothing. |
| [`engine::Renderer::atlas_regions`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3aatlas-5fregions) | <code>fn atlas_regions(&amp;mut self, atlas: &amp;engine::Atlas, rects: impl core::iter::IntoIterator&lt;Item = engine::AtlasRegionRect&gt;) -&gt; engine::Result&lt;alloc::vec::Vec&lt;engine::AtlasRegion&gt;&gt;</code> | Create multiple atlas regions during loading/setup. |
| [`engine::Renderer::destroy_atlas`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3adestroy-5fatlas) | <code>fn destroy_atlas(&amp;mut self, atlas: engine::Atlas) -&gt; engine::Result&lt;()&gt;</code> | Removes the atlas, its regions and dependent retained items. The separately owned source image is not an implicit copy inside the atlas. |

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::Atlas::debug_id](#api-engine-3a-3aAtlas-3a-3adebug-5fid) | <code>fn debug_id(self) -&gt; u64</code> | Returns a diagnostic identifier for the current generational handle. It is not globally unique across owners and must not be persisted as an asset key. |

<a id="api-engine-3a-3aAtlas-3a-3adebug-5fid"></a>

#### `engine::Atlas::debug_id`

```rust
fn debug_id(self) -> u64
```

Implementation bounds:

```rust
impl engine::Atlas
```

Returns a diagnostic identifier for the current generational handle. It is not globally unique across owners and must not be persisted as an asset key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas.rs#L22)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::Atlas::impl::core::fmt::Debug::fmt](#api-engine-3a-3aAtlas-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt) | <code>fn fmt(&amp;self, f: &amp;mut core::fmt::Formatter&lt;'_&gt;) -&gt; core::fmt::Result</code> | Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership. |

<a id="api-engine-3a-3aAtlas-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt"></a>

#### `engine::Atlas::impl::core::fmt::Debug::fmt`

```rust
fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result
```

Implementation bounds:

```rust
impl core::fmt::Debug for engine::Atlas
```

Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership.

[Trait documentation: `core::fmt::Debug`](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas.rs#L32)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::Atlas
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::Atlas
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::Atlas
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::Atlas
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::Atlas
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::Atlas
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::Atlas
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::Atlas
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::Atlas
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::Atlas
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::Atlas
```

```rust
impl<Q, K> equivalent::Equivalent<K> for engine::Atlas where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::Atlas where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::Atlas where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::Atlas where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::Atlas where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::Atlas where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::Atlas where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::Atlas where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::Atlas
```

</details>



## Continue

Related types: [AtlasRegion](/reference/atlas-region/), [AtlasRegionRect](/reference/atlas-region-rect/), [Image](/reference/image/), [SpriteSource](/reference/sprite-source/).

[Animate a spritesheet](/tutorials/animate-a-spritesheet/) creates and switches regions. [Atlases and sprites](/concepts/atlases-sprites/) explains pending validation and ownership.
