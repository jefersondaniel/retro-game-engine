+++
title = "RenderPrimitiveStats"
+++

`RenderPrimitiveStats` separates extracted quad and mesh counts from the total. Text can contribute multiple quads, so primitive counts are not the same as the number of retained items your game created.

The total currently equals quads plus meshes, but remains the all-primitives field if more kinds appear later. Read it through RenderStats alongside upload and draw-call counts to distinguish scene complexity from batching effects.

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
    match stats.path {
        engine::RenderPath::DynamicVertex => println!(
            "{} primitives, {} draws",
            primitives.total, stats.draw_calls
        ),
        engine::RenderPath::Advanced => println!("host selected another render path"),
    }
    stats
}
```
<!-- END COMPILED: reference-stats -->

<!-- API: engine::RenderPrimitiveStats -->

## Continue

Related types: [ResourceStatus](/reference/resource-status/), [StaleHandle](/reference/stale-handle/), [HandleKind](/reference/handle-kind/), [RenderStats](/reference/render-stats/).

[Mutations and diagnostics](/concepts/typed-mutations-diagnostics/) explains counters. [Resource lifetime](/concepts/resource-lifetime/) explains stale handles and cleanup.
