+++
title = "SpriteRegion"
+++

`SpriteRegion` is a validated view of a rectangle in a sprite sheet's image. Sprite and mesh sources can share it, allowing animation frames or tiles to reuse one uploaded sprite sheet.

Its state lives with Renderer, not in methods on the copied handle. Use sprite_region_status and sprite_region_error. Pending regions are usable for retained construction; failed bounds or source-image failures remain inspectable and non-drawable.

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

<!-- API: engine::SpriteRegion -->

## Continue

Related types: [Atlas](@/reference/sprite-sheet.md), [SpriteRegionRect](@/reference/sprite-region-rect.md), [SpriteSource](@/reference/sprite-source.md), [MeshSource](@/reference/mesh-source.md).

[Animate a sprite sheet](@/tutorials/animate-a-spritesheet.md) creates and switches regions. [Sprites and sprite sheets](@/concepts/atlases-sprites.md) explains pending validation and ownership.
