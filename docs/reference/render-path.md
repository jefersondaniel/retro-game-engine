+++
title = "RenderPath"
+++

`RenderPath` is a coarse label describing the rendering path used for an observed frame. DynamicVertex describes the current dynamic-buffer path; Advanced is reserved for future host-selected behavior.

It is diagnostic output rather than a request to switch renderer implementation. Do not treat the presence of an enum variant as evidence that an advanced backend path or performance guarantee is implemented.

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

<!-- API: engine::RenderPath -->

## Continue

Related types: [RenderStats](/reference/render-stats/), [RenderPrimitiveStats](/reference/render-primitive-stats/).

[Mutations and diagnostics](/concepts/typed-mutations-diagnostics/) explains counters. [Resource lifetime](/concepts/resource-lifetime/) explains stale handles and cleanup.
