+++
title = "SpriteSource"
+++

`SpriteSource` chooses the resource supplying a sprite's textured quad: a complete image, an atlas region or a palette variant. All variants share the same item transform, ordering, clipping and color APIs.

Switching source is the basic mechanism for frame animation and palette swaps. It does not recreate the retained item or change its ID. A pending or failed resource draws nothing until it is renderable; source handles remain owned by their resource owners.

## Use it

Import engine::prelude::* and call the helper with resources from the current runtime. Keep the handles your scene owns for explicit cleanup.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-sprite -->

```rust
pub struct FlagResources {
    pub image: Image,
    pub layer: LayerId,
    pub item: ItemId,
}
pub fn create_flag(ctx: &mut FrameContext<'_>) -> anyhow::Result<FlagResources> {
    let image = ctx.assets.load_image("game/flag.png");
    let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
    let item = ctx.renderer.create_sprite(
        SpriteSource::Image(image),
        SpriteInit::new(layer)
            .position(vec2(32.0, 48.0))
            .origin(vec2(8.0, 8.0)),
    )?;
    ctx.renderer
        .update_sprite(item, SpriteMutation::new().flip_h(true).z(2))?;
    Ok(FlagResources { image, layer, item })
}
```
<!-- END COMPILED: reference-sprite -->

<!-- API: engine::SpriteSource -->

## Continue

Related types: [Image](@/reference/image.md), [SpriteRegion](@/reference/sprite-region.md), [PaletteVariant](@/reference/palette-variant.md), [SpriteInit](@/reference/sprite-init.md).

[Move a character](@/tutorials/move-a-sprite.md) builds retained items step by step. [Layers and transforms](@/concepts/layers-transforms.md) explains ordering and cameras.
