+++
title = "TextureFilter"
[extra]
generated_by = "docs-generator"
+++

`TextureFilter` selects nearest-neighbor or linear texture sampling. Nearest keeps pixel-art edges hard, while linear interpolates neighboring texels and can smooth scaled content. Filtering changes sample appearance, not geometry or text layout metrics.

TextOptions carries a filter choice for text pages, and `ImageData::with_filter` one for every sprite and mesh of an image; images in one atlas may use different filters. An image larger than the GPU's maximum texture size draws as tiles, and linear tiles hold the texel past each join, so they blend across it as one texture would. Choose it with text snapping and output scaling in mind: filtering alone does not make fractional physical positions align to pixel boundaries.

## Use it

The label helper selects nearest filtering and physical glyph snapping separately.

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

<a id="api-engine-3a-3aTextureFilter"></a>

## API: `engine::TextureFilter`

```rust
enum TextureFilter
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/primitives.rs#L240)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::TextureFilter::Linear](#api-engine-3a-3aTextureFilter-3a-3aLinear) | <code>Linear</code> | Interpolates neighboring texels for smoother scaling. Choose text snapping separately when physical pixel alignment matters. |
| [engine::TextureFilter::Nearest](#api-engine-3a-3aTextureFilter-3a-3aNearest) | <code>Nearest</code> | Samples the nearest texel, preserving hard pixel-art edges. Fractional geometry positions can still move between physical pixels independently of filtering. |

<a id="api-engine-3a-3aTextureFilter-3a-3aLinear"></a>

#### `engine::TextureFilter::Linear`

```rust
Linear
```

Interpolates neighboring texels for smoother scaling. Choose text snapping separately when physical pixel alignment matters.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/primitives.rs#L242)

<a id="api-engine-3a-3aTextureFilter-3a-3aNearest"></a>

#### `engine::TextureFilter::Nearest`

```rust
Nearest
```

Samples the nearest texel, preserving hard pixel-art edges. Fractional geometry positions can still move between physical pixels independently of filtering.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/primitives.rs#L241)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::TextureFilter
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::TextureFilter
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::TextureFilter
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::TextureFilter
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::TextureFilter
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::TextureFilter
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::TextureFilter
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::TextureFilter
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::TextureFilter
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::TextureFilter
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::TextureFilter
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

Related types: [TextOptions](/reference/text-options/), [TextSnap](/reference/text-snap/), [ViewportConfig](/reference/viewport-config/).

[Blend and clip](/concepts/blending-clipping/) explains composition and clip spaces. [Layers and transforms](/concepts/layers-transforms/) connects those settings to scene coordinates.
