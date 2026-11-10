# 0062. Premultiplied-alpha textures, and images that choose their filter

- Status: Proposed
- Date: 2026-11-10
- Amends: [0032](0032-premultiplied-blending-and-color-transforms.md) (what the shader reads from a texture), [0043](0043-explicit-atlases.md) (what an atlas page may hold)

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
  samples it. `BitmapFontPageData::premultiplied_rgba` is the same for a font
  page. The engine never converts pixels between modes: the game
  premultiplies, once, with the rounding it needs.
- `RenderTexture::Image` and `RenderTexture::BitmapFontPage` carry `alpha`
  next to `filter`. Index textures and TrueType glyph pages are straight.
- `ShaderVariant` gains `premultiplied` (never with `palette`): four more
  programs, twelve in all, compiled with the others. With it the shader
  doesn't multiply the color by the texel's alpha again; it multiplies only by
  the tint's alpha, clamps color to the texel's alpha, inverts against alpha
  (`a - c`) and adds in proportion to it (`c + add * a`). For the same picture
  that is exactly the straight program's result times alpha, so every blend
  mode, tint, layer color and color transform behaves the same for both
  modes; only sampling between texels differs. Blend state is unchanged.
- A batch keeps one alpha mode: draws that differ only in it split.
- Images of both modes and any filters share atlas pages. A page is a texture
  of texels; each draw tells the shader how to read its own, and the page's
  one-texel gutter of repeated edge texels keeps a linear sample at an image's
  edge inside that image, as clamp-to-edge would.
- `ImageData::shrunk_to_fit` keeps both fields, and its `Average` filter
  averages premultiplied pixels as they are.

## Consequences

- A game can draw smoothly scaled pictures without fringes, and match a
  format that premultiplies with its own rounding, on every host: the change
  is in the GLSL shared by GL, GL ES 2/3, WebGL 1/2 and libretro.
- Straight-alpha draws compile to the same shader they did; nothing is added
  to their per-pixel work, vertices or batches. A premultiplied draw does as
  much per-pixel work as a straight one.
- Hosts compile four more small programs at start-up.
- Breaking for code that builds `ImageData::Rgba8`, `RenderTexture::Image` or
  `RenderTexture::BitmapFontPage` with struct literals or exhaustive patterns:
  add `alpha` (and `filter` for `ImageData`), or use the constructors.
- One bitmap font still draws a text through one filter (`TextOptions`), so a
  font mixing palette-lookup and premultiplied pages draws them as two texts.
