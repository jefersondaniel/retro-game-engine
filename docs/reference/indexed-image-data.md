+++
title = "IndexedImageData"
+++

`IndexedImageData` validates a tightly packed index byte for every pixel. Its bytes refer to positions in a palette; they are not luminance values or an automatically uploaded one-channel image.

Construction checks nonzero dimensions and buffer length. Palette-index bounds are checked later against the chosen palette during variant conversion, allowing one source to participate in several color schemes.

`IndexedImageView` is the same image in a buffer the game keeps. `Renderer::create_indexed_image_from_view`, `create_indexed_image_in_from_view` and `try_create_indexed_image_in_from_view` copy its indices before they return, so a loader that makes many indexed images in a row decodes each into one buffer instead of a new `Vec` per image. Either form takes `with_largest_index`: a decoder that knows the largest index it wrote gives it, and the renderer no longer reads every pixel to find it. Palettes are checked against that value. Too high, a palette that covers the image may be refused; too low, a palette too short for some pixels may be accepted, and those pixels draw as transparent black. The value is trusted in every build; to check it, compare it with the pixels in your own tests.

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

<!-- API: engine::IndexedImageData -->

<!-- API: engine::IndexedImageView -->

## Continue

Related types: [Image](@/reference/image.md), [ImageData](@/reference/image-data.md), [IndexedImage](@/reference/indexed-image.md), [Palette](@/reference/palette.md).

[Images and palettes](@/concepts/images-palettes.md) explains image routes and indexed conversion. [Release a scene](@/tutorials/release-a-scene.md) demonstrates explicit resource cleanup.
