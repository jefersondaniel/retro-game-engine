+++
title = "FontSmoothing"
[extra]
generated_by = "docs-generator"
+++

`FontSmoothing` chooses how a TrueType font's letter edges are drawn. Smoothed edges are partly transparent by how much of each pixel the outline covers. Hard edges draw every pixel fully or not at all, as pixel-art text does.

A font keeps its smoothing for life, set with `TtfFontData::smoothing` before the font is created. To draw the same file both ways, create two fonts.

## Use it

Give this helper the bytes of a TrueType file, for example from
`ctx.assets.take_binary(handle)?` after the file is ready. Use the
returned font in `TextInit`. Leave out `.smoothing(FontSmoothing::None)`
for the default smoothed edges.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-font-smoothing -->

```rust
/// Create a TrueType font with hard edges from the file's bytes.
pub fn hard_edged_font(ctx: &mut FrameContext<'_>, bytes: &[u8]) -> anyhow::Result<Font> {
    let data = TtfFontData::from_bytes(bytes)?.smoothing(FontSmoothing::None);
    ctx.renderer.create_ttf_font(data)
}
```
<!-- END COMPILED: reference-font-smoothing -->

<a id="api-engine-3a-3aFontSmoothing"></a>

## API: `engine::FontSmoothing`

```rust
enum FontSmoothing
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/ttf.rs#L33)

Available in the checked configurations: libretro, native, wasm.

How a TrueType font's letter edges are drawn.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::FontSmoothing::AntiAliased](#api-engine-3a-3aFontSmoothing-3a-3aAntiAliased) | <code>AntiAliased</code> | Edge pixels are partly transparent, by how much of each the letter's outline covers. |
| [engine::FontSmoothing::None](#api-engine-3a-3aFontSmoothing-3a-3aNone) | <code>None</code> | Every pixel is either fully drawn or not drawn: hard edges, as old games and pixel-art text draw them. |

<a id="api-engine-3a-3aFontSmoothing-3a-3aAntiAliased"></a>

#### `engine::FontSmoothing::AntiAliased`

```rust
AntiAliased
```

Edge pixels are partly transparent, by how much of each the letter's
outline covers.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/ttf.rs#L37)

<a id="api-engine-3a-3aFontSmoothing-3a-3aNone"></a>

#### `engine::FontSmoothing::None`

```rust
None
```

Every pixel is either fully drawn or not drawn: hard edges, as old
games and pixel-art text draw them.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/ttf.rs#L40)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::FontSmoothing
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::FontSmoothing
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::FontSmoothing
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::FontSmoothing
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::FontSmoothing
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::FontSmoothing
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::FontSmoothing
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::FontSmoothing
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::FontSmoothing
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::FontSmoothing
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::FontSmoothing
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

Related types: [TtfFontData](@/reference/ttf-font-data.md), [Font](@/reference/font.md), [TextOptions](@/reference/text-options.md).

[Text and fonts](@/concepts/text-fonts.md) connects fonts to retained labels.
