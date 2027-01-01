+++
title = "TextOptions"
[extra]
generated_by = "docs-generator"
+++

Pass `TextOptions` to `TextInit::options` when creating a label or
`TextMutation::options` to replace its settings. The defaults are
left alignment, no wrapping, automatic pixel snapping and nearest
sampling. Keep a copy if you want to change one setting later.

## Use it

In [the instructions below the menu](@/concepts/text-layout.md#wrap-the-instructions),
`hint` is the ID of a 24-pixel label. `renderer` is `ctx.renderer`.
Use the same ready font to measure the first phrase and set that
width as the limit. The rest of the words can wrap below it.

<!-- BEGIN COMPILED: hint-options -->

```rust
    let Some(row) = renderer.measure_text(font, 24, "Up / Down to choose")? else {
        anyhow::bail!("Cannot measure the hint");
    };
    let options = TextOptions::default()
        .align(TextAlign::Center)
        .max_width(row.x);
    renderer.update_text(hint, TextMutation::new().options(options))?;
```
<!-- END COMPILED: hint-options -->

A positive width wraps at whitespace. A word that is wider than the
limit stays whole and can overflow. Use `options.no_max_width()`
to remove the limit while keeping the alignment. Explicit newlines
still break lines.

<a id="api-engine-3a-3aTextOptions"></a>

## API: `engine::TextOptions`

```rust
struct TextOptions
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L79)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::TextOptions::align](#api-engine-3a-3aTextOptions-3a-3aalign) | <code>fn align(self, align: engine::TextAlign) -&gt; Self</code> | Chooses which point of each line sits at the item's x coordinate, keeping the other options. |
| [engine::TextOptions::field::align](#api-engine-3a-3aTextOptions-3a-3afield-3a-3aalign) | <code>align: engine::TextAlign</code> | Horizontal alignment mode, default Left. It affects layout positioning rather than changing the layer transform. |
| [engine::TextOptions::field::filter](#api-engine-3a-3aTextOptions-3a-3afield-3a-3afilter) | <code>filter: engine::TextureFilter</code> | How letters from TrueType atlases and RGBA bitmap pages are sampled. Palette-lookup pages are always sampled nearest: interpolated indices mean nothing. |
| [engine::TextOptions::field::max_width](#api-engine-3a-3aTextOptions-3a-3afield-3a-3amax-5fwidth) | <code>max_width: core::option::Option&lt;f32&gt;</code> | Wrap width in logical pixels before scaling. None or a nonpositive value leaves only explicit line breaks. |
| [engine::TextOptions::field::palette_lookup_offset](#api-engine-3a-3aTextOptions-3a-3afield-3a-3apalette-5flookup-5foffset) | <code>palette_lookup_offset: engine::Vec2</code> | How far letters from palette-lookup pages are moved from where the layout puts them, in layer units, after the text's scale. Letters from other pages stay where they are. See [`TextOptions::palette_lookup_offset`](@/reference/text-options.md#api-engine-3a-3aTextOptions-3a-3apalette-5flookup-5foffset). |
| [engine::TextOptions::field::snap](#api-engine-3a-3aTextOptions-3a-3afield-3a-3asnap) | <code>snap: engine::TextSnap</code> | Final glyph-origin pixel alignment policy, default Auto (currently Always). It is applied after projection. |
| [engine::TextOptions::filter](#api-engine-3a-3aTextOptions-3a-3afilter) | <code>fn filter(self, filter: engine::TextureFilter) -&gt; Self</code> | Selects texture sampling for text pages. Linear interpolates neighboring texels where supported. Palette-lookup pages and CPU drawing use nearest sampling. |
| [engine::TextOptions::max_width](#api-engine-3a-3aTextOptions-3a-3amax-5fwidth) | <code>fn max_width(self, max_width: f32) -&gt; Self</code> | A positive width wraps at whitespace in logical pixels before scaling. A word can exceed the width. Zero or a negative width disables wrapping. |
| [engine::TextOptions::no_max_width](#api-engine-3a-3aTextOptions-3a-3ano-5fmax-5fwidth) | <code>fn no_max_width(self) -&gt; Self</code> | Removes the wrapping width so lines are no longer constrained by this option. Explicit newline content still separates lines. |
| [engine::TextOptions::palette_lookup_offset](#api-engine-3a-3aTextOptions-3a-3apalette-5flookup-5foffset) | <code>fn palette_lookup_offset(self, offset: engine::Vec2) -&gt; Self</code> | Move the letters of a font's palette-lookup pages by `offset`, in layer units, whatever the text's scale, and leave its RGBA pages' letters where the layout puts them. For a font holding both kinds of page whose letters meet the pixel grid differently, such as nearest-sampled pixel art beside linearly sampled artwork: one text then draws every letter of a line, in order, so where letters overlap the later one is on top whatever its kind. Zero by default. |
| [engine::TextOptions::snap](#api-engine-3a-3aTextOptions-3a-3asnap) | <code>fn snap(self, snap: engine::TextSnap) -&gt; Self</code> | Selects whether final glyph origins snap in physical output coordinates. Filtering remains an independent option. |

<a id="api-engine-3a-3aTextOptions-3a-3aalign"></a>

#### `engine::TextOptions::align`

```rust
fn align(self, align: engine::TextAlign) -> Self
```

Implementation bounds:

```rust
impl engine::TextOptions
```

Chooses which point of each line sits at the item's x coordinate, keeping the other options.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L95)

<a id="api-engine-3a-3aTextOptions-3a-3afield-3a-3aalign"></a>

#### `engine::TextOptions::field::align`

```rust
align: engine::TextAlign
```

Horizontal alignment mode, default Left. It affects layout positioning rather than changing the layer transform.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L80)

<a id="api-engine-3a-3aTextOptions-3a-3afield-3a-3afilter"></a>

#### `engine::TextOptions::field::filter`

```rust
filter: engine::TextureFilter
```

How letters from TrueType atlases and RGBA bitmap pages are sampled.
Palette-lookup pages are always sampled nearest: interpolated indices
mean nothing.

Text page sampling choice, default Nearest. It does not replace the independent snapping policy.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L86)

<a id="api-engine-3a-3aTextOptions-3a-3afield-3a-3amax-5fwidth"></a>

#### `engine::TextOptions::field::max_width`

```rust
max_width: core::option::Option<f32>
```

Wrap width in logical pixels before scaling. None or a nonpositive value leaves only explicit line breaks.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L81)

<a id="api-engine-3a-3aTextOptions-3a-3afield-3a-3apalette-5flookup-5foffset"></a>

#### `engine::TextOptions::field::palette_lookup_offset`

```rust
palette_lookup_offset: engine::Vec2
```

How far letters from palette-lookup pages are moved from where the
layout puts them, in layer units, after the text's scale. Letters
from other pages stay where they are. See
[`TextOptions::palette_lookup_offset`](@/reference/text-options.md#api-engine-3a-3aTextOptions-3a-3apalette-5flookup-5foffset).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L91)

<a id="api-engine-3a-3aTextOptions-3a-3afield-3a-3asnap"></a>

#### `engine::TextOptions::field::snap`

```rust
snap: engine::TextSnap
```

Final glyph-origin pixel alignment policy, default Auto (currently Always). It is applied after projection.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L82)

<a id="api-engine-3a-3aTextOptions-3a-3afilter"></a>

#### `engine::TextOptions::filter`

```rust
fn filter(self, filter: engine::TextureFilter) -> Self
```

Implementation bounds:

```rust
impl engine::TextOptions
```

Selects texture sampling for text pages. Linear interpolates neighboring texels where supported. Palette-lookup pages and CPU drawing use nearest sampling.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L115)

<a id="api-engine-3a-3aTextOptions-3a-3amax-5fwidth"></a>

#### `engine::TextOptions::max_width`

```rust
fn max_width(self, max_width: f32) -> Self
```

Implementation bounds:

```rust
impl engine::TextOptions
```

A positive width wraps at whitespace in logical pixels before scaling. A word can exceed the width. Zero or a negative width disables wrapping.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L100)

<a id="api-engine-3a-3aTextOptions-3a-3ano-5fmax-5fwidth"></a>

#### `engine::TextOptions::no_max_width`

```rust
fn no_max_width(self) -> Self
```

Implementation bounds:

```rust
impl engine::TextOptions
```

Removes the wrapping width so lines are no longer constrained by this option. Explicit newline content still separates lines.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L105)

<a id="api-engine-3a-3aTextOptions-3a-3apalette-5flookup-5foffset"></a>

#### `engine::TextOptions::palette_lookup_offset`

```rust
fn palette_lookup_offset(self, offset: engine::Vec2) -> Self
```

Implementation bounds:

```rust
impl engine::TextOptions
```

Move the letters of a font's palette-lookup pages by `offset`, in
layer units, whatever the text's scale, and leave its RGBA pages'
letters where the layout puts them. For a font holding both kinds of
page whose letters meet the pixel grid differently, such as
nearest-sampled pixel art beside linearly sampled artwork: one text
then draws every letter of a line, in order, so where letters overlap
the later one is on top whatever its kind. Zero by default.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L127)

<a id="api-engine-3a-3aTextOptions-3a-3asnap"></a>

#### `engine::TextOptions::snap`

```rust
fn snap(self, snap: engine::TextSnap) -> Self
```

Implementation bounds:

```rust
impl engine::TextOptions
```

Selects whether final glyph origins snap in physical output coordinates. Filtering remains an independent option.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L110)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::TextOptions::impl::core::default::Default::default](#api-engine-3a-3aTextOptions-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault) | <code>fn default() -&gt; Self</code> | Uses left alignment, no wrapping-width constraint, Auto snapping and Nearest sampling. |

<a id="api-engine-3a-3aTextOptions-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault"></a>

#### `engine::TextOptions::impl::core::default::Default::default`

```rust
fn default() -> Self
```

Implementation bounds:

```rust
impl core::default::Default for engine::TextOptions
```

Uses left alignment, no wrapping-width constraint, Auto snapping and Nearest sampling.

[Trait documentation: `core::default::Default`](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/text.rs#L134)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::TextOptions
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::TextOptions
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::TextOptions
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::TextOptions
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::TextOptions
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::TextOptions
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::TextOptions
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::TextOptions
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::TextOptions
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::TextOptions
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

[Choose the anchor](@/reference/text-align.md),
[control snapping](@/reference/text-snap.md) or
[choose sampling](@/reference/texture-filter.md).
