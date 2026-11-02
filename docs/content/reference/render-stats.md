+++
title = "RenderStats"
[extra]
generated_by = "docs-generator"
+++

`RenderStats` reports what the host observed in its most recently completed render attempt: drawn primitives, batches, draw calls, upload work, and how many parts of layers were kept from the previous frame or rebuilt. It helps diagnose changes in a scene without exposing GPU objects to game code.

The current callback has not yet been extracted, so these values describe the previous attempt. Skipped or unavailable output may report zeros. Counts are observations, not performance guarantees or controls that a game should use to choose a backend.

## Use it

Read the owner's actual status or previous-frame statistics. Handle query errors separately from a resource's stored failure state.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-stats -->

```rust
pub fn previous_render(ctx: &FrameContext<'_>) -> engine::RenderStats {
    let stats = ctx.render_stats;
    let primitives: engine::RenderPrimitiveStats = stats.primitive_counts;
    println!(
        "{} primitives, {} draws, {} layers rebuilt, {} vertex bytes uploaded",
        primitives.total, stats.draw_calls, stats.layers_rebuilt, stats.uploaded_vertex_bytes
    );
    stats
}
```
<!-- END COMPILED: reference-stats -->

<a id="api-engine-3a-3aRenderStats"></a>

## API: `engine::RenderStats`

```rust
struct RenderStats
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/stats.rs#L30)

Available in the checked configurations: libretro, native, wasm.

Read-only diagnostics for the most recently completed host render attempt.

These fields are observations, not batching controls, performance guarantees,
or backend policy knobs. Host runners may report default zero stats for
skipped unavailable or zero-sized drawable frames.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::RenderStats::field::batches](#api-engine-3a-3aRenderStats-3a-3afield-3a-3abatches) | <code>batches: u32</code> | Number of compatible contiguous batches planned by the host renderer. |
| [engine::RenderStats::field::buffer_uploads](#api-engine-3a-3aRenderStats-3a-3afield-3a-3abuffer-5fuploads) | <code>buffer_uploads: u32</code> | Number of backend buffer upload actions applied during the render attempt. |
| [engine::RenderStats::field::culled_items](#api-engine-3a-3aRenderStats-3a-3afield-3a-3aculled-5fitems) | <code>culled_items: u32</code> | Items not drawn because nothing of them can show: they lie outside the screen or their clip, or their clips leave nothing (ADR 0046). On layers whose transform the GPU applies, items up to half a screen beyond the edges are still drawn and not counted, so the layer can move without being extracted again. Hidden items are not counted. |
| [engine::RenderStats::field::deferred_texture_uploads](#api-engine-3a-3aRenderStats-3a-3afield-3a-3adeferred-5ftexture-5fuploads) | <code>deferred_texture_uploads: u32</code> | Number of textures whose upload was deferred to a later frame by the host's per-frame upload budget, prewarm requests included. Draws using them were skipped. Loading screens should ask `Renderer::has_pending_work` instead, which also covers sources still loading and requests made this frame. |
| [engine::RenderStats::field::draw_calls](#api-engine-3a-3aRenderStats-3a-3afield-3a-3adraw-5fcalls) | <code>draw_calls: u32</code> | Number of backend draw calls submitted for the render attempt. |
| [engine::RenderStats::field::layers_rebuilt](#api-engine-3a-3aRenderStats-3a-3afield-3a-3alayers-5frebuilt) | <code>layers_rebuilt: u32</code> | Parts of layers extracted and uploaded again because something in them, or a resource they draw, changed. |
| [engine::RenderStats::field::layers_reused](#api-engine-3a-3aRenderStats-3a-3afield-3a-3alayers-5freused) | <code>layers_reused: u32</code> | Parts of layers (runs of the draw order on one layer) whose geometry was kept from an earlier frame because nothing in them changed. |
| [engine::RenderStats::field::primitive_counts](#api-engine-3a-3aRenderStats-3a-3afield-3a-3aprimitive-5fcounts) | <code>primitive_counts: engine::RenderPrimitiveStats</code> | What the render attempt drew. |
| [engine::RenderStats::field::resident_texture_bytes](#api-engine-3a-3aRenderStats-3a-3afield-3a-3aresident-5ftexture-5fbytes) | <code>resident_texture_bytes: u64</code> | Bytes of GPU texture memory resident after the render, counted per format (an index texel is one byte). Hosts keep it under a resident budget by evicting the least recently drawn textures (ADR 0030). |
| [engine::RenderStats::field::texture_uploads](#api-engine-3a-3aRenderStats-3a-3afield-3a-3atexture-5fuploads) | <code>texture_uploads: u32</code> | Number of backend texture uploads applied during the render attempt. |
| [engine::RenderStats::field::uploaded_texture_bytes](#api-engine-3a-3aRenderStats-3a-3afield-3a-3auploaded-5ftexture-5fbytes) | <code>uploaded_texture_bytes: u64</code> | Bytes of texel data those uploads sent. A texture that changed in place (an image added to an atlas page, a palette row written, a new glyph) sends only the rectangles that changed (ADR 0045). |
| [engine::RenderStats::field::uploaded_vertex_bytes](#api-engine-3a-3aRenderStats-3a-3afield-3a-3auploaded-5fvertex-5fbytes) | <code>uploaded_vertex_bytes: u32</code> | Bytes of vertex data uploaded. Layers that did not change upload nothing, so this is 0 when nothing changed or only layer transforms moved (ADR 0044). |

<a id="api-engine-3a-3aRenderStats-3a-3afield-3a-3abatches"></a>

#### `engine::RenderStats::field::batches`

```rust
batches: u32
```

Number of compatible contiguous batches planned by the host renderer.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/stats.rs#L34)

<a id="api-engine-3a-3aRenderStats-3a-3afield-3a-3abuffer-5fuploads"></a>

#### `engine::RenderStats::field::buffer_uploads`

```rust
buffer_uploads: u32
```

Number of backend buffer upload actions applied during the render attempt.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/stats.rs#L54)

<a id="api-engine-3a-3aRenderStats-3a-3afield-3a-3aculled-5fitems"></a>

#### `engine::RenderStats::field::culled_items`

```rust
culled_items: u32
```

Items not drawn because nothing of them can show: they lie outside
the screen or their clip, or their clips leave nothing (ADR 0046).
On layers whose transform the GPU applies, items up to half a screen
beyond the edges are still drawn and not counted, so the layer can
move without being extracted again. Hidden items are not counted.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/stats.rs#L70)

<a id="api-engine-3a-3aRenderStats-3a-3afield-3a-3adeferred-5ftexture-5fuploads"></a>

#### `engine::RenderStats::field::deferred_texture_uploads`

```rust
deferred_texture_uploads: u32
```

Number of textures whose upload was deferred to a later frame by the
host's per-frame upload budget, prewarm requests included. Draws
using them were skipped. Loading screens should ask
`Renderer::has_pending_work` instead, which also covers sources still
loading and requests made this frame.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/stats.rs#L48)

<a id="api-engine-3a-3aRenderStats-3a-3afield-3a-3adraw-5fcalls"></a>

#### `engine::RenderStats::field::draw_calls`

```rust
draw_calls: u32
```

Number of backend draw calls submitted for the render attempt.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/stats.rs#L36)

<a id="api-engine-3a-3aRenderStats-3a-3afield-3a-3alayers-5frebuilt"></a>

#### `engine::RenderStats::field::layers_rebuilt`

```rust
layers_rebuilt: u32
```

Parts of layers extracted and uploaded again because something in
them, or a resource they draw, changed.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/stats.rs#L64)

<a id="api-engine-3a-3aRenderStats-3a-3afield-3a-3alayers-5freused"></a>

#### `engine::RenderStats::field::layers_reused`

```rust
layers_reused: u32
```

Parts of layers (runs of the draw order on one layer) whose geometry
was kept from an earlier frame because nothing in them changed.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/stats.rs#L61)

<a id="api-engine-3a-3aRenderStats-3a-3afield-3a-3aprimitive-5fcounts"></a>

#### `engine::RenderStats::field::primitive_counts`

```rust
primitive_counts: engine::RenderPrimitiveStats
```

What the render attempt drew.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/stats.rs#L32)

<a id="api-engine-3a-3aRenderStats-3a-3afield-3a-3aresident-5ftexture-5fbytes"></a>

#### `engine::RenderStats::field::resident_texture_bytes`

```rust
resident_texture_bytes: u64
```

Bytes of GPU texture memory resident after the render, counted per
format (an index texel is one byte). Hosts keep it under a resident
budget by evicting the least recently drawn textures (ADR 0030).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/stats.rs#L52)

<a id="api-engine-3a-3aRenderStats-3a-3afield-3a-3atexture-5fuploads"></a>

#### `engine::RenderStats::field::texture_uploads`

```rust
texture_uploads: u32
```

Number of backend texture uploads applied during the render attempt.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/stats.rs#L38)

<a id="api-engine-3a-3aRenderStats-3a-3afield-3a-3auploaded-5ftexture-5fbytes"></a>

#### `engine::RenderStats::field::uploaded_texture_bytes`

```rust
uploaded_texture_bytes: u64
```

Bytes of texel data those uploads sent. A texture that changed in
place (an image added to an atlas page, a palette row written, a new
glyph) sends only the rectangles that changed (ADR 0045).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/stats.rs#L42)

<a id="api-engine-3a-3aRenderStats-3a-3afield-3a-3auploaded-5fvertex-5fbytes"></a>

#### `engine::RenderStats::field::uploaded_vertex_bytes`

```rust
uploaded_vertex_bytes: u32
```

Bytes of vertex data uploaded. Layers that did not change upload
nothing, so this is 0 when nothing changed or only layer transforms
moved (ADR 0044).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/stats.rs#L58)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::RenderStats
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::RenderStats
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::RenderStats
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::RenderStats
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::RenderStats
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::RenderStats
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::RenderStats
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::RenderStats
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::RenderStats
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::RenderStats
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::RenderStats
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

Related types: [ResourceStatus](/reference/resource-status/), [StaleHandle](/reference/stale-handle/), [HandleKind](/reference/handle-kind/), [RenderPrimitiveStats](/reference/render-primitive-stats/).

[Mutations and diagnostics](/concepts/typed-mutations-diagnostics/) explains counters. [Resource lifetime](/concepts/resource-lifetime/) explains stale handles and cleanup.
