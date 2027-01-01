+++
title = "Images And Palettes"
weight = 60
+++

## Images

An **image** is a picture: loaded from a PNG or JPEG file, or built in memory
by your code. An image is not on screen by itself; a sprite or mesh shows it.

```rust
let image = ctx.assets.load_image("game/sprites/player.png");
```

The handle comes back at once and the file loads in the background; a sprite
can use the handle straight away. When your code needs to know more, ask the
renderer:

| Call | Answers |
|---|---|
| `ctx.renderer.image_status(image)?` | `Loading`, `Installing`, `Ready`, or `Failed`. A stale or foreign handle returns an error. |
| `ctx.renderer.image_error(image)?` | Why it failed, if it did |
| `ctx.renderer.image_dimensions(image)?` | `Some((width, height))` in pixels, once known |

A game can also make an image from pixels it computed, such as a generated
map or a pattern:

```rust
// A 2 x 2 checkerboard: four RGBA pixels, 4 bytes each.
let pixels = vec![
    255, 255, 255, 255,   0, 0, 0, 255,
    0, 0, 0, 255,         255, 255, 255, 255,
];
let checker = ctx.renderer.create_image(ImageData::rgba8(2, 2, pixels)?)?;
```

The engine keeps those pixels in memory after sending them to the graphics
chip, in case it has to send them again. For a large picture your code can make
a second time, say how, and the memory is freed once the picture is uploaded:

```rust
let background = ImageData::rgba8(width, height, decode(&file)?)?
    .made_again_by(move || decode(&file).ok());
let background = ctx.renderer.create_image(background)?;
```

The function must give the same pixels each time. The engine calls it in the
frame that needs them, for example after a phone took the graphics context
away, so keep it for pictures that stay on screen.

Images larger than the device's graphics chip accepts
(`ctx.renderer.max_texture_size()`) still work on sprites: the engine splits
them into tiles. Meshes draw nothing from such images;
[Large pictures on a mesh](@/concepts/meshes.md#large-pictures-on-a-mesh)
shows how to shrink or split them.

## Palettes: Recoloring For Free

Retro consoles stored pictures as **indexed images**: each pixel holds a
number from 0 to 255 instead of a color, and a separate **palette** says which
color each number is. Swapping the palette recolors the whole picture
instantly, with no new image. Games use it for:

- player 2 wearing different colors than player 1;
- team colors, or enemies that come in red, blue, and gold versions;
- flashing a character white when hit, or water that shimmers by shifting
  its blues.

The engine draws indexed images the same way, so one indexed image can be
shown with many palettes. Each combination of an indexed image and a palette
is a **palette variant**, and a sprite shows a variant:

```rust
// A 16 x 16 indexed picture: `indices` is 256 numbers, one per pixel.
let fighter = ctx.renderer.create_indexed_image(IndexedImageData::new(16, 16, indices)?)?;

// Number 0 is the background, 1 the skin, 2 the clothes.
let player_1 = Palette::from_colors(vec![
    Color::rgba(0.0, 0.0, 0.0, 0.0),
    Color::rgb(0.96, 0.80, 0.69),
    Color::rgb(0.20, 0.40, 0.90), // blue clothes
])?;
let player_2 = Palette::from_colors(vec![
    Color::rgba(0.0, 0.0, 0.0, 0.0),
    Color::rgb(0.96, 0.80, 0.69),
    Color::rgb(0.90, 0.20, 0.20), // red clothes
])?;

let blue = ctx.renderer.palette_variant(fighter, player_1, MaskPolicy::Index0Transparent)?;
let red = ctx.renderer.palette_variant(fighter, player_2, MaskPolicy::Index0Transparent)?;

let p1 = ctx.renderer.create_sprite(SpriteSource::PaletteVariant(blue), SpriteInit::new(world))?;
let p2 = ctx.renderer.create_sprite(
    SpriteSource::PaletteVariant(red),
    SpriteInit::new(world).position(vec2(200.0, 0.0)),
)?;
```

A palette holds 1 to 256 colors. The mask policy decides transparency:

| `MaskPolicy` | Effect |
|---|---|
| `Index0Transparent` | Number 0 is always transparent, whatever its color: the usual rule for retro sprites |
| `Opaque` | Every color is used as given, including its alpha |

Giving many images the same palette is cheap, because the variants share one
copy of it. Cloning a palette is cheap too, as clones share their colors, while
`Palette::from_colors` has to read every color. So when you make variants for
many images, as a character with hundreds of frames needs, build each palette
once and clone it:

```rust
let player_1 = Palette::from_colors(colors)?;
for &frame in &frames {
    variants.push(ctx.renderer.palette_variant(frame, player_1.clone(), MaskPolicy::Index0Transparent)?);
}
```

## Where Indexed Images Come From

`load_image` always gives a full-color image, so indexed pictures come from
your own code:

- **From a file:** decode an 8-bit paletted PNG, or your game's own format,
  into the numbers and the colors, for example with the
  [png](https://docs.rs/png) crate or your own loader
  ([Your own file formats](@/advanced/custom-asset-pipelines.md)). Then call
  `IndexedImageData::new(width, height, indices)` and `Palette::from_colors`.
- **Built in code:** generate the numbers, as the
  [Palette Sprite example](@/examples/palette-sprite.md) does.

### Loading Many Indexed Images

A loader that makes hundreds or thousands of indexed images in a row, such
as every frame of a character, can save two costs per image:

- **One buffer for every image.** `IndexedImageData` keeps the numbers it is
  given, so each image needs a new buffer. An `IndexedImageView` lends the
  renderer a buffer your code keeps: `create_indexed_image_from_view`,
  `create_indexed_image_in_from_view` and
  `try_create_indexed_image_in_from_view` copy the numbers before they
  return, so the next image can be decoded into the same buffer.
- **The largest number.** Each palette must have a color for the image's
  largest number, so the renderer reads every pixel to find it. A decoder
  that knows it already gives it with `with_largest_index`.

```rust
let mut indices = Vec::new();
for frame in &frames {
    // Your decoder fills `indices` and returns the largest number it wrote.
    let largest = decode_frame(frame, &mut indices)?;
    let view = IndexedImageView::new(frame.width, frame.height, &indices)?
        .with_largest_index(largest);
    images.push(ctx.renderer.create_indexed_image_in_from_view(atlas, view)?);
}
```

Give the right number. Too high, and a palette that has every color the
image uses may be refused. Too low, and a palette that is too short may be
accepted: the pixels it has no color for are transparent. The engine trusts
the number in every build; to check your decoder, compare it with the pixels
in your own tests.

## Changing A Palette Later

`ctx.renderer.update_palette_variant(variant, palette)` changes the colors of
an existing variant: every sprite showing it changes at once. That is how to
make a hit flash or a team change.

One thing to watch: when you ask for the same indexed image and the same
colors twice, the engine may return the same variant both times. If two
enemies share a red variant and you flash one of them white with
`update_palette_variant`, both flash. Give each enemy that needs its own
effects its own variant: create them with slightly different palettes, or
create the flash palette as a separate variant and switch the sprite's source
to it.

Changing a palette is cheap, even every frame for a shimmer or a glowing
outline. The GPU receives only that palette's row (1 KiB), and the engine
rebuilds only the layers that show the variant; other layers are drawn
again from what was built before
([Performance](@/advanced/batching-performance.md#unchanged-layers-cost-nothing)).
Keep sprites whose palette changes all the time on a layer of their own, so
the rebuild stays small.

## Freeing Images

When a level ends and its pictures are no longer needed,
`ctx.renderer.unload_image(image)` frees an image; sprites and sprite
regions using it disappear with it. `unload_indexed_image` frees an indexed
image and all its variants. Images created in an atlas also go all at once
with `destroy_atlas`. See [Freeing resources](@/concepts/resource-lifetime.md).

Every indexed image gets a texture of its own unless you create it in an
atlas with `create_indexed_image_in`. Indexed sprites of one atlas share its
pages, so they batch together whatever their palettes; create a character's
or a level's indexed pictures in one atlas when there are many
([Sprite sheets and atlases](@/concepts/sprite-sheets-atlases.md)).

**Next:** [Layers and camera](@/concepts/layers-transforms.md) orders what is
on screen and scrolls the world. The [Palette Sprite example](@/examples/palette-sprite.md)
shows two palettes swapping on one picture.
