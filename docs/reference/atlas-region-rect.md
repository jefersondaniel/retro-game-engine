+++
title = "AtlasRegionRect"
+++

`AtlasRegionRect` expresses a source rectangle in integer image pixels. It separates metadata's pixel bounds from sprite transforms and normalized mesh UVs. Width and height must be nonzero.

The constructor validates rectangle shape; atlas_region additionally validates that the rectangle fits the image when its dimensions are known. A valid rectangle value therefore does not by itself prove a region fits a particular sheet.

## Use it

Import engine::prelude::* and call the helper with resources from the current runtime. Keep the handles your scene owns for explicit cleanup.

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

<!-- API: engine::AtlasRegionRect -->

## Continue

Related types: [Atlas](/reference/atlas/), [AtlasRegion](/reference/atlas-region/), [SpriteSource](/reference/sprite-source/).

[Animate a spritesheet](/tutorials/animate-a-spritesheet/) creates and switches regions. [Atlases and sprites](/concepts/atlases-sprites/) explains pending validation and ownership.
