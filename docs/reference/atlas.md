+++
title = "Atlas"
+++

`Atlas` associates region resources with one image. It gives parsed spritesheet rectangles a common owner relationship without prescribing a named XML/JSON atlas format or an animation system.

An atlas may be created before its image is ready. Regions wait for dimensions to become available and then validate their bounds. Destroying the atlas removes its regions and dependent items; the source image has its own unload operation.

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

<!-- API: engine::Atlas -->

## Continue

Related types: [AtlasRegion](/reference/atlas-region/), [AtlasRegionRect](/reference/atlas-region-rect/), [Image](/reference/image/), [SpriteSource](/reference/sprite-source/).

[Animate a spritesheet](/tutorials/animate-a-spritesheet/) creates and switches regions. [Atlases and sprites](/concepts/atlases-sprites/) explains pending validation and ownership.
