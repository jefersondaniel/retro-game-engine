+++
title = "PaletteVariant"
+++

`PaletteVariant` is the drawable result of combining an IndexedImage, Palette and MaskPolicy. Identical requests are cached and can return aliases of the same variant, and variants with the same palette and mask share one palette row.

Updating a variant changes what every alias renders. Create a separate palette variant and swap item sources for independent colors. Sources larger than the GPU's maximum texture size draw as tiles in sprites, including after a graphics reset to different limits.

## Use it

The example shows this data or handle in its owner workflow. Retain source handles if your scene must later release or recolor them.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-palette -->

```rust
pub struct PaletteResources {
    pub source: IndexedImage,
    pub variant: PaletteVariant,
}
pub fn palette_image(ctx: &mut FrameContext<'_>) -> anyhow::Result<PaletteResources> {
    let source = ctx
        .renderer
        .create_indexed_image(IndexedImageData::new(2, 1, vec![0, 1])?)?;
    let palette = Palette::from_colors(vec![Color::BLACK, Color::WHITE])?;
    let variant = ctx
        .renderer
        .palette_variant(source, palette, MaskPolicy::Index0Transparent)?;
    Ok(PaletteResources { source, variant })
}
```
<!-- END COMPILED: reference-palette -->

<!-- API: engine::PaletteVariant -->

## Continue

Related types: [Image](@/reference/image.md), [ImageData](@/reference/image-data.md), [IndexedImage](@/reference/indexed-image.md), [Palette](@/reference/palette.md).

[Images and palettes](@/concepts/images-palettes.md) explains image routes and indexed conversion. [Release a scene](@/tutorials/release-a-scene.md) demonstrates explicit resource cleanup.
