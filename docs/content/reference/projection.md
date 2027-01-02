+++
title = "Projection"
[extra]
generated_by = "docs-generator"
+++

Choose a `Projection` to fit the game area into the space the host gives
it. The choice changes where game coordinates land on the screen.
It leaves the camera and the positions of your objects alone.

## Compare three fits {#use-it}

For a 320 × 180 game in an 800 × 600 output, the fit calculation gives
these sizes in physical pixels.

| Projection | Picture | Unused space |
| --- | --- | --- |
| `Letterbox` (default) | 800 × 450 at 2.5× | 75 above and below |
| `IntegerScale` | 640 × 360 at 2× | 80 on each side and 120 above and below |
| `Stretch` | 800 × 600 | None. A circle becomes taller than it is wide. |

`IntegerScale` uses the largest whole multiplier that fits. If even 1×
is too large, it falls back to the letterbox calculation.

Import `engine::prelude::*` and pass your settings to `choose_fit` before
returning them from `Game::config`. To change the fit during play, use
[ViewportConfig](@/reference/viewport-config.md).

<!-- BEGIN COMPILED: choose-fit -->

```rust
pub fn choose_fit(config: &mut GameConfig) {
    config.internal_resolution = uvec2(320, 180);
    config.projection = Projection::IntegerScale;
}
```
<!-- END COMPILED: choose-fit -->

<a id="api-engine-3a-3aProjection"></a>

## API: `engine::Projection`

```rust
enum Projection
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L13)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::Projection::IntegerScale](#api-engine-3a-3aProjection-3a-3aIntegerScale) | <code>IntegerScale</code> | Use the largest whole-number scale that fits, falling back to fractional letterbox below 1x. |
| [engine::Projection::Letterbox](#api-engine-3a-3aProjection-3a-3aLetterbox) | <code>Letterbox</code> | Preserve aspect ratio and center the full logical scene, leaving bars when needed. |
| [engine::Projection::Stretch](#api-engine-3a-3aProjection-3a-3aStretch) | <code>Stretch</code> | Fill the physical output, allowing unequal X/Y scale and aspect-ratio distortion. |

<a id="api-engine-3a-3aProjection-3a-3aIntegerScale"></a>

#### `engine::Projection::IntegerScale`

```rust
IntegerScale
```

Use the largest whole-number scale that fits, falling back to fractional letterbox below 1x.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L18)

<a id="api-engine-3a-3aProjection-3a-3aLetterbox"></a>

#### `engine::Projection::Letterbox`

```rust
Letterbox
```

Preserve aspect ratio and center the full logical scene, leaving bars when needed.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L16)

<a id="api-engine-3a-3aProjection-3a-3aStretch"></a>

#### `engine::Projection::Stretch`

```rust
Stretch
```

Fill the physical output, allowing unequal X/Y scale and aspect-ratio distortion.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L20)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::Projection
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::Projection
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::Projection
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::Projection
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::Projection
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::Projection
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::Projection
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::Projection
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::Projection
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::Projection
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::Projection
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::Projection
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



## Render resolution

Projection sets the space the picture occupies. `RenderResolution`
chooses how many pixels the renderer draws to fill that space.
Set `GameConfig::render_resolution` at startup or call
`Renderer::set_render_resolution` during play.

- `Output` (default) draws at the output resolution. Rotated sprites and
  text can use the extra pixels on a large screen.
- `Logical` draws at the game's size and scales the image for display.
  Pair it with `IntegerScale` for evenly sized pixels when the output is
  large enough.
- `LogicalCapped` also draws into an image, but limits its size to the
  space the picture occupies on a smaller output.

`PresentFilter` chooses nearest (default) or linear filtering when scaling
the image. Set `GameConfig::present_filter` or call
`Renderer::set_present_filter`. Individual pixels can differ between
renderers. Libretro has its own output size and quality options.

In a browser, `Logical` and `LogicalCapped` limit the picture to the
game's logical size with `Stretch` or `Letterbox`. With `Stretch`, the
picture fills the canvas. With `Letterbox`, the canvas keeps the output's
shape, so its pixel count includes the bars. For a 320 × 180 game on a
390 × 844 output, the canvas holds 320 × 693 pixels, nearly four times
as many as the picture alone.

The browser scales the canvas onto the page using `pixelated` or `auto` according to
the filter. When a cleared frame would only need a 1:1 copy, the engine
can draw it straight onto the canvas.

Call this helper from `Game::frame` to switch resolution. It leaves the
projection and filter alone.

<!-- BEGIN COMPILED: reference-render-resolution -->

```rust
/// A display option: chunky pixels at the game's resolution, or smooth
/// rotation and scaling at the screen's.
pub fn set_pixel_perfect(ctx: &mut FrameContext<'_>, pixel_perfect: bool) {
    ctx.renderer.set_render_resolution(if pixel_perfect {
        RenderResolution::Logical
    } else {
        RenderResolution::Output
    });
}
```
<!-- END COMPILED: reference-render-resolution -->

<a id="api-engine-3a-3aRenderResolution"></a>

## API: `engine::RenderResolution`

```rust
enum RenderResolution
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L25)

Available in the checked configurations: libretro, native, wasm.

Where hosts rasterize the scene (ADR 0040).

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::RenderResolution::Logical](#api-engine-3a-3aRenderResolution-3a-3aLogical) | <code>Logical</code> | Draw at the logical size and scale to the output with the selected present filter, nearest by default. Individual pixels can differ between renderers. Libretro uses its own output size and quality. Pair with `Projection::IntegerScale` for evenly sized pixels when the output is large enough for a whole-number scale. |
| [engine::RenderResolution::LogicalCapped](#api-engine-3a-3aRenderResolution-3a-3aLogicalCapped) | <code>LogicalCapped</code> | Draw into an offscreen image, like `Logical`, but never with more pixels than the output shows: a screen smaller than the logical size sets the image's size. Larger screens get `Logical`'s image, scaled up; smaller ones an image copied 1:1 (ADR 0049). |
| [engine::RenderResolution::Output](#api-engine-3a-3aRenderResolution-3a-3aOutput) | <code>Output</code> | Draw straight to the output at its physical resolution: rotated, scaled, and fractionally placed sprites and TrueType text stay smooth on large displays. |

<a id="api-engine-3a-3aRenderResolution-3a-3aLogical"></a>

#### `engine::RenderResolution::Logical`

```rust
Logical
```

Draw at the logical size and scale to the output with the selected
present filter, nearest by default. Individual pixels can differ
between renderers. Libretro uses its own output size and quality.
Pair with `Projection::IntegerScale` for evenly sized pixels when
the output is large enough for a whole-number scale.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L36)

<a id="api-engine-3a-3aRenderResolution-3a-3aLogicalCapped"></a>

#### `engine::RenderResolution::LogicalCapped`

```rust
LogicalCapped
```

Draw into an offscreen image, like `Logical`, but never with more
pixels than the output shows: a screen smaller than the logical size
sets the image's size. Larger screens get `Logical`'s image, scaled
up; smaller ones an image copied 1:1 (ADR 0049).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L41)

<a id="api-engine-3a-3aRenderResolution-3a-3aOutput"></a>

#### `engine::RenderResolution::Output`

```rust
Output
```

Draw straight to the output at its physical resolution: rotated,
scaled, and fractionally placed sprites and TrueType text stay smooth
on large displays.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L30)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::RenderResolution
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::RenderResolution
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::RenderResolution
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::RenderResolution
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::RenderResolution
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::RenderResolution
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::RenderResolution
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::RenderResolution
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::RenderResolution
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::RenderResolution
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::RenderResolution
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::RenderResolution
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



<a id="api-engine-3a-3aPresentFilter"></a>

## API: `engine::PresentFilter`

```rust
enum PresentFilter
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L93)

Available in the checked configurations: libretro, native, wasm.

How hosts scale the offscreen image onto the output, for the render
resolutions that have one. The web host passes it to the browser as the
canvas's `image-rendering` while it lets the compositor do that scaling
(ADR 0084).

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::PresentFilter::Linear](#api-engine-3a-3aPresentFilter-3a-3aLinear) | <code>Linear</code> | Even, soft pixels: each output pixel blends the nearest four. |
| [engine::PresentFilter::Nearest](#api-engine-3a-3aPresentFilter-3a-3aNearest) | <code>Nearest</code> | Hard pixels. A fractional scale gives uneven pixel sizes. |

<a id="api-engine-3a-3aPresentFilter-3a-3aLinear"></a>

#### `engine::PresentFilter::Linear`

```rust
Linear
```

Even, soft pixels: each output pixel blends the nearest four.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L98)

<a id="api-engine-3a-3aPresentFilter-3a-3aNearest"></a>

#### `engine::PresentFilter::Nearest`

```rust
Nearest
```

Hard pixels. A fractional scale gives uneven pixel sizes.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L96)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::PresentFilter
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::PresentFilter
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::PresentFilter
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::PresentFilter
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::PresentFilter
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::PresentFilter
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::PresentFilter
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::PresentFilter
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::PresentFilter
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::PresentFilter
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::PresentFilter
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::PresentFilter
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



## Clear mode

`ClearMode::Always` starts each frame with the clear color by default.
For trails or a picture painted over several frames, use
`Renderer::set_clear_mode` with `ClearMode::Never`. The renderer keeps
an image to draw over. A new or resized image has no old pixels.

To keep a particular frame even when clearing, set
`Renderer::set_frame_image` to `FrameImage::Kept` **before** drawing
that frame. Otherwise, switching to `Never` can start with the clear
color. This is common with `Output`. Libretro may already have an image
if it drew at a larger size and scaled down. Logical resolutions usually
keep an image, except for the direct browser path described above.

`Renderer::repeat_frame` asks to show the last picture for one more
render. Without a saved picture, the host draws as usual. With the
default `Output` and `FrameImage::WhenNeeded` settings, the browser
clears and redraws even if the canvas stays visible at the same size.
If an unfinished frame must stay hidden, set `FrameImage::Kept` before
drawing the frame you want to repeat.

With `Logical` or `LogicalCapped`, the browser can also repeat a frame
drawn directly to the canvas with the identity present color. The canvas
must keep its size and the page must stay visible. Changes to the present
color or a switch to `Never` during such repeats take effect when drawing
resumes.

<a id="api-engine-3a-3aClearMode"></a>

## API: `engine::ClearMode`

```rust
enum ClearMode
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L48)

Available in the checked configurations: libretro, native, wasm.

How each frame starts (ADR 0060). It plays the part of the clear mode
of Godot's `SubViewport`: a game that leaves trails, or builds a picture
over several frames, stops clearing; everything else keeps the default.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::ClearMode::Always](#api-engine-3a-3aClearMode-3a-3aAlways) | <code>Always</code> | Every frame starts from the clear color. |
| [engine::ClearMode::Never](#api-engine-3a-3aClearMode-3a-3aNever) | <code>Never</code> | Every frame starts from the pixels of the frame before, and draws over them. Hosts promise nothing about what a screen keeps between frames, so the frame is drawn into an offscreen image the host keeps, then copied to the output. The first `Never` frame draws over the frame before it when that frame was drawn into the image too: always under `RenderResolution::Logical` and `LogicalCapped` on native hosts, and everywhere while the game asks for `FrameImage::Kept`. The web host draws a cleared frame at those resolutions straight onto the canvas when the image would only be copied 1:1 (ADR 0084), and `Output` and libretro keep no image for cleared frames, except libretro frames drawn larger than the frame and scaled down (core option &quot;Output quality&quot;, ADR 0101). Else the image starts from the clear color. The clear color still fills the bars around the image. |

<a id="api-engine-3a-3aClearMode-3a-3aAlways"></a>

#### `engine::ClearMode::Always`

```rust
Always
```

Every frame starts from the clear color.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L51)

<a id="api-engine-3a-3aClearMode-3a-3aNever"></a>

#### `engine::ClearMode::Never`

```rust
Never
```

Every frame starts from the pixels of the frame before, and draws
over them. Hosts promise nothing about what a screen keeps between
frames, so the frame is drawn into an offscreen image the host keeps,
then copied to the output. The first `Never` frame draws over the
frame before it when that frame was drawn into the image too: always
under `RenderResolution::Logical` and `LogicalCapped` on native hosts,
and everywhere while the game asks for `FrameImage::Kept`. The web
host draws a cleared frame at those resolutions straight onto the
canvas when the image would only be copied 1:1 (ADR 0084), and
`Output` and libretro keep no image for cleared frames, except
libretro frames drawn larger than the frame and scaled down (core
option "Output quality", ADR 0101). Else the image
starts from the clear color. The clear color still fills the bars
around the image.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L66)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::ClearMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::ClearMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::ClearMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::ClearMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::ClearMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::ClearMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::ClearMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::ClearMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::ClearMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::ClearMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::ClearMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::ClearMode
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



<a id="api-engine-3a-3aFrameImage"></a>

## API: `engine::FrameImage`

```rust
enum FrameImage
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L76)

Available in the checked configurations: libretro, native, wasm.

Whether frames that are cleared are drawn into the offscreen image the
host keeps (ADR 0060). It matters where cleared frames don't go through
an image: `Output`, libretro frames drawn at their own size (all but
those "Output quality" draws larger, ADR 0101), and the web host at the
logical resolutions when the image would only be copied 1:1 (ADR 0084). There, the frames
before the first `ClearMode::Never` frame are kept only under `Kept`.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::FrameImage::Kept](#api-engine-3a-3aFrameImage-3a-3aKept) | <code>Kept</code> | Every frame is drawn into the image and kept, so a game that is about to stop clearing keeps the frames before it on every host. Where the render resolution has no image, this costs the image and one copy to the output each frame. |
| [engine::FrameImage::WhenNeeded](#api-engine-3a-3aFrameImage-3a-3aWhenNeeded) | <code>WhenNeeded</code> | Cleared frames go straight to the output where the render resolution allows; only `ClearMode::Never` frames are drawn into the image. |

<a id="api-engine-3a-3aFrameImage-3a-3aKept"></a>

#### `engine::FrameImage::Kept`

```rust
Kept
```

Every frame is drawn into the image and kept, so a game that is about
to stop clearing keeps the frames before it on every host. Where the
render resolution has no image, this costs the image and one copy to
the output each frame.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L85)

<a id="api-engine-3a-3aFrameImage-3a-3aWhenNeeded"></a>

#### `engine::FrameImage::WhenNeeded`

```rust
WhenNeeded
```

Cleared frames go straight to the output where the render resolution
allows; only `ClearMode::Never` frames are drawn into the image.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L80)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::FrameImage
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::FrameImage
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::FrameImage
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::FrameImage
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::FrameImage
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::FrameImage
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::FrameImage
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::FrameImage
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::FrameImage
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::FrameImage
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::FrameImage
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::FrameImage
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



## Present color

Use `Renderer::set_present_color` for a fade across all layers. At
presentation the renderer multiplies each color channel and then adds
an offset. The stored pixels stay unchanged. Repeat a kept image with
`PresentColor::identity()` to restore its original colors.

When the renderer already copies an image to the screen, it applies
the color in that pass. With `Output` or libretro, a nonidentity color
requires an image and a copy each frame. Returning to the identity
allows direct drawing again. The image stays allocated.

<a id="api-engine-3a-3aPresentColor"></a>

## API: `engine::PresentColor`

```rust
struct PresentColor
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L115)

Available in the checked configurations: libretro, native, wasm.

A color change applied to the whole picture as hosts show it, after
every layer drew (ADR 0060): each channel of the offscreen image is
multiplied by `multiply`, then `add` is added and the result clamped to
zero through one. It changes only what is shown, never the image itself,
so a frame shown again (`Renderer::repeat_frame`) under the identity shows
the image as it was drawn. Alpha is untouched.

It is applied in the copy that already brings the image to the output, so
it adds no image or pass there: the copy multiplies and adds with two
uniforms, under the identity too. Hosts that would draw straight to the
output keep an image, and copy it each frame, while it is not the
identity (`Renderer::required_frame_image`); back at the identity they
draw straight to the output again, and the image stays allocated.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::PresentColor::add](#api-engine-3a-3aPresentColor-3a-3aadd) | <code>const fn add(self, color: engine::Color) -&gt; Self</code> | Adds `color`'s channels after the multiply, its alpha unused. |
| [engine::PresentColor::add_color](#api-engine-3a-3aPresentColor-3a-3aadd-5fcolor) | <code>const fn add_color(self) -&gt; engine::Color</code> | The color added after the multiply. |
| [engine::PresentColor::identity](#api-engine-3a-3aPresentColor-3a-3aidentity) | <code>const fn identity() -&gt; Self</code> | Shows the picture as it was drawn. The default. |
| [engine::PresentColor::is_identity](#api-engine-3a-3aPresentColor-3a-3ais-5fidentity) | <code>fn is_identity(self) -&gt; bool</code> | Whether this changes nothing. |
| [engine::PresentColor::multiply_color](#api-engine-3a-3aPresentColor-3a-3amultiply-5fcolor) | <code>const fn multiply_color(self) -&gt; engine::Color</code> | The color every shown channel is multiplied by. |
| [engine::PresentColor::tint](#api-engine-3a-3aPresentColor-3a-3atint) | <code>const fn tint(color: engine::Color) -&gt; Self</code> | Multiplies every shown channel by `color`'s, its alpha unused. |

<a id="api-engine-3a-3aPresentColor-3a-3aadd"></a>

#### `engine::PresentColor::add`

```rust
const fn add(self, color: engine::Color) -> Self
```

Implementation bounds:

```rust
impl engine::PresentColor
```

Adds `color`'s channels after the multiply, its alpha unused.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L138)

<a id="api-engine-3a-3aPresentColor-3a-3aadd-5fcolor"></a>

#### `engine::PresentColor::add_color`

```rust
const fn add_color(self) -> engine::Color
```

Implementation bounds:

```rust
impl engine::PresentColor
```

The color added after the multiply.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L149)

<a id="api-engine-3a-3aPresentColor-3a-3aidentity"></a>

#### `engine::PresentColor::identity`

```rust
const fn identity() -> Self
```

Implementation bounds:

```rust
impl engine::PresentColor
```

Shows the picture as it was drawn. The default.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L122)

<a id="api-engine-3a-3aPresentColor-3a-3ais-5fidentity"></a>

#### `engine::PresentColor::is_identity`

```rust
fn is_identity(self) -> bool
```

Implementation bounds:

```rust
impl engine::PresentColor
```

Whether this changes nothing.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L154)

<a id="api-engine-3a-3aPresentColor-3a-3amultiply-5fcolor"></a>

#### `engine::PresentColor::multiply_color`

```rust
const fn multiply_color(self) -> engine::Color
```

Implementation bounds:

```rust
impl engine::PresentColor
```

The color every shown channel is multiplied by.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L144)

<a id="api-engine-3a-3aPresentColor-3a-3atint"></a>

#### `engine::PresentColor::tint`

```rust
const fn tint(color: engine::Color) -> Self
```

Implementation bounds:

```rust
impl engine::PresentColor
```

Multiplies every shown channel by `color`'s, its alpha unused.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L130)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::PresentColor::impl::core::default::Default::default](#api-engine-3a-3aPresentColor-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault) | <code>fn default() -&gt; Self</code> | Implementation of [core::default::Default](https://doc.rust-lang.org/stable/core/default/trait.Default.html). |

<a id="api-engine-3a-3aPresentColor-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault"></a>

#### `engine::PresentColor::impl::core::default::Default::default`

```rust
fn default() -> Self
```

Implementation bounds:

```rust
impl core::default::Default for engine::PresentColor
```



[Trait documentation: `core::default::Default`](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L162)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::PresentColor
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::PresentColor
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::PresentColor
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::PresentColor
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::PresentColor
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::PresentColor
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::PresentColor
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::PresentColor
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::PresentColor
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::PresentColor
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

Related types: [ViewportConfig](@/reference/viewport-config.md), [InvalidLogicalViewport](@/reference/invalid-logical-viewport.md), [Renderer](@/reference/renderer.md).

[Viewport and projection](@/concepts/viewport-projection.md) explains fitting and pointer mapping. [Logical Viewport](@/examples/logical-viewport.md) demonstrates runtime changes.
