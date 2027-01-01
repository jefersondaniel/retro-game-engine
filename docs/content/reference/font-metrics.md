+++
title = "FontMetrics"
[extra]
generated_by = "docs-generator"
+++

`FontMetrics` gives a font's vertical measurements at one size, in logical pixels: its ascent, descent and line height. `Renderer::font_metrics` can return it during installation or once ready. It returns `None` while loading and after a load failure.

A text item's position is the top of its first line, and its baseline is `ascent` below that. Use the metrics to stand text on a line drawn elsewhere, or to space labels one line apart without measuring a string.

## Use it

Find the baseline of an unscaled label at size 16. Pass the same `Font`
you use for the label and its top position. Try again next frame on
`Ok(None)`. A failed load returns an error from this helper.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-font-metrics -->

```rust
/// Baseline of an unscaled 16-pixel label whose top is at `top`.
pub fn label_baseline(ctx: &FrameContext<'_>, font: Font, top: f32) -> anyhow::Result<Option<f32>> {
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

Related types: [Font](@/reference/font.md), [TextInit](@/reference/text-init.md), [TextOptions](@/reference/text-options.md).

[Text and fonts](@/concepts/text-fonts.md) connects fonts to retained labels.
