+++
title = "Font"
[extra]
generated_by = "docs-generator"
+++

`Font` is the owner-scoped handle used by retained text. It can refer to a loaded TTF or a programmatically constructed bitmap font, allowing layout and item APIs to share one vocabulary.

Loading a TTF returns a pending handle that can already be used to create text. Renderer exposes readiness/error queries and explicit unload. Copying the handle does not keep the central font alive after unload.

## Use it

Create a label with a pending TTF handle, then update its string. The example uses the actual font-first TextInit constructor.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-text -->

```rust
pub struct LabelResources {
    pub font: Font,
    pub item: ItemId,
}
pub fn label(ctx: &mut FrameContext<'_>, layer: LayerId) -> anyhow::Result<LabelResources> {
    let font = ctx.assets.load_ttf("game/hud.ttf");
    let options = TextOptions::default()
        .align(TextAlign::Left)
        .snap(TextSnap::Always)
        .filter(TextureFilter::Nearest);
    let item = ctx.renderer.create_text(
        TextInit::new(font, layer)
            .text("Score: 0")
            .font_size_px(16)
            .position(vec2(8.0, 8.0))
            .options(options),
    )?;
    ctx.renderer
        .update_text(item, TextMutation::new().text("Score: 1"))?;
    Ok(LabelResources { font, item })
}
```
<!-- END COMPILED: reference-text -->

<a id="api-engine-3a-3aFont"></a>

## API: `engine::Font`

```rust
struct Font
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font.rs#L27)

Available in the checked configurations: android, libretro, native, wasm.

### Owner operations

| Operation | Signature | Description |
| --- | --- | --- |
| [`engine::Renderer::font_status`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3afont-5fstatus) | <code>fn font_status(&amp;self, font: engine::Font) -&gt; engine::Result&lt;engine::ResourceStatus&gt;</code> | Reports this font's loading/installing/ready/failed state. Text can already retain a pending font; a failed font does not produce glyphs. |
| [`engine::Renderer::font_error`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3afont-5ferror) | <code>fn font_error(&amp;self, font: engine::Font) -&gt; engine::Result&lt;core::option::Option&lt;alloc::string::String&gt;&gt;</code> | Returns the retained font's failure message, including decode/install errors. Invalid handles fail the query rather than returning an unrelated font's message. |
| [`engine::Renderer::unload_font`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3aunload-5ffont) | <code>fn unload_font(&amp;mut self, font: engine::Font) -&gt; engine::Result&lt;()&gt;</code> | Releases a font and dependent retained text according to owner cleanup semantics. Another copied Font does not keep it alive. |

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::Font::debug_id](#api-engine-3a-3aFont-3a-3adebug-5fid) | <code>fn debug_id(self) -&gt; u64</code> | Returns a diagnostic identifier for the current generational handle. It is not globally unique across owners and must not be persisted as an asset key. |
| [engine::Font::id](#api-engine-3a-3aFont-3a-3aid) | <code>fn id(&amp;self) -&gt; u64</code> | Deprecated diagnostic alias; use debug_id instead. Neither spelling is a stable or persistable resource identity. |

<a id="api-engine-3a-3aFont-3a-3adebug-5fid"></a>

#### `engine::Font::debug_id`

```rust
fn debug_id(self) -> u64
```

Implementation bounds:

```rust
impl engine::Font
```

Returns a diagnostic identifier for the current generational handle. It is not globally unique across owners and must not be persisted as an asset key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font.rs#L37)

<a id="api-engine-3a-3aFont-3a-3aid"></a>

#### `engine::Font::id`

```rust
fn id(&self) -> u64
```

Implementation bounds:

```rust
impl engine::Font
```

Deprecated diagnostic alias; use debug_id instead. Neither spelling is a stable or persistable resource identity.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font.rs#L33)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::Font::impl::core::fmt::Debug::fmt](#api-engine-3a-3aFont-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt) | <code>fn fmt(&amp;self, f: &amp;mut core::fmt::Formatter&lt;'_&gt;) -&gt; core::fmt::Result</code> | Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership. |

<a id="api-engine-3a-3aFont-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt"></a>

#### `engine::Font::impl::core::fmt::Debug::fmt`

```rust
fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result
```

Implementation bounds:

```rust
impl core::fmt::Debug for engine::Font
```

Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership.

[Trait documentation: `core::fmt::Debug`](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font.rs#L47)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::Font
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::Font
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::Font
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::Font
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::Font
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::Font
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::Font
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::Font
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::Font
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::Font
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::Font
```

```rust
impl<Q, K> equivalent::Equivalent<K> for engine::Font where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::Font where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::Font where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::Font where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::Font where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::Font where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::Font where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::Font where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::Font
```

</details>



## Continue

Related types: [TtfFontData](/reference/ttf-font-data/), [BitmapFontData](/reference/bitmap-font-data/), [TextInit](/reference/text-init/).

[Text and fonts](/concepts/text-fonts/) connects fonts to retained labels. [Add text and sound](/tutorials/add-text-and-sound/) builds a changing score display.
