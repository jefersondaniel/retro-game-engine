+++
title = "ItemId"
+++

`ItemId` is the shared identifier for a retained sprite, mesh or text item. The identifier does not carry a Rust Sprite object; the owning Renderer stores the actual item and accepts the appropriate typed mutation.

Calling update_sprite on an ID belonging to another item kind is an error. destroy_item is the common cleanup operation. Store IDs alongside your gameplay entities, but serialize game state rather than these owner-scoped runtime numbers.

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

<!-- API: engine::ItemId -->

## Continue

Related types: [SpriteMutation](@/reference/sprite-mutation.md), [MeshMutation](@/reference/mesh-mutation.md), [TextMutation](@/reference/text-mutation.md), [LayerId](@/reference/layer-id.md).

[Move a character](@/tutorials/move-a-sprite.md) builds retained items step by step. [Layers and transforms](@/concepts/layers-transforms.md) explains ordering and cameras.
