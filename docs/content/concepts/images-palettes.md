+++
title = "Images, Indexed Images, And Palettes"
weight = 60
+++

## RGBA Images

Most games request PNG/JPEG content asynchronously:

```rust
let image = ctx.assets.load_image("game/player.png");
```

`Image` is a store-backed handle. A sprite or mesh can use it while it is still
loading. Query `Renderer::image_status`, `image_error`, or `image_dimensions`
when gameplay/tooling genuinely needs readiness, failure text, or dimensions.
Dimensions are `None` until known and are returned as `(width, height)` in
source pixels.

Generated content can create an immediately ready RGBA image:

```rust
let image = ctx.renderer.create_image(
    ImageData::rgba8(width, height, rgba_bytes)?,
)?;
```

Constructors validate non-zero dimensions, exact buffer length, and the active
backend texture-size cap. A ready CPU resource can still require a lazy backend
texture upload on first use; readiness is not a promise that a GPU upload has
already happened.

## Indexed Images And Palette Variants

An indexed image stores one `u8` palette index per pixel. It is source data, not
a directly drawable texture. Pair it with 1 to 256 colors and a mask policy to
create an RGBA `PaletteVariant`:

```rust
let indexed = ctx.renderer.create_indexed_image(
    IndexedImageData::new(16, 16, indices)?,
)?;
let palette = Palette::from_colors(vec![
    Color::rgba(0.0, 0.0, 0.0, 0.0),
    Color::rgb(0.20, 0.76, 1.00),
    Color::WHITE,
])?;
let variant = ctx.renderer.palette_variant(
    indexed,
    palette,
    MaskPolicy::Index0Transparent,
)?;
```

`MaskPolicy::Opaque` uses every palette alpha as supplied.
`Index0Transparent` forces index zero transparent, a common retro-sprite rule.
Every host draws a variant with a palette lookup in the shader: the indices
upload once as an 8-bit texture, and the palette with its mask applied becomes
one row of a renderer-owned palette page.

Draw the result with either `SpriteSource::PaletteVariant(variant)` or
`MeshSource::PaletteVariant(variant)`.

## Sharing And Updating Palettes

The renderer deduplicates variants by indexed source, palette contents, and mask
policy. Identical requests may return the same handle. Calling
`update_palette_variant` mutates that store entry and removes it from future
cache sharing.

Create separate initial variants when two actors need independent team colors;
do not assume that mutating one alias leaves another alias unchanged.

Creating or updating a variant writes at most one 1 KiB palette row, and the
host re-uploads that page once. It is cheap enough for state transitions and
customization; still avoid doing it every frame.

## Cleanup

`unload_indexed_image` cascades through all variants based on it. Destroying a
variant removes retained sprites/meshes that use that source. `unload_image`
similarly removes dependent atlas resources and drawable items.

**Next:** [Atlases and Sprites](/concepts/atlases-sprites/) uses these image
sources in the main retained 2D item. [Palette Sprite](/examples/palette-sprite/)
shows two swappable variants built entirely in memory.
