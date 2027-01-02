+++
title = "Sprite Sheets And Atlases"
weight = 55
+++

## Why Pictures Are Grouped

On the GPU, switching pictures can cost more than moving them. Imagine
drawing a row of coins and trees in turn. With a separate texture for
each kind of picture, the renderer has to switch textures at every step.
Put both pictures on one texture and the renderer can draw the whole
row in one request, called a **draw call**.

That group of sprites is a **batch**. The sprites need to be neighbors
in drawing order on the same layer and use compatible settings. For
example, changing the blend mode splits the batch even if the texture
stays the same. The engine keeps your drawing order so the right picture
stays in front.

Use [the drawing counters](@/advanced/batching-performance.md) to check
whether sharing a texture helps your scene. This page describes GPU
drawing. For software drawing see [the CPU renderer](@/advanced/cpu-renderer.md).

Three words keep coming back on this page:

- a **picture** is what the player sees: a coin, a frame of a walk cycle;
- an **image** is the engine's handle for one loaded or created picture
  (`Image`);
- a **texture** is a picture's copy in the GPU's memory. Several pictures
  can share one texture.

The engine offers two ways to make pictures share a texture:

| Your pictures come as | Use | In short |
|---|---|---|
| One image that already holds many pictures (an animation strip, a tileset, an exported sheet) | A **sprite sheet** | You name rectangles of the image |
| Many separate files, or pictures your game makes | An **atlas** | The engine packs them together for you |

The rest of this page explains each, and [Which one to use](#which-one-to-use)
covers the less common cases.

## A Picture Gets Its Own Texture

By default, every image you load or create gets a texture of its own:

```rust
let coin = ctx.assets.load_image("items/coin.png");     // its own texture
let tree = ctx.renderer.create_image(tree_pixels)?;      // its own texture
```

This is the right choice for a few pictures, and for big ones such as a
background or a title screen. You can release one image without keeping an entire
atlas page around for the others.

## A Sprite Sheet: Pictures Someone Already Packed

A **sprite sheet** is one image that already holds many pictures, laid out
by an artist or a tool: an animation strip, a tileset, a TexturePacker or
Aseprite export, a pixel font. You load the image once and name the
rectangles you want as **sprite regions**:

```rust
let image = ctx.assets.load_image("hero-sheet.png");    // 8 frames side by side
let sheet = ctx.renderer.create_sprite_sheet(image)?;
let idle = ctx.renderer.sprite_region(&sheet, SpriteRegionRect::new(0, 0, 64, 64)?)?;
let walk = ctx.renderer.sprite_region(&sheet, SpriteRegionRect::new(64, 0, 64, 64)?)?;
```

- **You know the coordinates**, usually from the file the tool exported or
  from a fixed grid.
- **The engine packs nothing.** Every region is a rectangle of one image, so
  every sprite from the sheet shares that image's texture and batches.
- **It lives as long as its image.** Unloading the image removes the sheet,
  its regions, and the sprites showing them.

[Sprites and sprite sheets](@/concepts/atlases-sprites.md#sprite-sheets) shows
how to animate with regions.

## An Atlas: Pictures The Engine Packs For You

An **atlas** is a group of separate images that the engine packs into shared
textures, called **pages**. You hand it whole images and get ordinary image
handles back: you never see coordinates or texture size limits.

```rust
// In new: one atlas for this level's pictures.
let level = ctx.renderer.create_atlas()?;
let coin = ctx.assets.load_image_in(level, "items/coin.png");
let key = ctx.assets.load_image_in(level, "items/key.png");
let door = ctx.assets.load_image_in(level, "items/door.png");
// Use them like any image.
ctx.renderer.create_sprite(SpriteSource::Image(coin), SpriteInit::new(world))?;

// When the player leaves the level: everything in it goes at once.
ctx.renderer.destroy_atlas(level)?;
```

- **Use it when your art is many separate files**, one per item, icon, or
  animation frame, or when your game makes or decodes pictures while it
  runs. `create_image_in(atlas, pixels)` and
  `create_indexed_image_in(atlas, indices)` add pictures you made in code.
- **Group by lifetime.** Put pictures in one atlas when they are used and
  freed together: a level, a screen, a character. `destroy_atlas` unloads
  every image in it, the sprites and meshes showing them, and frees its
  pages on the GPU in the next frame.
- **Full-color and palette pictures both fit.** An atlas keeps separate pages
  for full-color images and for indexed images
  ([Images and palettes](@/concepts/images-palettes.md)), because the GPU draws
  them differently. Indexed sprites can share a batch only when their images
  share a texture and their palettes sit on the same palette page.
- **Size limits are the engine's job.** Pages are at most 2048 pixels on a
  side, less on GPUs that accept less. A picture too big for a page gets a
  texture of its own that still belongs to the atlas and goes with it.
- **One image can leave early.** `unload_image` removes one picture from an
  atlas. A new picture can reuse the space if it fits. The engine prefers
  pages the GPU has finished reading, so even a picture that fits can
  need a new page. Check `atlas_memory` after replacing pictures. A page is freed when
  every picture on it is gone, or when the atlas is destroyed.
- **An atlas can be a cache.** A game that shows more pictures over time
  than it can keep, such as the frames of a long animation, keeps the ones
  it shows in an atlas under a budget: `atlas_memory` says what the atlas
  takes, and `unload_image_if_unused` frees an old picture only when nothing
  draws it. Point a hidden sprite at another picture before freeing the one
  it showed, since showing it again would draw it.

## Which One To Use

| Your pictures | Use |
|---|---|
| A few images, or large ones (backgrounds, title screens) | Plain `load_image`: each gets its own texture |
| One image an artist or tool already packed (animation strips, tilesets, exported sheets) | A sprite sheet over that image |
| Many separate small files drawn together (items, icons, frames) | An atlas, one per level, screen, or character |
| Pictures your game builds or decodes while it runs | An atlas, or own textures if there are only a few |
| Packed sheets that should batch with a level's other pictures | Both: `load_image_in(level, "hero.png")`, then a sprite sheet over it |

The last row combines them. A sprite sheet loaded into an atlas works as
usual. Its frames can batch with neighboring sprites on the same atlas
page when their drawing settings and any palette page match.

```rust
let hero_image = ctx.assets.load_image_in(level, "hero-sheet.png");
let hero = ctx.renderer.create_sprite_sheet(hero_image)?;
```

## What It Costs

Sharing a texture can save draw calls, but packing the pictures has costs too.

- **A new page uploads whole.** The first picture of a page sends the whole
  page to the GPU (up to 16 MiB for a full-color page). Adding a picture
  can upload just its area and border. Growing the page or missing older
  changes can require another whole-page upload. Fill large atlases
  during a loading screen to keep that work off gameplay frames.
- **Pages take memory in whole rows.** A page is as wide as the page size
  (2048 pixels on most GPUs) and grows taller as pictures arrive, so a
  full-color page starts at 512 KiB and can reach 16 MiB (an indexed page,
  a quarter of that). A few small icons fit fine; an atlas per picture
  would waste memory, so give single pictures their own textures.
- **Pictures in different atlases never share a batch**, so if two atlases'
  sprites are drawn mixed together, they alternate textures. Draw one
  atlas's sprites together, on their own layer or `z` range.

`ctx.render_stats.draw_calls` shows whether grouping helped
([Performance](@/advanced/batching-performance.md#measure-with-render-stats)).

**Next:** [Images and palettes](@/concepts/images-palettes.md) shows how to
recolor sprites with palettes. The
[scrolling lesson](@/tutorials/scroll-a-level.md#group-the-level-s-pictures)
puts the ground, bushes and coin in an atlas.
[Watch a scrolling level](@/advanced/batching-performance.md#watch-a-scrolling-level)
shows how to compare the draw calls with and without it.
