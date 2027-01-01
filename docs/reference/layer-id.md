+++
title = "LayerId"
+++

`LayerId` identifies a retained grouping for ordering, transforms and clipping. Put world objects in a camera-transformed layer and HUD objects in a separate layer to keep presentation policy visible in game code.

The layer is owned by Renderer; copying its ID does not extend lifetime. Destroying a layer removes its retained items, while separately loaded image/font resources have their own ownership scope. Raw IDs are diagnostic, not stable scene serialization keys.

## Use it

Import engine::prelude::* and call the helper with resources from the current runtime. Keep the handles your scene owns for explicit cleanup.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-release -->

```rust
pub fn release_scene(
    ctx: &mut FrameContext<'_>,
    layer: LayerId,
    image: Image,
) -> anyhow::Result<()> {
    ctx.renderer.destroy_layer(layer)?;
    ctx.renderer.unload_image(image)?;
    // Other copies of these handles do not keep their resources alive.
    Ok(())
}
```
<!-- END COMPILED: reference-release -->

<!-- API: engine::LayerId -->

## Continue

Related types: [LayerConfig](@/reference/layer-config.md), [ItemId](@/reference/item-id.md), [Transform2D](@/reference/transform2-d.md), [LayerClip](@/reference/layer-clip.md).

[Move a character](@/tutorials/move-a-sprite.md) builds retained items step by step. [Layers and transforms](@/concepts/layers-transforms.md) explains ordering and cameras.
