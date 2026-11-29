+++
title = "Image"
+++

`Image` names a renderer-installed image resource. The handle can be used immediately after Assets::load_image, letting the retained sprite remain invisible while the host fetches and installs its pixels.

Copying Image copies only an owner-tagged key. Query dimensions/readiness/errors and unload through Renderer. Unloading invalidates aliases and dependent presentation objects; generic Handle<ImageData> is a separate pure-data route, not an interchangeable handle.

## Use it

The example shows this data or handle in its owner workflow. Retain source handles if your scene must later release or recolor them.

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

<!-- API: engine::Image -->

## Continue

Related types: [ImageData](@/reference/image-data.md), [IndexedImage](@/reference/indexed-image.md), [Palette](@/reference/palette.md), [PaletteVariant](@/reference/palette-variant.md).

[Images and palettes](@/concepts/images-palettes.md) explains image routes and indexed conversion. [Release a scene](@/tutorials/release-a-scene.md) demonstrates explicit resource cleanup.
