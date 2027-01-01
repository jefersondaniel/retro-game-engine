+++
title = "Font"
[extra]
generated_by = "docs-generator"
+++

`Font` is the handle you pass to [`TextInit`](@/reference/text-init.md).
One font can supply the letters for several labels at different sizes.
Keep the handle to check the load, measure words or unload the font.
Keep each label's `ItemId` to change that label.

`ctx.assets.load_ttf` returns a handle even if the file cannot be read.
For a valid asset path, repeated calls return the same live handle
even after a load failure. An invalid path, such as one containing
backslashes, creates a new failed handle on every call.
`ctx.renderer.unload_font(font)?` removes the font and all labels
that use it. Copies of the handle then fail status queries.

## Use it

This is the start of `frame` in the [score menu](@/concepts/text-fonts.md#showing-text).
`Screen::Loading` holds the font requested from the tutorial pack.
Enter `Playing` only after setup succeeds. On failure this branch
requests a red background and logs the error once. Later frames
return early in `Failed`.

<!-- BEGIN COMPILED: menu-load -->

```rust
        match self.screen {
            Screen::Loading(font) => {
                if let Some(error) = ctx.renderer.font_error(font)? {
                    engine::log::error!("Could not load {FONT}: {error}");
                    ctx.renderer.set_clear_color(Color::rgb(0.55, 0.08, 0.12));
                    self.screen = Screen::Failed;
                } else if ctx.renderer.font_status(font)? == ResourceStatus::Ready {
                    center_menu(ctx, self.menu)?;
                    self.screen = Screen::Playing;
                }
                return Ok(());
            }
            Screen::Failed => return Ok(()),
            Screen::Playing => {}
        }
```
<!-- END COMPILED: menu-load -->

<a id="api-engine-3a-3aFont"></a>

## API: `engine::Font`

```rust
struct Font
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font.rs#L27)

Available in the checked configurations: libretro, native, wasm.

### Owner operations

| Operation | Signature | Description |
| --- | --- | --- |
| [`engine::Renderer::measure_text`](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3ameasure-5ftext) | <code>fn measure_text(&amp;self, font: engine::Font, font_size_px: u32, text: &amp;str) -&gt; engine::Result&lt;core::option::Option&lt;engine::Vec2&gt;&gt;</code> | The box `text` covers when drawn with `font` at `font_size_px` and no wrapping: the widest line by the line count times the line height, in logical units, before any `scale`. Lines break at `\n`. `None` while the font is loading or after it failed. |
| [`engine::Renderer::font_metrics`](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3afont-5fmetrics) | <code>fn font_metrics(&amp;self, font: engine::Font, font_size_px: u32) -&gt; engine::Result&lt;core::option::Option&lt;engine::FontMetrics&gt;&gt;</code> | `font`'s ascent, descent and line height at `font_size_px`, in logical units, before any `scale`. `None` while the font is loading or after it failed. |
| [`engine::Renderer::font_status`](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3afont-5fstatus) | <code>fn font_status(&amp;self, font: engine::Font) -&gt; engine::Result&lt;engine::ResourceStatus&gt;</code> | Reports this font's loading/installing/ready/failed state. Text can already retain a pending font; a failed font does not produce glyphs. |
| [`engine::Renderer::font_error`](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3afont-5ferror) | <code>fn font_error(&amp;self, font: engine::Font) -&gt; engine::Result&lt;core::option::Option&lt;alloc::string::String&gt;&gt;</code> | Returns the retained font's failure message, including decode/install errors. Invalid handles fail the query rather than returning an unrelated font's message. |
| [`engine::Renderer::unload_font`](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aunload-5ffont) | <code>fn unload_font(&amp;mut self, font: engine::Font) -&gt; engine::Result&lt;()&gt;</code> | Releases a font and dependent retained text according to owner cleanup semantics. Another copied Font does not keep it alive. |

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

[Check the load states](@/concepts/text-fonts.md#fonts-that-load-or-fail),
[install bytes you already have](@/reference/ttf-font-data.md) or
[measure text](@/concepts/text-layout.md).
