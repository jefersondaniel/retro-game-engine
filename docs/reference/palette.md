+++
title = "Palette"
+++

`Palette` is an ordered collection of one to 256 finite colors used to interpret indexed pixels. Each source byte selects a color by position; changing the order changes the meaning of existing indexed content.

The palette is pure data. The renderer stores it, with the mask applied, as a palette row shared by every variant with the same colors and policy, so many variants of one palette keep one copy of it. Creating a variant validates every unmasked index, so a short palette cannot silently read beyond its colors.

Cloning a palette is cheap: clones share their colors. Build each palette once and clone it for every variant, rather than calling `from_colors` again. Palettes with the same colors count as the same palette however they were built, so a rebuilt one still shares a row; it just costs the time to build.

`Renderer::palette_memory` tells what the rows take: the renderer's palette pages, 256 rows each, and how many rows some variant uses now. A row comes free for another palette when its last variant goes, but pages stay once made, so the pages hold the most rows ever used at once.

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

<!-- API: engine::Palette -->

<!-- API: engine::PaletteMemory -->

## Continue

Related types: [Image](@/reference/image.md), [ImageData](@/reference/image-data.md), [IndexedImage](@/reference/indexed-image.md), [PaletteVariant](@/reference/palette-variant.md).

[Images and palettes](@/concepts/images-palettes.md) explains image routes and indexed conversion. [Release a scene](@/tutorials/release-a-scene.md) demonstrates explicit resource cleanup.
