+++
title = "Images, Indexed Images, And Palettes"
+++

RGBA images usually come from `ctx.assets.load_image(path)` or the synchronous
`ctx.renderer.create_image(ImageData::rgba8(...))` escape hatch. The returned
`Image` is a store-backed handle.

Indexed images are CPU-side palette-indexed pixel buffers created with
`Renderer::create_indexed_image`. They are not directly drawable. Pair an
indexed image with a `Palette` and `MaskPolicy` to create a `PaletteVariant`,
then draw that variant through `SpriteSource::PaletteVariant` or
`MeshSource::PaletteVariant`.

Palette variants are deduplicated by source image, palette, and mask policy.
Updating a variant mutates that store entry and removes it from future cache
sharing. Create separate variants when different teams or states should remain
independent.

`palette-sprite` shows the first public indexed-image and palette workflow.
