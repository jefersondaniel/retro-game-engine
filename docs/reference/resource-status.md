+++
title = "ResourceStatus"
+++

`ResourceStatus` is the coarse readiness vocabulary for owner-managed resources. Loading, Installing, Ready and Failed distinguish I/O completion from subsystem usability; these stages are not interchangeable for draw or playback readiness.

Owner queries may return a StaleHandle error rather than the Stale enum value for invalid handles. Do not wait for Stale as a polling transition. Generic AssetReadiness is often more convenient when the next step needs the actual data or shared error.

## Use it

Read the owner's actual status or previous-frame statistics. Handle query errors separately from a resource's stored failure state.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-atlas -->

```rust
pub struct AtlasFrame {
    pub atlas: Atlas,
    pub region: AtlasRegion,
}
pub fn atlas_frame(ctx: &mut FrameContext<'_>, sheet: Image) -> anyhow::Result<AtlasFrame> {
    let atlas = ctx.renderer.create_atlas(sheet)?;
    let region = ctx
        .renderer
        .atlas_region(&atlas, AtlasRegionRect::new(0, 0, 16, 16)?)?;
    match ctx.renderer.atlas_region_status(region)? {
        ResourceStatus::Failed => eprintln!("{:?}", ctx.renderer.atlas_region_error(region)?),
        _ => {} // Pending regions can already be assigned to retained sprites.
    }
    Ok(AtlasFrame { atlas, region })
}
```
<!-- END COMPILED: reference-atlas -->

<!-- API: engine::ResourceStatus -->

## Continue

Related types: [StaleHandle](/reference/stale-handle/), [HandleKind](/reference/handle-kind/), [RenderStats](/reference/render-stats/), [RenderPrimitiveStats](/reference/render-primitive-stats/).

[Mutations and diagnostics](/concepts/typed-mutations-diagnostics/) explains counters. [Resource lifetime](/concepts/resource-lifetime/) explains stale handles and cleanup.
