+++
title = "SpriteInit"
+++

`SpriteInit` describes a newly retained sprite's layer, transform and draw state. Its fluent setters let a game state its intent while defaults provide zero position/origin/rotation, unit scale, white modulation, alpha blending and no clip.

This is complete initialization rather than a patch: omitted properties use constructor defaults. The source image/atlas/variant is supplied to Renderer::create_sprite separately, and the resulting ItemId is retained for later updates.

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

<!-- API: engine::SpriteInit -->

## Continue

Related types: [Renderer](@/reference/renderer.md), [LayerId](@/reference/layer-id.md), [ItemId](@/reference/item-id.md), [SpriteMutation](@/reference/sprite-mutation.md).

[Move a character](@/tutorials/move-a-sprite.md) builds retained items step by step. [Layers and transforms](@/concepts/layers-transforms.md) explains ordering and cameras.
