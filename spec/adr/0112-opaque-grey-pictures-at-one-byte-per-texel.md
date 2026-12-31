# 0112. Opaque grey pictures take one byte per texel on the GPU

- Status: Accepted
- Date: 2026-12-31

## Context

Every full-color image went to the GPU as RGBA8, four bytes per texel. A
picture whose texels are all opaque, each with equal red, green and blue, holds
one byte of information per texel, and games have large ones: fades and wipes
are often a run of full-screen grey pictures drawn with `BlendMode::Subtract`.
46 pictures of 1280 x 720 take 161.7 MiB as RGBA8 and 40.4 MiB at one byte per
texel, on devices where the CPU and the GPU share the RAM.

The GPUs behind GLES, WebGL and compatibility OpenGL read a `LUMINANCE` texture
as (L, L, L, 1), before filtering and blending. The same shaders then give the
same pixels as from RGBA8. Index textures already upload in that format
([ADR 0030](0030-gpu-palettes-atlases-and-large-images.md)).

Godot (`b729a56`) keeps a grey PNG as `FORMAT_L8`, which its GLES renderer
uploads as `GL_LUMINANCE`, and `Image::optimize_channels` finds the smallest
format for any image by looking through it; the game or the importer asks.
Bevy (`dcba428`) turns a grey file into RGBA8 or `R8Unorm` as the loader is set.
LÖVE (`b7fab9f`) decodes every PNG to RGBA. This engine's `ImageData` is always
RGBA8, so no format from a file says a picture is grey, and the result is the
same picture either way, so the renderer looks for itself and there is nothing
to set.

## Decision

- When an image gets a texture of its own, the renderer checks whether every
  texel is opaque and grey. Such an image is held in memory, uploaded and
  counted at one byte per texel. The check stops at the first texel that fails.
- A host asks for this with `RendererBackendCaps::grey_textures`, off by
  default. GLES, WebGL and compatibility OpenGL hosts turn it on.
- These stay RGBA8: images packed in `Atlas` pages, so that pages aren't split
  and draws still batch; images of fewer than 128 x 128 texels, which would give
  back less than 48 KiB each; images larger than the GPU's largest texture,
  which draw from tiles; and the bordered copies that smoothly filtered meshes
  repeat from. So does every image on core-profile OpenGL, whose one-byte `R8`
  reads as red, on the PlayStation Vita, and on the CPU renderer.
- `TexturePixels::read` gives RGBA8 whatever is held, so code that copies or
  changes texels needs to know nothing. Only an upload calls `read_for_upload`,
  which gives one byte per texel for these pictures.
- Pixels made again ([ADR 0110](0110-images-whose-pixels-can-be-made-again.md))
  arrive as RGBA8 and are reduced within their own buffer. They are checked
  first: a picture that isn't opaque grey any more breaks the game's promise and
  counts as not made again, like one of the wrong size. One byte per texel can't
  be transparent, so the texture is then a single transparent RGBA8 texel, which
  never takes more than the picture is counted at.

## Consequences

- An opaque grey picture takes a quarter of the memory, on the GPU and where the
  engine keeps its pixels, with no change in what is drawn. The upload and
  resident budgets, `RenderStats` and `AtlasMemory::standalone_bytes` count what
  it takes, so a game that manages its memory by them keeps more pictures.
- A driver may store the format wider than the engine counts it, as WebGL over
  Direct3D may do (not checked). The pixels are the same and the engine's own
  copy is still a quarter, but the GPU then saves nothing.
- Creating a large image reads its texels up to the first that isn't opaque
  grey. A grey one is read whole, once when it is created and once each time it
  is made again. A picture that is grey but for its last rows costs that too,
  and gains nothing.
- Creating a grey image holds the RGBA8 pixels and the reduced ones together for
  a moment, a quarter more than before for that picture. Others take no more.
- Core-profile OpenGL could do the same with a texture swizzle, and the Vita with
  its own one-byte formats. Neither is done.
- Breaking for hosts outside this repository: `RendererBackendCaps` gains a
  field, and in `rge-gl` `TextureUploadSource::pixels` became `texels`, which
  also gives the size and format to upload in. A host must use both. Games
  change nothing.
