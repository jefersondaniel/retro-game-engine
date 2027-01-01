+++
title = "TextOptions"
[extra]
generated_by = "docs-generator"
+++

`TextOptions` groups alignment, optional wrapping width, glyph snapping and filtering. These choices affect how a string is laid out or sampled without changing the underlying Font resource.

max_width is optional: use no_max_width to remove a previous width choice. Defaults select left alignment, no width constraint, automatic snapping and nearest filtering. Apply the options through TextInit or TextMutation.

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
| [engine::TextOptions::align](#api-engine-3a-3aTextOptions-3a-3aalign) | <code>fn align(self, align: engine::TextAlign) -&gt; Self</code> | Chooses horizontal text alignment while preserving width/snap/filter options. Layout uses the label's width context rather than a host window alignment API. |
| [engine::TextOptions::field::align](#api-engine-3a-3aTextOptions-3a-3afield-3a-3aalign) | <code>align: engine::TextAlign</code> | Horizontal alignment mode, default Left. It affects layout positioning rather than changing the layer transform. |
| [engine::TextOptions::field::filter](#api-engine-3a-3aTextOptions-3a-3afield-3a-3afilter) | <code>filter: engine::TextureFilter</code> | How letters from TrueType atlases and RGBA bitmap pages are sampled. Palette-lookup pages are always sampled nearest: interpolated indices mean nothing. |
| [engine::TextOptions::field::max_width](#api-engine-3a-3aTextOptions-3a-3afield-3a-3amax-5fwidth) | <code>max_width: core::option::Option&lt;f32&gt;</code> | Optional logical-pixel line-width constraint. None disables wrapping by a width limit. |
| [engine::TextOptions::field::palette_lookup_offset](#api-engine-3a-3aTextOptions-3a-3afield-3a-3apalette-5flookup-5foffset) | <code>palette_lookup_offset: engine::Vec2</code> | How far letters from palette-lookup pages are moved from where the layout puts them, in layer units, after the text's scale. Letters from other pages stay where they are. See [`TextOptions::palette_lookup_offset`](@/reference/text-options.md#api-engine-3a-3aTextOptions-3a-3apalette-5flookup-5foffset). |
| [engine::TextOptions::field::snap](#api-engine-3a-3aTextOptions-3a-3afield-3a-3asnap) | <code>snap: engine::TextSnap</code> | Final glyph-origin pixel alignment policy, default Auto (currently Always). It is applied after projection. |
| [engine::TextOptions::filter](#api-engine-3a-3aTextOptions-3a-3afilter) | <code>fn filter(self, filter: engine::TextureFilter) -&gt; Self</code> | Selects texture sampling for text pages. Linear interpolates neighboring texels where supported. Palette-lookup pages and CPU drawing use nearest sampling. |
| [engine::TextOptions::max_width](#api-engine-3a-3aTextOptions-3a-3amax-5fwidth) | <code>fn max_width(self, max_width: f32) -&gt; Self</code> | Selects a logical-pixel wrapping width. It is a layout limit, not a clip rectangle that hides overflowing glyph pixels. |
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

Chooses horizontal text alignment while preserving width/snap/filter options. Layout uses the label's width context rather than a host window alignment API.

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

Optional logical-pixel line-width constraint. None disables wrapping by a width limit.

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

Selects a logical-pixel wrapping width. It is a layout limit, not a clip rectangle that hides overflowing glyph pixels.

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

Related types: [Font](@/reference/font.md), [TextInit](@/reference/text-init.md), [TextMutation](@/reference/text-mutation.md), [BitmapFontData](@/reference/bitmap-font-data.md).

[Text and fonts](@/concepts/text-fonts.md) connects fonts to retained labels. [Add text and sound](@/tutorials/add-text-and-sound.md) builds a changing score display.
