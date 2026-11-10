# 0062. Premultiplied-alpha textures, and images that choose their filter

- Status: Accepted
- Date: 2026-11-10
- Amends: [0032](0032-premultiplied-blending-and-color-transforms.md) (what the shader reads from a texture), [0043](0043-explicit-atlases.md) (what an atlas page may hold), [0030](0030-gpu-palettes-atlases-and-large-images.md) (what a tile holds)

## Context

The fixed shader multiplies each sampled color by its alpha and blends the
premultiplied result (ADR 0032), so every texture is read as straight alpha.
That is right for nearest sampling, but a linear sample between texels of
different alpha mixes their straight colors by distance alone: a transparent
texel's color, which nothing shows, leaks into its neighbours, and a half
transparent texel weighs as much as an opaque one. Formats and engines that
scale or smooth sprites avoid this by sampling colors already multiplied by
alpha, done once when the picture is loaded. A game that needs exactly those
colors (rounded the way its source rounds them) has no way to hand them over,
and images could not ask for linear sampling at all: sprites and meshes of an
`Image` always sampled nearest.

Precedent: Godot's canvas blend mode `BLEND_MODE_PREMULTIPLIED_ALPHA` blends
`ONE, ONE_MINUS_SRC_ALPHA` over texels the import step premultiplied (read in
`servers/rendering/renderer_rd/storage_rd/material_storage.cpp`, Godot
4.8-beta master); Bevy's `BlendState::PREMULTIPLIED_ALPHA_BLENDING` and
`AlphaMode::Premultiplied`, and SDL's `SDL_BLENDMODE_BLEND_PREMULTIPLIED`, take
premultiplied texels the same way (documented). Bevy (`ImageSampler` on an
`Image`), SDL (`SDL_SetTextureScaleMode`) and LÖVE (`Image:setFilter`) set the
filter on the image; Godot sets it per canvas item.

## Decision

- `AlphaMode { Straight, Premultiplied }` says how a full-color texture's
  colors relate to its alpha. `ImageData::Rgba8` gains `alpha` and `filter`
  fields; `ImageData::rgba8` stays straight and nearest,
  `ImageData::premultiplied_rgba8` takes premultiplied pixels, and
  `with_filter(TextureFilter)` chooses how every sprite and mesh of the image
  samples it. Linear sampling reads the four texels around a sample, so the
  seams the engine makes in an image must hold the texels a sample beside
  them reads; see the tiles and repeats below. `BitmapFontPageData::premultiplied_rgba` is the same for a font
  page. The engine never converts pixels between modes: the game
  premultiplies, once, with the rounding it needs.
- `RenderTexture::Image` and `RenderTexture::BitmapFontPage` carry `alpha`
  next to `filter`. Index textures and TrueType glyph pages are straight.
- `ShaderVariant` gains `premultiplied` (never with `palette`): four more
  programs (sixteen in all with the seam ones below), compiled with the others. With it the shader
  doesn't multiply the color by the texel's alpha again. It clamps color to
  the texel's alpha, inverts against alpha (`a - c`) and adds in proportion
  to it (`c + add * a`), which is the straight program's color before alpha,
  times the texel's alpha. The straight program then multiplies by the
  combined alpha, texel times tint (tint and layer alpha are unclamped, ADR
  0032), clamped to 1; the premultiplied one multiplies by the tint's alpha
  `t` while the combined alpha `a * t` stays at most 1, and by `1 / a` past
  that, and outputs `min(a * t, 1)` as alpha. For the same picture that is
  the straight program's result, so every blend mode, tint, layer color and
  color transform behaves the same for both modes; only sampling between
  texels differs. Blend state is unchanged.
- A batch keeps one alpha mode: draws that differ only in it split.
- Images of both modes and any filters share atlas pages. A page is a texture
  of texels; each draw tells the shader how to read its own, and the page's
  one-texel gutter of repeated edge texels keeps a linear sample at an image's
  edge inside that image, as clamp-to-edge would.
- An image larger than the maximum texture size draws as tiles (ADR 0030).
  A linearly filtered image's tiles also hold the texel past each edge they
  share with another tile, and have two fewer texels of their own along an
  axis with joins, so each stays within the size; a sample beside a join
  blends the texels on both sides, as in the whole image. An edge of the
  image itself has no border, and clamps as the whole image does. Nearest
  tiles hold only their own texels, as before.
- A mesh chooses its wrap per axis: `MeshWrap { horizontal, vertical }`,
  each a `TextureWrap`, as GL's `S` and `T` wrap modes and Bevy's
  `address_mode_u` and `address_mode_v` are. `MeshInit::wrap` and
  `MeshMutation::wrap` take a `TextureWrap` for both axes, as before, or a
  `MeshWrap`. A mesh that repeats along either axis draws with the repeat
  programs, which wrap along the axes that repeat and clamp to the texture's
  edges along the others (`u_repeat_axes`).
- A mesh that repeats a linearly filtered image samples a copy of it,
  packed or not, bordered with the image's opposite edges along each axis
  that repeats; the repeat programs wrap within `u_repeat_rect`, the part of
  the texture a repeat covers (`RenderMesh::repeat_rect`,
  `Batch::repeat_rect`, `StateCommand::Repeat`). A sample beside a repeat's
  edge blends the last texels with the first, as GPU repeat would, and one
  beside a clamped edge blends nothing past it, as GPU clamping would. GPU
  repeat itself isn't used, because GLES 2 and WebGL 1 allow it only for
  sizes that are powers of two.
- Along a repeating axis where the border would take the copy past the
  maximum texture size, the copy has none, and the shader blends across the
  repeat's edge itself: `u_repeat_seams` holds the texture's size in texels
  along each such axis (`Batch::repeat_seams`), and within half a texel of
  the edge the shader mixes two samples at the centres of the last and first
  texels, four at a corner; elsewhere it samples once. The other axis keeps
  its border; a clamped axis never has one, so filling the size along it
  costs the repeating axis nothing.
- That code lives in programs of its own: `ShaderVariant` gains `seams`
  (`#define REPEAT_SEAMS`), only with `repeat` and never with `palette`,
  four more programs. Every other repeat program is the code it was without
  seams. On Mali-450 (Utgard), whose fragment shaders don't really branch,
  a repeat program holding the seam code behind a uniform test drew a
  full-screen 1080p layer in 9.48 ms where the program without it took
  8.23 ms, even with the test false; as its own variant, the common repeat
  pays nothing. Among ways of writing the blend, on the same device and with
  seams on: branching (one sample away from a join) took 19.49 ms per layer,
  four samples at every pixel 21.98 ms, and a branchless form of two samples
  with `step` and `mix` 28.22 ms, its arithmetic costing Utgard more than
  the samples it saves (`tools/indexed-sprite-bench seam`).
- A nearest image repeats from its own texture, with `u_repeat_rect`
  covering it whole; along an axis that repeats it samples exactly as
  before.
- `Renderer::prewarm_mesh(source, wrap)` prewarms what a mesh of `source`
  wrapping as `wrap` samples, as `Renderer::prewarm` does for a sprite
  source: the bordered copy, made at extraction as a mesh's first draw
  would make it, then uploaded under the budget and counted by
  `has_pending_work`. A game whose meshes change wrap while it runs
  prewarms each wrap while it loads, so the change makes and uploads
  nothing and no draw waits on an upload.
- `ImageData::shrunk_to_fit` keeps both fields, and its `Average` filter
  averages premultiplied pixels as they are.

## Consequences

- A game can draw smoothly scaled pictures without fringes, and match a
  format that premultiplies with its own rounding, on every host: the change
  is in the GLSL shared by GL, GL ES 2/3, WebGL 1/2 and libretro.
- Straight-alpha draws compile to the same shader they did, but for the
  repeat programs' `u_repeat_rect`, one multiply and add more per pixel; no
  vertices are added. A premultiplied draw does about as much per-pixel work
  as a straight one: a `max`, a `min` and a divide replace a clamp and a
  multiply. Whether a linear sample costs more than a nearest one depends on
  the GPU; none was measured here.
- Extraction looks up each image draw's alpha mode and filter, and batching
  compares the alpha mode; neither allocates. Programs choose the repeat
  rectangle once per repeat batch whose rectangle differs from the last.
- Hosts compile and link eight more small programs at start-up, sixteen in
  all, twice as many scene programs, even for games that never draw a
  premultiplied image or a seam. Compiling them on first use instead would
  move that cost into the first frame that draws one, against the rule that
  a draw never compiles. On a Fire TV Stick (Mali-450, GLES 2) all sixteen
  compile and link in 160 ms, about 10 ms each.
- A linearly filtered oversized image holds one more column and row of
  texels per join, and a repeating linear mesh one bordered copy of its image
  (made the first time it draws, kept until the image is unloaded).
- A repeat as large as the maximum texture size along a repeating axis draws
  with a seam program: two texture reads per pixel within half a texel of a
  join, four at a corner, one elsewhere, and the arithmetic that finds the
  join at every pixel; on Mali-450 that is about 2.4 times the common
  repeat's cost per pixel. On a GPU whose fragment shaders lack `highp`
  (Utgard has only `mediump`, 10 bits), coordinates into a texture that
  large can't address single texels, in this path or any other.
- Breaking for code that builds `ImageData::Rgba8`, `RenderTexture::Image` or
  `RenderTexture::BitmapFontPage` with struct literals or exhaustive patterns:
  add `alpha` (and `filter` for `ImageData`), or use the constructors. The
  `wrap` fields of `MeshInit` and `RenderMesh` are `MeshWrap`s; code that
  compared them with a `TextureWrap` compares with `MeshWrap::both(wrap)`.
  Hosts set `u_repeat_rect`, `u_repeat_axes` and `u_repeat_seams` from
  `StateCommand::Repeat`.
- One bitmap font still draws a text through one filter (`TextOptions`), so a
  font mixing palette-lookup and premultiplied pages draws them as two texts.
