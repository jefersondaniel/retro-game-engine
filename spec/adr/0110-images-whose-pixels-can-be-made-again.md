# 0110. A game can say how to make an image's pixels again instead of the engine keeping them

- Status: Accepted
- Date: 2026-12-30

## Context

The renderer holds every image's RGBA pixels in memory after their upload,
because the GPU's copy can go: the texture budget takes it
([ADR 0042](0042-game-set-texture-budgets.md)), or the graphics context is lost. On the
devices with the least memory, the CPU and the GPU share one RAM, so every
picture takes it twice. In a game with large true-colour pictures, one screen
took 208 MiB of its own memory on an ARM TV stick; with the pixels let go of
after their upload it took 95 MiB.

A game usually still has where a picture came from: a file it can read again,
or one it holds compressed.

Other engines let the pixels go too, and differ in what they do without them.
Godot (`b251066`, `TextureStorage::texture_2d_get`) keeps no copy in an
exported game and reads the texture back from the GPU when one is asked for.
LÖVE (`ef388d4`, `opengl/Texture.cpp`) drops its reference to the `ImageData`
after the first upload "so we can save memory". Bevy (`ae61521`,
`RenderAssetUsages`) keeps both copies by default, and an image marked
`RENDER_WORLD` alone loses its CPU one. None of them takes textures off the
GPU to stay in a budget, as this engine does, so none has to get the pixels
back during play. That is why this engine asks how.

## Decision

- `ImageData::made_again_by(make)` gives an image a function that makes the
  same RGBA bytes again. It is opt-in: without it, the renderer holds the
  pixels as before.
- A host says with `RendererBackendCaps::uploads_textures` that it reads
  pixels only to upload them. The GLES, WebGL and PlayStation Vita hosts do.
  The CPU renderer reads them every frame, so there `make` is never called
  and the pixels stay.
- On a host that uploads, an image with a texture of its own holds its pixels
  until their first use, then only `make`. Every later need calls it, on the
  game thread, during that frame: to upload a texture the GPU lost, or to make
  another copy of the image.
- The PlayStation Vita host greys a picture on the CPU, from its pixels. While
  greyed copies of an image are drawn, and for a second after, it holds the
  pixels, so a fade calls `make` at most once.
- Images packed in an `Atlas` keep their pixels: a page is written in place as
  images join it, from the page's own copy.
- `ImageSnapshot::pixels` and `IndexTextureSnapshot::indices` are
  `TexturePixels`, which a host reads with `read()` once an upload and lets go
  of after. `in_memory()` gives them only when nothing has to be made.
- A `make` that fails or gives the wrong number of bytes makes the image
  transparent until the engine needs the pixels again, with a warning. The
  frame goes on.

## Consequences

- An image drawn on the GPU takes its memory once. One the engine draws from
  copies it holds, tiles of an image larger than the GPU's largest texture or
  the copy a smoothly filtered one repeats from, still takes memory for those;
  the image itself is no longer held beside them.
- Making a copy is a use of the pixels like an upload, and it is made with the
  mesh, on screen or not, so that nothing is made when the mesh scrolls in. An
  image used both plainly and repeated is therefore made again even when the
  GPU lost nothing.
- An image that left the GPU and shows again costs what `make` does, in that
  frame. Games give `make` for pictures that are large and stay on screen
  while they are needed, not for those that come and go during play.
- Breaking for hosts outside this repository: they read pixels through
  `TexturePixels` and set `uploads_textures`. A game is only affected where it
  builds or matches `ImageData::Rgba8` by its fields, which gain `source`.
