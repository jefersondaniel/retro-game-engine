+++
title = "ViewportConfig"
[extra]
generated_by = "docs-generator"
+++

`ViewportConfig` defines the renderer's logical coordinate size and how that content fits a physical output. It lets gameplay use a consistent coordinate system while windows and browser canvases change dimensions.

Letterbox preserves aspect ratio, IntegerScale prefers whole-number scaling with a fractional fallback when necessary, and Stretch fills the output independently on each axis. Runtime changes validate against backend limits and affect later pointer sampling, not the snapshot already supplied to this frame.

## Use it

Change the renderer viewport during a callback. The physical output is still owned by the host; this helper does not resize a window.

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

<a id="api-engine-3a-3aViewportConfig"></a>

## API: `engine::ViewportConfig`

```rust
struct ViewportConfig
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L157)

Available in the checked configurations: libretro, native, wasm.

Singleton logical viewport and host projection intent.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::ViewportConfig::field::projection](#api-engine-3a-3aViewportConfig-3a-3afield-3a-3aprojection) | <code>projection: engine::Projection</code> | Host-owned fit policy for presenting the logical scene. |
| [engine::ViewportConfig::field::size](#api-engine-3a-3aViewportConfig-3a-3afield-3a-3asize) | <code>size: engine::UVec2</code> | Logical game-space size in pixels/units. |
| [engine::ViewportConfig::integer_scale](#api-engine-3a-3aViewportConfig-3a-3ainteger-5fscale) | <code>const fn integer_scale(size: engine::UVec2) -&gt; Self</code> | Prefers the largest fitting whole-number scale; when output is smaller than the logical size it uses the documented fractional fallback. |
| [engine::ViewportConfig::letterbox](#api-engine-3a-3aViewportConfig-3a-3aletterbox) | <code>const fn letterbox(size: engine::UVec2) -&gt; Self</code> | Constructs aspect-preserving fitting with bars where output and logical aspect ratios differ. Pointer mapping rejects locations outside the content area. |
| [engine::ViewportConfig::offscreen_fit](#api-engine-3a-3aViewportConfig-3a-3aoffscreen-5ffit) | <code>fn offscreen_fit(self, resolution: engine::RenderResolution, frame_image: engine::FrameImage, physical_output_size: engine::UVec2) -&gt; core::option::Option&lt;engine::ProjectionFit&gt;</code> | The projection fit of the offscreen image a frame is drawn into for this output, whose physical size is the image's size. `None` when the frame goes straight to the output. It always fills the image: bars belong to the output. `Output` has an image only under `FrameImage::Kept`, which `Renderer::required_frame_image` gives while frames aren't cleared: the size the frame covers on the output, copied 1:1. |
| [engine::ViewportConfig::stretch](#api-engine-3a-3aViewportConfig-3a-3astretch) | <code>const fn stretch(size: engine::UVec2) -&gt; Self</code> | Constructs independent horizontal/vertical fitting that fills the output. Shapes may appear stretched when aspect ratios differ. |
| [engine::ViewportConfig::with_projection](#api-engine-3a-3aViewportConfig-3a-3awith-5fprojection) | <code>const fn with_projection(self, projection: engine::Projection) -&gt; Self</code> | Changes fitting policy while preserving logical size. Input mapping uses the applied viewport in later host samples. |
| [engine::ViewportConfig::with_size](#api-engine-3a-3aViewportConfig-3a-3awith-5fsize) | <code>const fn with_size(self, size: engine::UVec2) -&gt; Self</code> | Changes the requested logical dimensions while preserving projection. Applying it through Renderer validates nonzero size and active limits. |

<a id="api-engine-3a-3aViewportConfig-3a-3afield-3a-3aprojection"></a>

#### `engine::ViewportConfig::field::projection`

```rust
projection: engine::Projection
```

Host-owned fit policy for presenting the logical scene.

Policy fitting this logical rectangle into the host's physical output; the policy does not itself change the logical size.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L161)

<a id="api-engine-3a-3aViewportConfig-3a-3afield-3a-3asize"></a>

#### `engine::ViewportConfig::field::size`

```rust
size: engine::UVec2
```

Logical game-space size in pixels/units.

Logical coordinate width and height. Both must be nonzero and within the active renderer limit before a runtime change can apply.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L159)

<a id="api-engine-3a-3aViewportConfig-3a-3ainteger-5fscale"></a>

#### `engine::ViewportConfig::integer_scale`

```rust
const fn integer_scale(size: engine::UVec2) -> Self
```

Implementation bounds:

```rust
impl engine::ViewportConfig
```

Prefers the largest fitting whole-number scale; when output is smaller than the logical size it uses the documented fractional fallback.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L181)

<a id="api-engine-3a-3aViewportConfig-3a-3aletterbox"></a>

#### `engine::ViewportConfig::letterbox`

```rust
const fn letterbox(size: engine::UVec2) -> Self
```

Implementation bounds:

```rust
impl engine::ViewportConfig
```

Constructs aspect-preserving fitting with bars where output and logical aspect ratios differ. Pointer mapping rejects locations outside the content area.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L174)

<a id="api-engine-3a-3aViewportConfig-3a-3aoffscreen-5ffit"></a>

#### `engine::ViewportConfig::offscreen_fit`

```rust
fn offscreen_fit(self, resolution: engine::RenderResolution, frame_image: engine::FrameImage, physical_output_size: engine::UVec2) -> core::option::Option<engine::ProjectionFit>
```

Implementation bounds:

```rust
impl engine::ViewportConfig
```

The projection fit of the offscreen image a frame is drawn into for
this output, whose physical size is the image's size. `None` when the
frame goes straight to the output. It always fills the image: bars
belong to the output. `Output` has an image only under
`FrameImage::Kept`, which `Renderer::required_frame_image` gives while
frames aren't cleared: the size the frame covers on the output, copied
1:1.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L236)

<a id="api-engine-3a-3aViewportConfig-3a-3astretch"></a>

#### `engine::ViewportConfig::stretch`

```rust
const fn stretch(size: engine::UVec2) -> Self
```

Implementation bounds:

```rust
impl engine::ViewportConfig
```

Constructs independent horizontal/vertical fitting that fills the output. Shapes may appear stretched when aspect ratios differ.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L188)

<a id="api-engine-3a-3aViewportConfig-3a-3awith-5fprojection"></a>

#### `engine::ViewportConfig::with_projection`

```rust
const fn with_projection(self, projection: engine::Projection) -> Self
```

Implementation bounds:

```rust
impl engine::ViewportConfig
```

Changes fitting policy while preserving logical size. Input mapping uses the applied viewport in later host samples.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L200)

<a id="api-engine-3a-3aViewportConfig-3a-3awith-5fsize"></a>

#### `engine::ViewportConfig::with_size`

```rust
const fn with_size(self, size: engine::UVec2) -> Self
```

Implementation bounds:

```rust
impl engine::ViewportConfig
```

Changes the requested logical dimensions while preserving projection. Applying it through Renderer validates nonzero size and active limits.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L195)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::ViewportConfig::impl::core::default::Default::default](#api-engine-3a-3aViewportConfig-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault) | <code>fn default() -&gt; Self</code> | Uses a 640×480 logical viewport with Letterbox fitting. Renderer application still validates its active dimension caps. |

<a id="api-engine-3a-3aViewportConfig-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault"></a>

#### `engine::ViewportConfig::impl::core::default::Default::default`

```rust
fn default() -> Self
```

Implementation bounds:

```rust
impl core::default::Default for engine::ViewportConfig
```

Uses a 640×480 logical viewport with Letterbox fitting. Renderer application still validates its active dimension caps.

[Trait documentation: `core::default::Default`](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/viewport.rs#L165)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::ViewportConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::ViewportConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::ViewportConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::ViewportConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::ViewportConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::ViewportConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::ViewportConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::ViewportConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::ViewportConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::ViewportConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::ViewportConfig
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

Related types: [Projection](/reference/projection/), [InvalidLogicalViewport](/reference/invalid-logical-viewport/), [Renderer](/reference/renderer/).

[Viewport and projection](/concepts/viewport-projection/) explains fitting and pointer mapping. [Logical Viewport](/examples/logical-viewport/) demonstrates runtime changes.
