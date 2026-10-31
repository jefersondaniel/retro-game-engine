+++
title = "PaletteVariant"
+++

`PaletteVariant` is the drawable result of combining an IndexedImage, Palette and MaskPolicy. Identical requests are cached and can return aliases of the same variant, and variants with the same palette and mask share one palette row.

Updating a variant changes what every alias renders. Create a separate palette variant and swap item sources for independent colors. Lower graphics caps can mark a retained variant failed; later cap growth does not silently revive it—destroy and recreate explicitly.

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

Related types: [Image](/reference/image/), [ImageData](/reference/image-data/), [IndexedImage](/reference/indexed-image/), [Palette](/reference/palette/).

[Images and palettes](/concepts/images-palettes/) explains image routes and indexed conversion. [Release a scene](/tutorials/release-a-scene/) demonstrates explicit resource cleanup.
