+++
title = "Atlas"
[extra]
generated_by = "docs-generator"
+++

`Atlas` is a group of separate images that the engine packs into shared textures, its pages, so their sprites draw in few draw calls. The game creates it, adds images with `Renderer::create_image_in`, `Renderer::create_indexed_image_in` or `Assets::load_image_in`, and destroys it when the images are no longer needed.

Every image gets a texture of its own unless it is created in an atlas. Full-color and indexed images keep separate pages inside one atlas; indexed sprites of one atlas batch together whatever their palettes. The engine sizes the pages from the GPU limit (at most 2048 pixels a side, growing in height as images arrive), and an image too large for a page gets a texture of its own that still belongs to the atlas. Images of different atlases never share a page.

`Renderer::destroy_atlas` unloads every image in the atlas, including images still loading into it, their palette variants and sprite sheets, and the sprites and meshes showing them; hosts free the pages on the GPU in the next frame. One image can still leave early with `unload_image` or `unload_indexed_image`, and the next image takes its space; a page whose images are all gone is freed. `Renderer::atlas_memory` tells what an atlas takes, so a game that keeps a cache of pictures can hold it under a budget, freeing old ones with `unload_image_if_unused` or `unload_indexed_image_if_unused`: they free a picture only when no sprite or mesh draws it, hidden ones too.

## Use it

Group images that are used and freed together: one atlas per level, screen or character. A few large images, such as backgrounds, are better on their own textures. Adding an image to a page already on the GPU uploads only that image's area, so atlases can grow during play; the first image of a new page uploads the whole page.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-atlas -->

```rust
/// One level's pictures, packed together and freed together.
pub struct LevelPictures {
    pub atlas: Atlas,
    pub coin: Image,
    pub key: Image,
    pub enemy: IndexedImage,
}
pub fn load_level_pictures(
    ctx: &mut FrameContext<'_>,
    enemy: IndexedImageData,
) -> anyhow::Result<LevelPictures> {
    let atlas = ctx.renderer.create_atlas()?;
    // Files are packed when they finish loading; use the handles at once.
    let coin = ctx.assets.load_image_in(atlas, "items/coin.png");
    let key = ctx.assets.load_image_in(atlas, "items/key.png");
    // Indexed pictures get pages of their own inside the same atlas.
    let enemy = ctx.renderer.create_indexed_image_in(atlas, enemy)?;
    Ok(LevelPictures {
        atlas,
        coin,
        key,
        enemy,
    })
}
pub fn leave_level(ctx: &mut FrameContext<'_>, pictures: LevelPictures) -> anyhow::Result<()> {
    // Every image in the atlas, and every sprite showing one, goes at once.
    ctx.renderer.destroy_atlas(pictures.atlas)
}
```
<!-- END COMPILED: reference-atlas -->

<a id="api-engine-3a-3aAtlas"></a>

## API: `engine::Atlas`

```rust
struct Atlas
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas.rs#L60)

Available in the checked configurations: libretro, native, wasm.

A group of images the engine packs into shared textures and frees
together, such as one level's, one screen's or one character's pictures.

### Owner operations

| Operation | Signature | Description |
| --- | --- | --- |
| [`engine::Renderer::create_image_in`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3acreate-5fimage-5fin) | <code>fn create_image_in(&amp;mut self, atlas: engine::Atlas, data: engine::ImageData) -&gt; engine::Result&lt;engine::Image&gt;</code> | A full-color image packed into `atlas`'s pages, so its sprites batch with the atlas's other images. It is freed with the atlas, or alone with `unload_image`. |
| [`engine::Renderer::create_indexed_image_in`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3acreate-5findexed-5fimage-5fin) | <code>fn create_indexed_image_in(&amp;mut self, atlas: engine::Atlas, data: engine::IndexedImageData) -&gt; engine::Result&lt;engine::IndexedImage&gt;</code> | An indexed image packed into `atlas`'s index pages. Sprites of its palette variants batch with the atlas's other indexed images, whatever their palettes. |
| [`engine::Assets::load_image_in`](/reference/assets/#api-engine-3a-3aAssets-3a-3aload-5fimage-5fin) | <code>fn load_image_in(&amp;mut self, atlas: engine::Atlas, path: &amp;str) -&gt; engine::Image</code> | Load an image file into `atlas`. When it finishes loading, the engine packs it into the atlas's shared textures, so its sprites batch with the atlas's other images; it is freed with the atlas (`Renderer::destroy_atlas`) or alone (`Renderer::unload_image`). Loading the same path into the same atlas again returns the same image; loading it with `load_image` gives a separate image. |
| [`engine::Renderer::destroy_atlas`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3adestroy-5fatlas) | <code>fn destroy_atlas(&amp;mut self, atlas: engine::Atlas) -&gt; engine::Result&lt;()&gt;</code> | Unload every image in `atlas` (and images still loading into it), their palette variants and sprite sheets, and the sprites and meshes showing them, then free its pages. Destroying a destroyed or foreign atlas does nothing. |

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas.rs#L65)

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas.rs#L75)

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



<a id="api-engine-3a-3aAtlasMemory"></a>

## API: `engine::AtlasMemory`

```rust
struct AtlasMemory
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas.rs#L38)

Available in the checked configurations: libretro, native, wasm.

What an atlas takes in memory: its pages, whole, and the images too large
for a page. A game that unloads images from an atlas during play can keep
it under a budget of its own with these (ADR 0068).

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::AtlasMemory::field::cell_bytes](#api-engine-3a-3aAtlasMemory-3a-3afield-3a-3acell-5fbytes) | <code>cell_bytes: u64</code> | Bytes of the page cells its images take, each with its one-texel gutter and its shelf's spare rows. What `page_bytes` holds beyond this is free for more images. |
| [engine::AtlasMemory::field::page_bytes](#api-engine-3a-3aAtlasMemory-3a-3afield-3a-3apage-5fbytes) | <code>page_bytes: u64</code> | Bytes of the atlas's pages: every row a page has, its free cells too. A full-color texel takes four bytes, an indexed one one. |
| [engine::AtlasMemory::field::standalone_bytes](#api-engine-3a-3aAtlasMemory-3a-3afield-3a-3astandalone-5fbytes) | <code>standalone_bytes: u64</code> | Bytes of its images too large for a page, each a texture of its own. |
| [engine::AtlasMemory::total_bytes](#api-engine-3a-3aAtlasMemory-3a-3atotal-5fbytes) | <code>fn total_bytes(&amp;self) -&gt; u64</code> | Every byte the atlas takes: its pages and its standalone images. |

<a id="api-engine-3a-3aAtlasMemory-3a-3afield-3a-3acell-5fbytes"></a>

#### `engine::AtlasMemory::field::cell_bytes`

```rust
cell_bytes: u64
```

Bytes of the page cells its images take, each with its one-texel
gutter and its shelf's spare rows. What `page_bytes` holds beyond this
is free for more images.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas.rs#L45)

<a id="api-engine-3a-3aAtlasMemory-3a-3afield-3a-3apage-5fbytes"></a>

#### `engine::AtlasMemory::field::page_bytes`

```rust
page_bytes: u64
```

Bytes of the atlas's pages: every row a page has, its free cells too.
A full-color texel takes four bytes, an indexed one one.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas.rs#L41)

<a id="api-engine-3a-3aAtlasMemory-3a-3afield-3a-3astandalone-5fbytes"></a>

#### `engine::AtlasMemory::field::standalone_bytes`

```rust
standalone_bytes: u64
```

Bytes of its images too large for a page, each a texture of its own.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas.rs#L47)

<a id="api-engine-3a-3aAtlasMemory-3a-3atotal-5fbytes"></a>

#### `engine::AtlasMemory::total_bytes`

```rust
fn total_bytes(&self) -> u64
```

Implementation bounds:

```rust
impl engine::AtlasMemory
```

Every byte the atlas takes: its pages and its standalone images.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas.rs#L52)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::AtlasMemory
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::AtlasMemory
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::AtlasMemory
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::AtlasMemory
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::AtlasMemory
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::AtlasMemory
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::AtlasMemory
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::AtlasMemory
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::AtlasMemory
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::AtlasMemory
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::AtlasMemory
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

Related types: [Image](/reference/image/), [IndexedImage](/reference/indexed-image/), [SpriteSheet](/reference/sprite-sheet/), [Assets](/reference/assets/).

[Sprite sheets and atlases](/concepts/sprite-sheets-atlases/) explains when to use an atlas, a sprite sheet, or neither. [Freeing resources](/concepts/resource-lifetime/) lists what each cleanup call removes.
