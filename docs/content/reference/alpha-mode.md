+++
title = "AlphaMode"
[extra]
generated_by = "docs-generator"
+++

`AlphaMode` says how a full-color image's red, green and blue relate to its
alpha. `Straight` colors are what PNG files and most pictures hold: a pixel's
color as seen, whatever its alpha. `Premultiplied` colors are already
multiplied by their alpha, so a fully transparent pixel is all zero.
`ImageData::rgba8` makes straight pixels and `ImageData::premultiplied_rgba8`
premultiplied ones; `BitmapFontPageData::rgba` and
`BitmapFontPageData::premultiplied_rgba` do the same for bitmap font pages.

The renderer blends premultiplied color in every case: it multiplies straight
colors by their alpha as it draws, and draws premultiplied ones as they are.
So a blend mode, a tint or a color transform gives the same result for an
image of either kind. What differs is sampling between pixels. A
`TextureFilter::Linear` sample of premultiplied pixels weighs each pixel's
color by its alpha, so a transparent pixel adds nothing; a sample of straight
pixels mixes in whatever color a transparent pixel holds, and a dark or
colored fringe shows around a smoothly scaled sprite. Godot's premultiplied
alpha, Bevy's `AlphaMode::Premultiplied` and SDL's premultiplied blend modes
are the same idea.

The engine never converts pixels between the two: the game multiplies, once,
when it loads them, rounding as its pictures expect.

## Use it

The function premultiplies decoded pixels, rounding down, and creates an image
that sprites sample linearly.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-alpha-mode -->

```rust
/// A smoothly scaled sprite from straight RGBA pixels: their colors are
/// multiplied by alpha once, here, so linear sampling never mixes in the
/// color a transparent pixel holds.
pub fn smooth_sprite_image(
    ctx: &mut FrameContext<'_>,
    width: u32,
    height: u32,
    mut rgba: Vec<u8>,
) -> anyhow::Result<Image> {
    for pixel in rgba.chunks_exact_mut(4) {
        let alpha = u16::from(pixel[3]);
        for channel in &mut pixel[..3] {
            // Rounded down; round as the pictures' source expects.
            *channel = (u16::from(*channel) * alpha / 255) as u8;
        }
    }
    let data =
        ImageData::premultiplied_rgba8(width, height, rgba)?.with_filter(TextureFilter::Linear);
    assert_eq!(data.alpha_mode(), AlphaMode::Premultiplied);
    ctx.renderer.create_image(data)
}
```
<!-- END COMPILED: reference-alpha-mode -->

<a id="api-engine-3a-3aAlphaMode"></a>

## API: `engine::AlphaMode`

```rust
enum AlphaMode
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L97)

Available in the checked configurations: libretro, native, wasm.

How a full-color texture's red, green and blue relate to its alpha (ADR
0062).

The renderer blends premultiplied color whatever the texture holds (ADR
0032): a straight texel is multiplied by its alpha as it is drawn, and a
premultiplied one is drawn as it is. Every blend mode, tint and color
transform gives the same result for either, where the colors agree.

What differs is sampling between texels. A linear sample of
premultiplied texels weighs each texel's color by its alpha, so a
transparent texel adds nothing; a sample of straight texels mixes in the
color a transparent texel happens to hold, and a fringe of it shows
around a smoothly scaled sprite. Godot's premultiplied-alpha import and
blend mode, Bevy's `AlphaMode::Premultiplied` and SDL's
`SDL_BLENDMODE_BLEND_PREMULTIPLIED` are the same idea.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::AlphaMode::Premultiplied](#api-engine-3a-3aAlphaMode-3a-3aPremultiplied) | <code>Premultiplied</code> | Colors already multiplied by their alpha, so no channel exceeds its alpha and a fully transparent texel is all zero. |
| [engine::AlphaMode::Straight](#api-engine-3a-3aAlphaMode-3a-3aStraight) | <code>Straight</code> | Colors as they are seen, independent of alpha: what PNG and most image files hold. |

<a id="api-engine-3a-3aAlphaMode-3a-3aPremultiplied"></a>

#### `engine::AlphaMode::Premultiplied`

```rust
Premultiplied
```

Colors already multiplied by their alpha, so no channel exceeds its
alpha and a fully transparent texel is all zero.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L104)

<a id="api-engine-3a-3aAlphaMode-3a-3aStraight"></a>

#### `engine::AlphaMode::Straight`

```rust
Straight
```

Colors as they are seen, independent of alpha: what PNG and most
image files hold.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L101)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::AlphaMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::AlphaMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::AlphaMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::AlphaMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::AlphaMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::AlphaMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::AlphaMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::AlphaMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::AlphaMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::AlphaMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::AlphaMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::AlphaMode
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

Related types: [ImageData](/reference/image-data/), [TextureFilter](/reference/texture-filter/), [BitmapFontPageData](/reference/bitmap-font-page-data/), [BlendMode](/reference/blend-mode/).
