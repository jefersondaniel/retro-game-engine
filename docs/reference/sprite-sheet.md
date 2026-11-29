+++
title = "SpriteSheet"
+++

`SpriteSheet` names rectangles of one image that already holds many pictures, such as an animation strip, a tileset or a TexturePacker export. Its `SpriteRegion`s share that image's texture, so their sprites batch. It does not pack images (that is `Atlas`), parse a sheet file format, or play animations.

A sprite sheet may be created before its image is ready. Regions wait for dimensions to become available and then validate their bounds. Destroying the sheet removes its regions and dependent items; the source image has its own unload operation, which also removes the sheet. A sheet over an image packed in an `Atlas` works the same, and its regions batch with the atlas's other images.

## Use it

The example makes a sprite sheet over an image and names one rectangle of it as a sprite region, ready to use as a sprite's source. Keep the handles your scene owns, so it can free them when it ends.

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

<!-- API: engine::SpriteSheet -->

## Continue

Related types: [SpriteRegion](@/reference/sprite-region.md), [SpriteRegionRect](@/reference/sprite-region-rect.md), [Image](@/reference/image.md), [SpriteSource](@/reference/sprite-source.md).

[Animate a sprite sheet](@/tutorials/animate-a-spritesheet.md) creates and switches regions. [Sprites and sprite sheets](@/concepts/atlases-sprites.md) explains pending validation and ownership. [Sprite sheets and atlases](@/concepts/sprite-sheets-atlases.md) explains when to use a sheet or an atlas.
