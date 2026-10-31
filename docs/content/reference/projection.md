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



## Render resolution

`RenderResolution` has two values. `RenderResolution::Output`, the default,
rasterizes at the output's physical resolution, so rotated or scaled sprites
and TrueType text stay smooth on large screens.
`RenderResolution::Logical` (in `GameConfig::render_resolution`, or
`Renderer::set_render_resolution` at run time) renders each frame at the
logical size instead and scales it up with nearest filtering, the look of
low-resolution games; every host then shows the same pixels. Libretro always
renders at the logical size. Pair it with `Projection::IntegerScale` so every
logical pixel gets the same number of screen pixels.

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
| [engine::RenderResolution::Logical](#api-engine-3a-3aRenderResolution-3a-3aLogical) | <code>Logical</code> | Draw at the logical size into an offscreen image, then scale that image to the output with nearest filtering, as low-resolution games did. Every host then shows the same pixels (libretro always renders at the logical size). Pair with `Projection::IntegerScale` for evenly sized pixels. |
| [engine::RenderResolution::Output](#api-engine-3a-3aRenderResolution-3a-3aOutput) | <code>Output</code> | Draw straight to the output at its physical resolution: rotated, scaled, and fractionally placed sprites and TrueType text stay smooth on large displays. |

<a id="api-engine-3a-3aRenderResolution-3a-3aLogical"></a>

#### `engine::RenderResolution::Logical`

```rust
Logical
```

Draw at the logical size into an offscreen image, then scale that
image to the output with nearest filtering, as low-resolution games
did. Every host then shows the same pixels (libretro always renders
at the logical size). Pair with `Projection::IntegerScale` for evenly
sized pixels.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L36)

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

Related types: [ViewportConfig](/reference/viewport-config/), [InvalidLogicalViewport](/reference/invalid-logical-viewport/), [Renderer](/reference/renderer/).

[Viewport and projection](/concepts/viewport-projection/) explains fitting and pointer mapping. [Logical Viewport](/examples/logical-viewport/) demonstrates runtime changes.
