+++
title = "PaletteVariant"
[extra]
generated_by = "docs-generator"
+++

`PaletteVariant` is the drawable result of combining an IndexedImage, Palette and MaskPolicy. Identical requests are cached and can return aliases of the same variant, which saves conversion and shared resource storage.

Updating a variant changes what every alias renders. Create a separate palette variant and swap item sources for independent colors. Lower graphics caps can mark a retained variant failed; later cap growth does not silently revive it—destroy and recreate explicitly.

## Use it

The example shows this data or handle in its owner workflow. Retain source handles if your scene must later release or recolor them.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-palette -->

```rust
pub struct PaletteResources {
    pub source: IndexedImage,
    pub variant: PaletteVariant,
}
pub fn palette_image(ctx: &mut FrameContext<'_>) -> anyhow::Result<PaletteResources> {
    let source = ctx
        .renderer
        .create_indexed_image(IndexedImageData::new(2, 1, vec![0, 1])?)?;
    let palette = Palette::from_colors(vec![Color::BLACK, Color::WHITE])?;
    let variant = ctx
        .renderer
        .palette_variant(source, palette, MaskPolicy::Index0Transparent)?;
    Ok(PaletteResources { source, variant })
}
```
<!-- END COMPILED: reference-palette -->

<a id="api-engine-3a-3aPaletteVariant"></a>

## API: `engine::PaletteVariant`

```rust
struct PaletteVariant
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/indexed.rs#L161)

Available in the checked configurations: android, libretro, native, wasm.

### Owner operations

| Operation | Signature | Description |
| --- | --- | --- |
| [`engine::Renderer::palette_variant`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3apalette-5fvariant) | <code>fn palette_variant(&amp;mut self, source: engine::IndexedImage, palette: engine::Palette, policy: engine::MaskPolicy) -&gt; engine::Result&lt;engine::PaletteVariant&gt;</code> | Returns the cached or newly converted variant for source, palette and mask policy. Identical requests alias one entry; conversion and cap checks occur before insertion. |
| [`engine::Renderer::update_palette_variant`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3aupdate-5fpalette-5fvariant) | <code>fn update_palette_variant(&amp;mut self, variant: engine::PaletteVariant, palette: engine::Palette) -&gt; engine::Result&lt;()&gt;</code> | Recolors an existing variant shared by all its aliases. Validation precedes mutation; failed reset-invalidated variants must be destroyed and recreated rather than revived by update. |
| [`engine::Renderer::destroy_palette_variant`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3adestroy-5fpalette-5fvariant) | <code>fn destroy_palette_variant(&amp;mut self, variant: engine::PaletteVariant) -&gt; engine::Result&lt;()&gt;</code> | Removes a variant and its dependent retained items and cache entry. Repeated or foreign cleanup is idempotent. |

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::PaletteVariant::debug_id](#api-engine-3a-3aPaletteVariant-3a-3adebug-5fid) | <code>fn debug_id(self) -&gt; u64</code> | Returns a diagnostic identifier for the current generational handle. It is not globally unique across owners and must not be persisted as an asset key. |

<a id="api-engine-3a-3aPaletteVariant-3a-3adebug-5fid"></a>

#### `engine::PaletteVariant::debug_id`

```rust
fn debug_id(self) -> u64
```

Implementation bounds:

```rust
impl engine::PaletteVariant
```

Returns a diagnostic identifier for the current generational handle. It is not globally unique across owners and must not be persisted as an asset key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/indexed.rs#L166)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::PaletteVariant::impl::core::fmt::Debug::fmt](#api-engine-3a-3aPaletteVariant-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt) | <code>fn fmt(&amp;self, f: &amp;mut core::fmt::Formatter&lt;'_&gt;) -&gt; core::fmt::Result</code> | Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership. |

<a id="api-engine-3a-3aPaletteVariant-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt"></a>

#### `engine::PaletteVariant::impl::core::fmt::Debug::fmt`

```rust
fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result
```

Implementation bounds:

```rust
impl core::fmt::Debug for engine::PaletteVariant
```

Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership.

[Trait documentation: `core::fmt::Debug`](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/indexed.rs#L176)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::PaletteVariant
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::PaletteVariant
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::PaletteVariant
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::PaletteVariant
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::PaletteVariant
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::PaletteVariant
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::PaletteVariant
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::PaletteVariant
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::PaletteVariant
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::PaletteVariant
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::PaletteVariant
```

```rust
impl<Q, K> equivalent::Equivalent<K> for engine::PaletteVariant where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::PaletteVariant where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::PaletteVariant where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::PaletteVariant where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::PaletteVariant where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::PaletteVariant where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::PaletteVariant where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::PaletteVariant where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::PaletteVariant
```

</details>



## Continue

Related types: [Image](/reference/image/), [ImageData](/reference/image-data/), [IndexedImage](/reference/indexed-image/), [Palette](/reference/palette/).

[Images and palettes](/concepts/images-palettes/) explains image routes and indexed conversion. [Release a scene](/tutorials/release-a-scene/) demonstrates explicit resource cleanup.
