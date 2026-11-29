+++
title = "ImageData"
+++

`ImageData` holds portable RGBA8 pixels before or independently of renderer installation. It is useful for procedural images, custom loaders and inspecting decoded content without requesting a GPU resource.

The checked constructor requires nonzero dimensions and exactly width × height × 4 bytes. Any size installs: sprites draw an image larger than the GPU's maximum texture size as tiles, while meshes draw nothing from it. `shrunk_to_fit` makes a smaller copy when a mesh needs one ([ShrinkFilter](@/reference/shrink-filter.md) shows how). Generic Assets loading returns this pure data; create_image converts it into an owner-managed drawable resource.

## Use it

The example shows this data or handle in its owner workflow. Retain source handles if your scene must later release or recolor them.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-image-data -->

```rust
pub fn solid_pixel(ctx: &mut FrameContext<'_>) -> anyhow::Result<Image> {
    let data = ImageData::rgba8(1, 1, vec![255, 128, 0, 255])?;
    assert_eq!(data.dimensions(), (1, 1));
    ctx.renderer.create_image(data)
}
```
<!-- END COMPILED: reference-image-data -->

<!-- API: engine::ImageData -->

## Continue

Related types: [Image](@/reference/image.md), [IndexedImage](@/reference/indexed-image.md), [Palette](@/reference/palette.md), [PaletteVariant](@/reference/palette-variant.md).

[Images and palettes](@/concepts/images-palettes.md) explains image routes and indexed conversion. [Release a scene](@/tutorials/release-a-scene.md) demonstrates explicit resource cleanup.
