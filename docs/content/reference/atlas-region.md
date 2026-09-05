+++
title = "AtlasRegion"
[extra]
generated_by = "docs-generator"
+++

`AtlasRegion` is a validated view of a rectangle in an atlas image. Sprite and mesh sources can share it, allowing animation frames or tiles to reuse one uploaded spritesheet.

Its state lives with Renderer, not in methods on the copied handle. Use atlas_region_status and atlas_region_error. Pending regions are usable for retained construction; failed bounds or source-image failures remain inspectable and non-drawable.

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

<a id="api-engine-3a-3aAtlasRegion"></a>

## API: `engine::AtlasRegion`

```rust
struct AtlasRegion
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas.rs#L73)

Available in the checked configurations: android, libretro, native, wasm.

### Owner operations

| Operation | Signature | Description |
| --- | --- | --- |
| [`engine::Renderer::atlas_region_status`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3aatlas-5fregion-5fstatus) | <code>fn atlas_region_status(&amp;self, region: engine::AtlasRegion) -&gt; engine::Result&lt;engine::ResourceStatus&gt;</code> | Maps pending region validation to Loading and completed validation to Ready or Failed. Use this owner query instead of invented methods on AtlasRegion. |
| [`engine::Renderer::atlas_region_error`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3aatlas-5fregion-5ferror) | <code>fn atlas_region_error(&amp;self, region: engine::AtlasRegion) -&gt; engine::Result&lt;core::option::Option&lt;alloc::string::String&gt;&gt;</code> | Returns the bounds/source failure of an atlas region. Pending validation has no error yet; stale handles fail the query. |
| [`engine::Renderer::atlas_region_rect`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3aatlas-5fregion-5frect) | <code>fn atlas_region_rect(&amp;self, region: engine::AtlasRegion) -&gt; engine::Result&lt;engine::AtlasRegionRect&gt;</code> | Returns the region's source-pixel rectangle after owner/liveness validation. This is metadata, not a normalized UV transform. |
| [`engine::Renderer::destroy_atlas_region`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3adestroy-5fatlas-5fregion) | <code>fn destroy_atlas_region(&amp;mut self, region: engine::AtlasRegion) -&gt; engine::Result&lt;()&gt;</code> | Removes one region and items that depend on it. Repeated cleanup is idempotent; other regions of the same atlas remain independent. |

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::AtlasRegion::debug_id](#api-engine-3a-3aAtlasRegion-3a-3adebug-5fid) | <code>fn debug_id(self) -&gt; u64</code> | Returns a diagnostic identifier for the current generational handle. It is not globally unique across owners and must not be persisted as an asset key. |

<a id="api-engine-3a-3aAtlasRegion-3a-3adebug-5fid"></a>

#### `engine::AtlasRegion::debug_id`

```rust
fn debug_id(self) -> u64
```

Implementation bounds:

```rust
impl engine::AtlasRegion
```

Returns a diagnostic identifier for the current generational handle. It is not globally unique across owners and must not be persisted as an asset key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas.rs#L78)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::AtlasRegion::impl::core::fmt::Debug::fmt](#api-engine-3a-3aAtlasRegion-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt) | <code>fn fmt(&amp;self, f: &amp;mut core::fmt::Formatter&lt;'_&gt;) -&gt; core::fmt::Result</code> | Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership. |

<a id="api-engine-3a-3aAtlasRegion-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt"></a>

#### `engine::AtlasRegion::impl::core::fmt::Debug::fmt`

```rust
fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result
```

Implementation bounds:

```rust
impl core::fmt::Debug for engine::AtlasRegion
```

Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership.

[Trait documentation: `core::fmt::Debug`](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas.rs#L257)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::AtlasRegion
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::AtlasRegion
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::AtlasRegion
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::AtlasRegion
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::AtlasRegion
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::AtlasRegion
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::AtlasRegion
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::AtlasRegion
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::AtlasRegion
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::AtlasRegion
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::AtlasRegion
```

```rust
impl<Q, K> equivalent::Equivalent<K> for engine::AtlasRegion where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::AtlasRegion where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::AtlasRegion where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::AtlasRegion where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::AtlasRegion where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::AtlasRegion where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::AtlasRegion where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::AtlasRegion where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::AtlasRegion
```

</details>



## Continue

Related types: [Atlas](/reference/atlas/), [AtlasRegionRect](/reference/atlas-region-rect/), [SpriteSource](/reference/sprite-source/), [MeshSource](/reference/mesh-source/).

[Animate a spritesheet](/tutorials/animate-a-spritesheet/) creates and switches regions. [Atlases and sprites](/concepts/atlases-sprites/) explains pending validation and ownership.
