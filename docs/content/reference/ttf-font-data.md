+++
title = "TtfFontData"
[extra]
generated_by = "docs-generator"
+++

`TtfFontData` holds validated TrueType font bytes as pure framework data. Load it generically when parsing or storing CPU data, or use load_ttf for the ordinary renderer-installed Font route. A `.ttc` collection packs several faces (say, regular and bold) in one file: `from_bytes` and `load_ttf` use the first, and `TtfFontData::from_collection(bytes, index)` picks another.

Parsing reads only what laying out text needs: which glyph each character draws, advances, kerning pairs and line metrics. A glyph's outline is read from the font's bytes when the renderer first draws it at a size, so a font of tens of thousands of glyphs, such as a Japanese one, costs about its file size in memory. Font size, alignment and sampling belong to text configuration rather than the underlying byte payload.

## Use it

Supply bytes obtained through your loading pipeline. This helper validates them and creates the renderer-owned Font; it does not open a platform file.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-ttf-data -->

```rust
pub fn install_ttf(ctx: &mut FrameContext<'_>, bytes: Vec<u8>) -> anyhow::Result<Font> {
    let data = TtfFontData::from_bytes(bytes)?;
    ctx.renderer.create_ttf_font(data)
}

/// The second face of a TrueType collection (`.ttc`).
pub fn install_second_face(ctx: &mut FrameContext<'_>, bytes: Vec<u8>) -> anyhow::Result<Font> {
    let data = TtfFontData::from_collection(bytes, 1)?;
    ctx.renderer.create_ttf_font(data)
}
```
<!-- END COMPILED: reference-ttf-data -->

`from_bytes` and `load_ttf` read `.ttf` files and the first face of a TrueType
collection (`.ttc`). `from_collection(bytes, index)` picks another face; load
the bytes with `load_binary` and install the face as above. Both copy the bytes
they are given. `from_static` reads a font compiled into the program, such as
one included with `include_bytes!`, without copying it. OpenType fonts with
PostScript outlines (`.otf`) read the same way.

`with_fallback(&other)` draws the characters a font lacks with `other`, at the
same size and on the same baseline; lines keep the first font's height and
smoothing, and only letters of one face kern together. Several fallbacks are
searched in the order added. A parsed fallback is shared, not copied, so one
large face, such as a Japanese one, can back every font of a game.
`has_glyph(ch)` tells whether the font or one of its fallbacks draws a
character, so a game can check the text it will write once, when the text
arrives, and load a large fallback only when some of it needs one.

<a id="api-engine-3a-3aTtfFontData"></a>

## API: `engine::TtfFontData`

```rust
struct TtfFontData
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/ttf.rs#L44)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::TtfFontData::font_smoothing](#api-engine-3a-3aTtfFontData-3a-3afont-5fsmoothing) | <code>fn font_smoothing(&amp;self) -&gt; engine::FontSmoothing</code> | Reports how this font's letter edges are drawn: smoothed by coverage or hard-edged. A font keeps its smoothing for life. |
| [engine::TtfFontData::from_bytes](#api-engine-3a-3aTtfFontData-3a-3afrom-5fbytes) | <code>fn from_bytes(bytes: impl core::convert::AsRef&lt;[u8]&gt;) -&gt; engine::Result&lt;Self&gt;</code> | Parse a TrueType font, or the first face of a TrueType collection. |
| [engine::TtfFontData::from_collection](#api-engine-3a-3aTtfFontData-3a-3afrom-5fcollection) | <code>fn from_collection(bytes: impl core::convert::AsRef&lt;[u8]&gt;, face_index: u32) -&gt; engine::Result&lt;Self&gt;</code> | Parse face `face_index` (from 0) of a TrueType collection (`.ttc`). A plain `.ttf` file has only face 0. |
| [engine::TtfFontData::from_static](#api-engine-3a-3aTtfFontData-3a-3afrom-5fstatic) | <code>fn from_static(bytes: &amp;'static [u8]) -&gt; engine::Result&lt;Self&gt;</code> | Parse a font compiled into the program, such as one included with `include_bytes!`, without copying it: its glyphs are read from the program's own data. |
| [engine::TtfFontData::has_glyph](#api-engine-3a-3aTtfFontData-3a-3ahas-5fglyph) | <code>fn has_glyph(&amp;self, ch: char) -&gt; bool</code> | Whether this font or one of its fallbacks has a glyph for `ch`: one map lookup per face. A game can ask it once of the text it will write, to tell whether a fallback is needed before loading one. |
| [engine::TtfFontData::smoothing](#api-engine-3a-3aTtfFontData-3a-3asmoothing) | <code>fn smoothing(self, smoothing: engine::FontSmoothing) -&gt; Self</code> | Draw the font's letters with `smoothing`. A font keeps it for life: to draw the same file both ways, create two fonts. |
| [engine::TtfFontData::with_fallback](#api-engine-3a-3aTtfFontData-3a-3awith-5ffallback) | <code>fn with_fallback(self, fallback: &amp;engine::TtfFontData) -&gt; Self</code> | Draw the characters this font has no glyph for with `fallback`, at the same size and on the same baseline, after any fallbacks added before. `fallback`'s own fallbacks follow it. Lines keep this font's height, ascent and smoothing, kerning applies only between two letters of one face, and a character no face has draws this font's missing glyph. Faces are shared, not copied: one parsed fallback can serve many fonts. |

<a id="api-engine-3a-3aTtfFontData-3a-3afont-5fsmoothing"></a>

#### `engine::TtfFontData::font_smoothing`

```rust
fn font_smoothing(&self) -> engine::FontSmoothing
```

Implementation bounds:

```rust
impl engine::TtfFontData
```

Reports how this font's letter edges are drawn: smoothed by coverage or hard-edged. A font keeps its smoothing for life.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/ttf.rs#L108)

<a id="api-engine-3a-3aTtfFontData-3a-3afrom-5fbytes"></a>

#### `engine::TtfFontData::from_bytes`

```rust
fn from_bytes(bytes: impl core::convert::AsRef<[u8]>) -> engine::Result<Self>
```

Implementation bounds:

```rust
impl engine::TtfFontData
```

Parse a TrueType font, or the first face of a TrueType collection.

Parses and validates TrueType bytes into pure retained font data. Errors occur before a renderer Font is created; glyph outlines are read when a glyph is first drawn.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/ttf.rs#L53)

<a id="api-engine-3a-3aTtfFontData-3a-3afrom-5fcollection"></a>

#### `engine::TtfFontData::from_collection`

```rust
fn from_collection(bytes: impl core::convert::AsRef<[u8]>, face_index: u32) -> engine::Result<Self>
```

Implementation bounds:

```rust
impl engine::TtfFontData
```

Parse face `face_index` (from 0) of a TrueType collection (`.ttc`).
A plain `.ttf` file has only face 0.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/ttf.rs#L59)

<a id="api-engine-3a-3aTtfFontData-3a-3afrom-5fstatic"></a>

#### `engine::TtfFontData::from_static`

```rust
fn from_static(bytes: &'static [u8]) -> engine::Result<Self>
```

Implementation bounds:

```rust
impl engine::TtfFontData
```

Parse a font compiled into the program, such as one included with
`include_bytes!`, without copying it: its glyphs are read from the
program's own data.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/ttf.rs#L66)

<a id="api-engine-3a-3aTtfFontData-3a-3ahas-5fglyph"></a>

#### `engine::TtfFontData::has_glyph`

```rust
fn has_glyph(&self, ch: char) -> bool
```

Implementation bounds:

```rust
impl engine::TtfFontData
```

Whether this font or one of its fallbacks has a glyph for `ch`: one
map lookup per face. A game can ask it once of the text it will
write, to tell whether a fallback is needed before loading one.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/ttf.rs#L129)

<a id="api-engine-3a-3aTtfFontData-3a-3asmoothing"></a>

#### `engine::TtfFontData::smoothing`

```rust
fn smoothing(self, smoothing: engine::FontSmoothing) -> Self
```

Implementation bounds:

```rust
impl engine::TtfFontData
```

Draw the font's letters with `smoothing`. A font keeps it for life:
to draw the same file both ways, create two fonts.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/ttf.rs#L103)

<a id="api-engine-3a-3aTtfFontData-3a-3awith-5ffallback"></a>

#### `engine::TtfFontData::with_fallback`

```rust
fn with_fallback(self, fallback: &engine::TtfFontData) -> Self
```

Implementation bounds:

```rust
impl engine::TtfFontData
```

Draw the characters this font has no glyph for with `fallback`, at
the same size and on the same baseline, after any fallbacks added
before. `fallback`'s own fallbacks follow it. Lines keep this font's
height, ascent and smoothing, kerning applies only between two
letters of one face, and a character no face has draws this font's
missing glyph. Faces are shared, not copied: one parsed fallback can
serve many fonts.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/ttf.rs#L88)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::TtfFontData::impl::core::fmt::Debug::fmt](#api-engine-3a-3aTtfFontData-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt) | <code>fn fmt(&amp;self, f: &amp;mut core::fmt::Formatter&lt;'_&gt;) -&gt; core::fmt::Result</code> | Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership. |

<a id="api-engine-3a-3aTtfFontData-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt"></a>

#### `engine::TtfFontData::impl::core::fmt::Debug::fmt`

```rust
fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result
```

Implementation bounds:

```rust
impl core::fmt::Debug for engine::TtfFontData
```

Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership.

[Trait documentation: `core::fmt::Debug`](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/ttf.rs#L171)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::TtfFontData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::TtfFontData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::TtfFontData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::TtfFontData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::TtfFontData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::TtfFontData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::TtfFontData
```

[Trait documentation](@/reference/asset.md#api-engine-3a-3aAsset)

```rust
impl engine::Asset for engine::TtfFontData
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

Related types: [Font](@/reference/font.md), [TextInit](@/reference/text-init.md), [BitmapFontData](@/reference/bitmap-font-data.md).

[Text and fonts](@/concepts/text-fonts.md) connects fonts to retained labels. [Add text and sound](@/tutorials/add-text-and-sound.md) builds a changing score display.
