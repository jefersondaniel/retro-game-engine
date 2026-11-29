+++
title = "SpriteRegionRect"
+++

`SpriteRegionRect` expresses a source rectangle in integer image pixels. It separates metadata's pixel bounds from sprite transforms and normalized mesh UVs. Width and height must be nonzero.

The constructor validates rectangle shape; sprite_region additionally validates that the rectangle fits the image when its dimensions are known. A valid rectangle value therefore does not by itself prove a region fits a particular sheet.

## Use it

Import engine::prelude::* and call the helper with resources from the current runtime. Keep the handles your scene owns for explicit cleanup.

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

<!-- API: engine::SpriteRegionRect -->

## Continue

Related types: [Atlas](@/reference/sprite-sheet.md), [SpriteRegion](@/reference/sprite-region.md), [SpriteSource](@/reference/sprite-source.md).

[Animate a sprite sheet](@/tutorials/animate-a-spritesheet.md) creates and switches regions. [Sprites and sprite sheets](@/concepts/atlases-sprites.md) explains pending validation and ownership.
