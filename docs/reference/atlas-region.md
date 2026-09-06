+++
title = "AtlasRegion"
+++

`AtlasRegion` is a validated view of a rectangle in an atlas image. Sprite and mesh sources can share it, allowing animation frames or tiles to reuse one uploaded spritesheet.

Its state lives with Renderer, not in methods on the copied handle. Use atlas_region_status and atlas_region_error. Pending regions are usable for retained construction; failed bounds or source-image failures remain inspectable and non-drawable.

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

<!-- API: engine::AtlasRegion -->

## Continue

Related types: [Atlas](/reference/atlas/), [AtlasRegionRect](/reference/atlas-region-rect/), [SpriteSource](/reference/sprite-source/), [MeshSource](/reference/mesh-source/).

[Animate a spritesheet](/tutorials/animate-a-spritesheet/) creates and switches regions. [Atlases and sprites](/concepts/atlases-sprites/) explains pending validation and ownership.
