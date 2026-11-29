+++
title = "MaskPolicy"
+++

`MaskPolicy` determines whether index zero produces visible palette color or transparent pixels during indexed conversion. It gives transparency a data-level meaning independent of sprite color modulation and blend state.

Opaque requires every index, including zero, to reference a palette entry. Index0Transparent skips color lookup for zero and emits transparent output; other indices must still be valid. The policy is part of a palette variant's cached identity.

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

<!-- API: engine::MaskPolicy -->

## Continue

Related types: [Image](@/reference/image.md), [ImageData](@/reference/image-data.md), [IndexedImage](@/reference/indexed-image.md), [Palette](@/reference/palette.md).

[Images and palettes](@/concepts/images-palettes.md) explains image routes and indexed conversion. [Release a scene](@/tutorials/release-a-scene.md) demonstrates explicit resource cleanup.
