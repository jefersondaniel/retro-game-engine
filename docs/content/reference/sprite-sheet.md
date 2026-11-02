+++
title = "SpriteSheet"
[extra]
generated_by = "docs-generator"
+++

`SpriteSheet` names rectangles of one image that already holds many pictures, such as an animation strip, a tileset or a TexturePacker export. Its `SpriteRegion`s share that image's texture, so their sprites batch. It does not pack images (that is `Atlas`), parse a sheet file format, or play animations.

A sprite sheet may be created before its image is ready. Regions wait for dimensions to become available and then validate their bounds. Destroying the sheet removes its regions and dependent items; the source image has its own unload operation, which also removes the sheet. A sheet over an image packed in an `Atlas` works the same, and its regions batch with the atlas's other images.

## Use it

The example makes a sprite sheet over an image and names one rectangle of it as a sprite region, ready to use as a sprite's source. Keep the handles your scene owns, so it can free them when it ends.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-sprite-sheet -->

```rust
pub struct SheetFrame {
    pub sheet: SpriteSheet,
    pub region: SpriteRegion,
}
pub fn sheet_frame(ctx: &mut FrameContext<'_>, image: Image) -> anyhow::Result<SheetFrame> {
    let sheet = ctx.renderer.create_sprite_sheet(image)?;
    let region = ctx
        .renderer
        .sprite_region(&sheet, SpriteRegionRect::new(0, 0, 16, 16)?)?;
    match ctx.renderer.sprite_region_status(region)? {
        ResourceStatus::Failed => eprintln!("{:?}", ctx.renderer.sprite_region_error(region)?),
        _ => {} // Pending regions can already be assigned to retained sprites.
    }
    Ok(SheetFrame { sheet, region })
}
```
<!-- END COMPILED: reference-sprite-sheet -->

<a id="api-engine-3a-3aSpriteSheet"></a>

## API: `engine::SpriteSheet`

```rust
struct SpriteSheet
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite_sheet.rs#L20)

Available in the checked configurations: libretro, native, wasm.

### Owner operations

| Operation | Signature | Description |
| --- | --- | --- |
| [`engine::Renderer::sprite_sheet_image`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3asprite-5fsheet-5fimage) | <code>fn sprite_sheet_image(&amp;self, sheet: engine::SpriteSheet) -&gt; engine::Result&lt;engine::Image&gt;</code> | Returns the image the sprite sheet cuts up after owner/liveness validation. It is the same shared image handle, not newly loaded pixels. |
| [`engine::Renderer::sprite_region`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3asprite-5fregion) | <code>fn sprite_region(&amp;mut self, sheet: &amp;engine::SpriteSheet, rect: engine::SpriteRegionRect) -&gt; engine::Result&lt;engine::SpriteRegion&gt;</code> | Creates one region and validates its bounds immediately when the source is ready. Pending images defer bounds validation; failed regions remain queryable and draw nothing. |
| [`engine::Renderer::sprite_regions`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3asprite-5fregions) | <code>fn sprite_regions(&amp;mut self, sheet: &amp;engine::SpriteSheet, rects: impl core::iter::IntoIterator&lt;Item = engine::SpriteRegionRect&gt;) -&gt; engine::Result&lt;alloc::vec::Vec&lt;engine::SpriteRegion&gt;&gt;</code> | Create multiple sprite regions during loading/setup. |
| [`engine::Renderer::destroy_sprite_sheet`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3adestroy-5fsprite-5fsheet) | <code>fn destroy_sprite_sheet(&amp;mut self, sheet: engine::SpriteSheet) -&gt; engine::Result&lt;()&gt;</code> | Removes the sprite sheet, its regions and dependent retained items. The separately owned source image stays loaded. |

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::SpriteSheet::debug_id](#api-engine-3a-3aSpriteSheet-3a-3adebug-5fid) | <code>fn debug_id(self) -&gt; u64</code> | Returns a diagnostic identifier for the current generational handle. It is not globally unique across owners and must not be persisted as an asset key. |

<a id="api-engine-3a-3aSpriteSheet-3a-3adebug-5fid"></a>

#### `engine::SpriteSheet::debug_id`

```rust
fn debug_id(self) -> u64
```

Implementation bounds:

```rust
impl engine::SpriteSheet
```

Returns a diagnostic identifier for the current generational handle. It is not globally unique across owners and must not be persisted as an asset key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite_sheet.rs#L25)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::SpriteSheet::impl::core::fmt::Debug::fmt](#api-engine-3a-3aSpriteSheet-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt) | <code>fn fmt(&amp;self, f: &amp;mut core::fmt::Formatter&lt;'_&gt;) -&gt; core::fmt::Result</code> | Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership. |

<a id="api-engine-3a-3aSpriteSheet-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt"></a>

#### `engine::SpriteSheet::impl::core::fmt::Debug::fmt`

```rust
fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result
```

Implementation bounds:

```rust
impl core::fmt::Debug for engine::SpriteSheet
```

Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership.

[Trait documentation: `core::fmt::Debug`](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite_sheet.rs#L35)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::SpriteSheet
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::SpriteSheet
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::SpriteSheet
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::SpriteSheet
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::SpriteSheet
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::SpriteSheet
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::SpriteSheet
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::SpriteSheet
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::SpriteSheet
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::SpriteSheet
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::SpriteSheet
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

Related types: [SpriteRegion](/reference/sprite-region/), [SpriteRegionRect](/reference/sprite-region-rect/), [Image](/reference/image/), [SpriteSource](/reference/sprite-source/).

[Animate a sprite sheet](/tutorials/animate-a-spritesheet/) creates and switches regions. [Sprites and sprite sheets](/concepts/atlases-sprites/) explains pending validation and ownership. [Sprite sheets and atlases](/concepts/sprite-sheets-atlases/) explains when to use a sheet or an atlas.
