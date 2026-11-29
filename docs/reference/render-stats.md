+++
title = "RenderStats"
+++

`RenderStats` describes the last frame drawn, in `ctx.render_stats`: how many sprites, letters and meshes were drawn and in how many draw calls, what was copied to the GPU, how many layers were reused or rebuilt, and how many items were skipped because they could not be seen (`culled_items`). Use it to find out what a scene costs and whether a change made it cheaper; [Performance](@/advanced/batching-performance.md#measure-with-render-stats) explains how to read each number.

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

<!-- API: engine::RenderStats -->

## Continue

Related types: [ResourceStatus](@/reference/resource-status.md), [StaleHandle](@/reference/stale-handle.md), [HandleKind](@/reference/handle-kind.md), [RenderPrimitiveStats](@/reference/render-primitive-stats.md).

[Performance](@/advanced/batching-performance.md#measure-with-render-stats) explains each counter and what to do about it. [Resource lifetime](@/concepts/resource-lifetime.md) explains stale handles and cleanup.
