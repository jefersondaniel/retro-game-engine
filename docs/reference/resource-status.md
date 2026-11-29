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

<!-- BEGIN COMPILED: reference-sprite-sheet -->

```rust
pub struct SheetFrame {
    pub sheet: SpriteSheet,
    pub region: SpriteRegion,
}
pub fn sheet_frame(ctx: &mut FrameContext<'_>, image: Image) -> anyhow::Result<SheetFrame> {
    let sheet = ctx.renderer.create_sprite_sheet(image)?;
    let region = ctx
        .renderer
        .sprite_region(&sheet, SpriteRegionRect::new(0, 0, 16, 16)?)?;
    match ctx.renderer.sprite_region_status(region)? {
        ResourceStatus::Failed => eprintln!("{:?}", ctx.renderer.sprite_region_error(region)?),
        _ => {} // Pending regions can already be assigned to retained sprites.
    }
    Ok(SheetFrame { sheet, region })
}
```
<!-- END COMPILED: reference-sprite-sheet -->

<!-- API: engine::ResourceStatus -->

## Continue

Related types: [StaleHandle](@/reference/stale-handle.md), [HandleKind](@/reference/handle-kind.md), [RenderStats](@/reference/render-stats.md), [RenderPrimitiveStats](@/reference/render-primitive-stats.md).

[Mutations and diagnostics](@/concepts/typed-mutations-diagnostics.md) explains counters. [Resource lifetime](@/concepts/resource-lifetime.md) explains stale handles and cleanup.
