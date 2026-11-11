+++
title = "RenderStats"
[extra]
generated_by = "docs-generator"
+++

`RenderStats` describes the last frame drawn, in `ctx.render_stats`: how many sprites, letters and meshes were drawn and in how many draw calls, what was copied to the GPU, how many layers were reused or rebuilt, and how many items were skipped because they could not be seen (`culled_items`). Use it to find out what a scene costs and whether a change made it cheaper; [Performance](/advanced/batching-performance/#measure-with-render-stats) explains how to read each number.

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
| [engine::RenderStats::field::deferred_texture_uploads](#api-engine-3a-3aRenderStats-3a-3afield-3a-3adeferred-5ftexture-5fuploads) | <code>deferred_texture_uploads: u32</code> | Number of prewarm uploads deferred to a later frame by the per-frame upload budget. What a frame draws is never deferred: it uploads that frame, over the budget if it must (ADR 0069). Loading screens should ask `Renderer::has_pending_work` instead, which also covers sources still loading and requests made this frame. |
| [engine::RenderStats::field::draw_calls](#api-engine-3a-3aRenderStats-3a-3afield-3a-3adraw-5fcalls) | <code>draw_calls: u32</code> | Number of backend draw calls submitted for the render attempt. |
| [engine::RenderStats::field::layers_rebuilt](#api-engine-3a-3aRenderStats-3a-3afield-3a-3alayers-5frebuilt) | <code>layers_rebuilt: u32</code> | Layers built again this frame because an item on them, or a picture they show, changed. Changing one item rebuilds its whole layer; moving the layer itself with `set_layer_transform` does not. |
| [engine::RenderStats::field::layers_reused](#api-engine-3a-3aRenderStats-3a-3afield-3a-3alayers-5freused) | <code>layers_reused: u32</code> | Layers drawn from what an earlier frame built, because nothing on them changed; they cost almost nothing. Layers that share a priority with another layer can count as several parts. |
| [engine::RenderStats::field::primitive_counts](#api-engine-3a-3aRenderStats-3a-3afield-3a-3aprimitive-5fcounts) | <code>primitive_counts: engine::RenderPrimitiveStats</code> | What the render attempt drew. |
| [engine::RenderStats::field::resident_texture_bytes](#api-engine-3a-3aRenderStats-3a-3afield-3a-3aresident-5ftexture-5fbytes) | <code>resident_texture_bytes: u64</code> | Bytes of GPU texture memory resident after the render, counted per format (an index texel is one byte). Hosts keep it under a resident budget by evicting the least recently drawn textures (ADR 0030). |
| [engine::RenderStats::field::texture_bytes_over_upload_budget](#api-engine-3a-3aRenderStats-3a-3afield-3a-3atexture-5fbytes-5fover-5fupload-5fbudget) | <code>texture_bytes_over_upload_budget: u64</code> | Bytes the textures this frame draws uploaded beyond the per-frame upload budget, which they may so that nothing drawn is missing. 0 when the budget held them; a frame that went over may have taken longer. |
| [engine::RenderStats::field::texture_uploads](#api-engine-3a-3aRenderStats-3a-3afield-3a-3atexture-5fuploads) | <code>texture_uploads: u32</code> | Pictures copied to the GPU in this frame: pictures drawn for the first time, and pictures that changed. 0 on most frames. |
| [engine::RenderStats::field::uploaded_texture_bytes](#api-engine-3a-3aRenderStats-3a-3afield-3a-3auploaded-5ftexture-5fbytes) | <code>uploaded_texture_bytes: u64</code> | Bytes those copies sent. A picture that changed in place sends only what changed: a picture added to an atlas page, a palette's row, a letter of text shown for the first time (ADR 0045). |
| [engine::RenderStats::field::uploaded_vertex_bytes](#api-engine-3a-3aRenderStats-3a-3afield-3a-3auploaded-5fvertex-5fbytes) | <code>uploaded_vertex_bytes: u32</code> | Bytes of shape data (the corners of sprites, letters and meshes) sent to the GPU. A layer that changed sends only itself, and layers that did not change send nothing, so this is 0 when nothing changed or only layers moved (ADR 0044, ADR 0052). |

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/stats.rs#L59)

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/stats.rs#L78)

<a id="api-engine-3a-3aRenderStats-3a-3afield-3a-3adeferred-5ftexture-5fuploads"></a>

#### `engine::RenderStats::field::deferred_texture_uploads`

```rust
deferred_texture_uploads: u32
```

Number of prewarm uploads deferred to a later frame by the per-frame
upload budget. What a frame draws is never deferred: it uploads that
frame, over the budget if it must (ADR 0069). Loading screens should ask
`Renderer::has_pending_work` instead, which also covers sources still
loading and requests made this frame.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/stats.rs#L49)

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

Layers built again this frame because an item on them, or a picture
they show, changed. Changing one item rebuilds its whole layer;
moving the layer itself with `set_layer_transform` does not.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/stats.rs#L72)

<a id="api-engine-3a-3aRenderStats-3a-3afield-3a-3alayers-5freused"></a>

#### `engine::RenderStats::field::layers_reused`

```rust
layers_reused: u32
```

Layers drawn from what an earlier frame built, because nothing on
them changed; they cost almost nothing. Layers that share a priority
with another layer can count as several parts.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/stats.rs#L68)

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/stats.rs#L57)

<a id="api-engine-3a-3aRenderStats-3a-3afield-3a-3atexture-5fbytes-5fover-5fupload-5fbudget"></a>

#### `engine::RenderStats::field::texture_bytes_over_upload_budget`

```rust
texture_bytes_over_upload_budget: u64
```

Bytes the textures this frame draws uploaded beyond the per-frame
upload budget, which they may so that nothing drawn is missing. 0 when
the budget held them; a frame that went over may have taken longer.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/stats.rs#L53)

<a id="api-engine-3a-3aRenderStats-3a-3afield-3a-3atexture-5fuploads"></a>

#### `engine::RenderStats::field::texture_uploads`

```rust
texture_uploads: u32
```

Pictures copied to the GPU in this frame: pictures drawn for the
first time, and pictures that changed. 0 on most frames.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/stats.rs#L39)

<a id="api-engine-3a-3aRenderStats-3a-3afield-3a-3auploaded-5ftexture-5fbytes"></a>

#### `engine::RenderStats::field::uploaded_texture_bytes`

```rust
uploaded_texture_bytes: u64
```

Bytes those copies sent. A picture that changed in place sends only
what changed: a picture added to an atlas page, a palette's row, a
letter of text shown for the first time (ADR 0045).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/stats.rs#L43)

<a id="api-engine-3a-3aRenderStats-3a-3afield-3a-3auploaded-5fvertex-5fbytes"></a>

#### `engine::RenderStats::field::uploaded_vertex_bytes`

```rust
uploaded_vertex_bytes: u32
```

Bytes of shape data (the corners of sprites, letters and meshes)
sent to the GPU. A layer that changed sends only itself, and layers
that did not change send nothing, so this is 0 when nothing changed
or only layers moved (ADR 0044, ADR 0052).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/stats.rs#L64)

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

[Performance](/advanced/batching-performance/#measure-with-render-stats) explains each counter and what to do about it. [Resource lifetime](/concepts/resource-lifetime/) explains stale handles and cleanup.
