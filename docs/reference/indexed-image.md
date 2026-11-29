+++
title = "IndexedImage"
+++

`IndexedImage` names a CPU-side grid of palette indices. It is intentionally not a drawable sprite source: the same indexed pixels can be drawn with several palettes without creating separate copies of the source data.

Use Renderer::palette_variant to obtain a drawable variant. Unloading the indexed source destroys its variants and dependent retained items, so a scene that owns variants must also track the source's lifetime.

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

<!-- API: engine::IndexedImage -->

## Continue

Related types: [Image](@/reference/image.md), [ImageData](@/reference/image-data.md), [Palette](@/reference/palette.md), [PaletteVariant](@/reference/palette-variant.md).

[Images and palettes](@/concepts/images-palettes.md) explains image routes and indexed conversion. [Release a scene](@/tutorials/release-a-scene.md) demonstrates explicit resource cleanup.
