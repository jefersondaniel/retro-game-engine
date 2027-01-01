+++
title = "FontMetrics"
[extra]
generated_by = "docs-generator"
+++

Use `ctx.renderer.font_metrics(font, px)?` to line up labels
of different sizes. Each size has its own `ascent`, the distance
from the line top down to the baseline. For an unscaled label
that must stand on y = 100, set its top to `100.0 - metrics.ascent`.
For the next row add `metrics.line_height`.

The numbers are in logical pixels, before any item scale. They are
available during installation and once ready. A loading or failed
font gives `None`. A size of zero gives an error.

## Use it

With `use engine::prelude::*;`, call this helper in `frame` to find
the baseline of an existing unscaled 16-pixel label. Give it the
same font and y coordinate used to create the label. Try again on
`Ok(None)`. The helper returns an error if the load failed.

<!-- BEGIN COMPILED: reference-font-metrics -->

```rust
/// Baseline of an unscaled 16-pixel label whose top is at `top`.
pub fn label_baseline(ctx: &FrameContext<'_>, font: Font, top: f32) -> engine::Result<Option<f32>> {
    if let Some(error) = ctx.renderer.font_error(font)? {
        anyhow::bail!("font failed to load: {error}");
    }
    Ok(ctx
        .renderer
        .font_metrics(font, 16)?
        .map(|metrics| top + metrics.ascent))
}
```
<!-- END COMPILED: reference-font-metrics -->

<a id="api-engine-3a-3aFontMetrics"></a>

## API: `engine::FontMetrics`

```rust
struct FontMetrics
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/text_metrics.rs#L23)

Available in the checked configurations: libretro, native, wasm.

A font's vertical measurements at one size, in logical pixels.

A text item's position is the top of its first line; its baseline, the
line letters stand on, is `ascent` below that.

### Owner operations

| Operation | Signature | Description |
| --- | --- | --- |
| [`engine::Renderer::font_metrics`](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3afont-5fmetrics) | <code>fn font_metrics(&amp;self, font: engine::Font, font_size_px: u32) -&gt; engine::Result&lt;core::option::Option&lt;engine::FontMetrics&gt;&gt;</code> | `font`'s ascent, descent and line height at `font_size_px`, in logical units, before any `scale`. `None` while the font is loading or after it failed. |

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::FontMetrics::field::ascent](#api-engine-3a-3aFontMetrics-3a-3afield-3a-3aascent) | <code>ascent: f32</code> | From the top of a line to its baseline. For a bitmap font, the height of its glyphs at this size: a glyph without an offset stands with its bottom row on the baseline. |
| [engine::FontMetrics::field::descent](#api-engine-3a-3aFontMetrics-3a-3afield-3a-3adescent) | <code>descent: f32</code> | From the baseline to the bottom of the lowest letters, negative below the baseline, as TrueType fonts give it. Always 0 for bitmap fonts. |
| [engine::FontMetrics::field::line_height](#api-engine-3a-3aFontMetrics-3a-3afield-3a-3aline-5fheight) | <code>line_height: f32</code> | From the top of one line to the top of the next. |

<a id="api-engine-3a-3aFontMetrics-3a-3afield-3a-3aascent"></a>

#### `engine::FontMetrics::field::ascent`

```rust
ascent: f32
```

From the top of a line to its baseline. For a bitmap font, the height
of its glyphs at this size: a glyph without an offset stands with its
bottom row on the baseline.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/text_metrics.rs#L27)

<a id="api-engine-3a-3aFontMetrics-3a-3afield-3a-3adescent"></a>

#### `engine::FontMetrics::field::descent`

```rust
descent: f32
```

From the baseline to the bottom of the lowest letters, negative below
the baseline, as TrueType fonts give it. Always 0 for bitmap fonts.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/text_metrics.rs#L30)

<a id="api-engine-3a-3aFontMetrics-3a-3afield-3a-3aline-5fheight"></a>

#### `engine::FontMetrics::field::line_height`

```rust
line_height: f32
```

From the top of one line to the top of the next.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/text_metrics.rs#L32)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::FontMetrics
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::FontMetrics
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::FontMetrics
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::FontMetrics
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::FontMetrics
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::FontMetrics
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::FontMetrics
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::FontMetrics
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::FontMetrics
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

[See the baseline diagram](@/concepts/text-layout.md#place-the-last-line-by-its-baseline)
or [measure the whole label](@/concepts/text-layout.md#which-measurement-do-i-need).
