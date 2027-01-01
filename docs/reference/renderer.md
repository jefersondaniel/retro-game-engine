+++
title = "Renderer"
+++

`Renderer` owns retained presentation state: layers, sprites, meshes, text and their renderable resources. Create items once and patch them when game state changes; the host extracts the resulting scene after the callback rather than asking the game to replay a draw list.

Resource handles and item IDs are scoped to this owner. Methods validate type, ownership and resource availability. A pending image can already back a sprite: the item exists but contributes no visible primitive until installation succeeds.

## Use it

Call this helper from Game::new or a scene-construction phase. Keep the returned FlagResources in game-owned scene state for later mutation and cleanup.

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

<!-- API: engine::Renderer -->

## Continue

Related types: [SpriteInit](@/reference/sprite-init.md), [MeshInit](@/reference/mesh-init.md), [TextInit](@/reference/text-init.md), [ItemId](@/reference/item-id.md).

[Move a character](@/tutorials/move-a-sprite.md) builds retained items step by step. [Layers and transforms](@/concepts/layers-transforms.md) explains ordering and cameras.
