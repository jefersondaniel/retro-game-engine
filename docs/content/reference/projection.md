+++
title = "Projection"
[extra]
generated_by = "docs-generator"
+++

`Projection` selects the policy for fitting logical content to physical pixels. It makes the choice between preserved aspect ratio, crisp integer enlargement and full-area stretching explicit in startup or runtime viewport configuration.

Projection does not change the game's logical positions or create a camera. Letterbox bars and output scaling also affect pointer mapping, which the host applies when building the next sampled input snapshot.

## Use it

The integer-scale constructor selects Projection::IntegerScale while supplying a logical size. Use the other ViewportConfig constructors for alternative fitting policies.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-viewport -->

```rust
pub fn resize_logical(ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
    ctx.renderer
        .set_logical_viewport(ViewportConfig::integer_scale(uvec2(320, 180)))?;
    // Input was sampled before this callback; the next frame uses the new fit.
    Ok(())
}
```
<!-- END COMPILED: reference-viewport -->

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

`RenderResolution` has three values. `RenderResolution::Output`, the default,
rasterizes at the output's physical resolution, so rotated or scaled sprites
and TrueType text stay smooth on large screens.
`RenderResolution::Logical` (in `GameConfig::render_resolution`, or
`Renderer::set_render_resolution` at run time) renders each frame at the
logical size instead and scales it up with nearest filtering, the look of
low-resolution games; every host then shows the same pixels. Libretro draws
at its own output size instead: the logical size unless the screen is smaller
or its core option "Output size" caps it. Pair it with `Projection::IntegerScale` so every
logical pixel gets the same number of screen pixels.
`RenderResolution::LogicalCapped` also draws offscreen, but limits the image to
what the output shows, so a screen smaller than the logical size sets its size.
`PresentFilter` (`GameConfig::present_filter`,
`Renderer::set_present_filter`) chooses nearest or linear scaling of the image.
In a browser, under `Letterbox` and `Stretch`, the canvas's backing store is
kept at about the logical size and the browser scales it onto the page, with
the canvas's `image-rendering` set from the filter (`pixelated` or `auto`);
a cleared frame that the image would only copy 1:1 is drawn straight onto the
canvas.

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
| [engine::RenderResolution::Logical](#api-engine-3a-3aRenderResolution-3a-3aLogical) | <code>Logical</code> | Draw at the logical size into an offscreen image, then scale that image to the output with nearest filtering, as low-resolution games did. Every host then shows the same pixels (libretro ignores this and draws at its own output size, which is the logical size unless the screen is smaller or a core option caps it, ADR 0100). Pair with `Projection::IntegerScale` for evenly sized pixels. |
| [engine::RenderResolution::LogicalCapped](#api-engine-3a-3aRenderResolution-3a-3aLogicalCapped) | <code>LogicalCapped</code> | Draw into an offscreen image, like `Logical`, but never with more pixels than the output shows: a screen smaller than the logical size sets the image's size. Larger screens get `Logical`'s image, scaled up; smaller ones an image copied 1:1 (ADR 0049). |
| [engine::RenderResolution::Output](#api-engine-3a-3aRenderResolution-3a-3aOutput) | <code>Output</code> | Draw straight to the output at its physical resolution: rotated, scaled, and fractionally placed sprites and TrueType text stay smooth on large displays. |

<a id="api-engine-3a-3aRenderResolution-3a-3aLogical"></a>

#### `engine::RenderResolution::Logical`

```rust
Logical
```

Draw at the logical size into an offscreen image, then scale that
image to the output with nearest filtering, as low-resolution games
did. Every host then shows the same pixels (libretro ignores this and
draws at its own output size, which is the logical size unless the
screen is smaller or a core option caps it, ADR 0100). Pair with
`Projection::IntegerScale` for evenly sized pixels.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L37)

<a id="api-engine-3a-3aRenderResolution-3a-3aLogicalCapped"></a>

#### `engine::RenderResolution::LogicalCapped`

```rust
LogicalCapped
```

Draw into an offscreen image, like `Logical`, but never with more
pixels than the output shows: a screen smaller than the logical size
sets the image's size. Larger screens get `Logical`'s image, scaled
up; smaller ones an image copied 1:1 (ADR 0049).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L42)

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L94)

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L99)

<a id="api-engine-3a-3aPresentFilter-3a-3aNearest"></a>

#### `engine::PresentFilter::Nearest`

```rust
Nearest
```

Hard pixels. A fractional scale gives uneven pixel sizes.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L97)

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

`ClearMode::Always`, the default, starts every frame from the clear color.
`ClearMode::Never` (`Renderer::set_clear_mode`) draws each frame over the one
before, for trails or pictures painted over several frames. Screens keep
nothing between frames, so those frames go into the offscreen image, which
the engine keeps. `Logical` and `LogicalCapped` have it anyway, except that
in a browser a cleared frame the image would only copy 1:1 goes straight to
the canvas; `Output` and libretro use one while clearing stops, starting from
the clear color, and copy it to the screen each frame. `FrameImage::Kept`
(`Renderer::set_frame_image`) puts cleared frames in it too, so the first
`Never` frame draws over the frame before on every host.
`Renderer::repeat_frame` shows the last frame again instead of drawing it,
under either clear mode: for frames in which a game changed nothing, and for
frames it isn't ready to show yet. Only an image that holds the last frame
can show it again, so on `Output` and libretro a cleared frame is drawn as
usual unless `FrameImage::Kept` is set. In a browser, a frame that went
straight to the canvas is shown again by the canvas itself, while the canvas
keeps its size and the page wasn't hidden; a present color or `Never` asked
on such a repeated frame shows once the repeats end.

<a id="api-engine-3a-3aClearMode"></a>

## API: `engine::ClearMode`

```rust
enum ClearMode
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L49)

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L52)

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L67)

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L77)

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L86)

<a id="api-engine-3a-3aFrameImage-3a-3aWhenNeeded"></a>

#### `engine::FrameImage::WhenNeeded`

```rust
WhenNeeded
```

Cleared frames go straight to the output where the render resolution
allows; only `ClearMode::Never` frames are drawn into the image.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L81)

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

`Renderer::set_present_color` changes the whole picture as it is shown,
after every layer drew: each channel is multiplied, then added to, as a
screen-wide fade. It never changes the image itself, so a kept image shown
again with `PresentColor::identity()` looks as it was drawn. It is applied in
the copy that already brings the offscreen image to the screen, so it adds
no image or pass there: two uniforms the copy multiplies and adds with, under
the identity too. `Output` and libretro use an image, and a copy each frame,
while it is not the identity; back at the identity they draw straight to the
output again, and the image stays allocated.

<a id="api-engine-3a-3aPresentColor"></a>

## API: `engine::PresentColor`

```rust
struct PresentColor
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L116)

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L139)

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L150)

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L123)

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L155)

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L145)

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L131)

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L163)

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
