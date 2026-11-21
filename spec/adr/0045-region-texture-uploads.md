# 0045. Textures that change in place upload only what changed

- Status: Accepted
- Date: 2026-11-01
- Amended by: [0082](0082-the-web-host-checks-gl-errors-where-storage-is-allocated.md) (the web host doesn't check region uploads, so a failed one leaves texels stale)

## Context

Some engine-owned textures change while they are on the GPU: an atlas page
when an image is added to it, a palette page when a palette row is written,
and a TTF glyph page when new glyphs are rasterized. Each write bumped the
texture's revision, and hosts then uploaded the whole texture again
([ADR 0020](0020-per-frame-texture-upload-budget.md)): a 64×64 image added to
a 2048×2048 indexed atlas page sent 4 MiB, a palette row write sent the
whole 256 KiB palette page, and a new glyph sent its 1 MiB page (issue #25
item 1). Glyph pages also copied their 1 MiB of pixels into a new snapshot on
every frame that added a glyph.

Precedent: LÖVE (ef388d4) writes each new glyph into its font texture with
`glTexSubImage2D` (`src/modules/graphics/Font.cpp`, `addGlyph` calls
`Texture::replacePixels` with the glyph rectangle). Godot (95c0fa5,
`scene/resources/image_texture.cpp`, `ImageTexture::update`) and Bevy
(ae61521, `crates/bevy_render/src/texture/gpu_image.rs`,
`write_texture_data`) replace the whole texture.

## Decision

- **A change log per texture.** Snapshots of textures that change in place
  carry an `engine_core::TextureChanges`: the rectangles written, each with
  the revision the write produced. Atlas pages log the image's cell with its
  gutter, palette pages log the row, and glyph pages log the glyph.
  Rectangles in the same columns that touch merge, so consecutive palette
  rows become one. The log keeps at most 32 rectangles; older ones are
  dropped and raise its floor, the oldest revision it can bring up to date.
  Textures that never change (images with their own texture, bitmap font
  pages) carry an empty log.
- **A region action.** When a resident texture of the same size is behind,
  engine-gl plans `TextureAction::UploadRegions { since, .. }` if the log
  covers every write after the resident's revision, with at most 16
  rectangles that together cover at most half the texture. It spends only
  those bytes from the upload budget. Otherwise it uploads the whole texture
  as before. First use, eviction, and context loss always upload whole.
- **Hosts** upload each rectangle with `glTexSubImage2D` / `texSubImage2D`
  in the texture's own format. GLES2 and WebGL1 have no
  `UNPACK_ROW_LENGTH`, so rows of a rectangle narrower than the texture are
  packed into a reused host buffer (`engine_gl::region_texels`). Uploads read
  the snapshot's current pixels, so sending a rectangle twice is harmless,
  and a failed upload leaves the resident at its old revision to be sent
  again.
- **No page copies.** Hosts drop texture snapshots after each render
  ([ADR 0044](0044-cached-layer-runs.md)), so writers change pixels in place.
  A snapshot still held is copied before a write. Glyph pages keep one
  copy-on-write buffer instead of a mirror copied every frame.
- `RenderStats::uploaded_texture_bytes` reports the bytes sent, so games can
  see what a change cost.

## Consequences

- Adding a 64×64 image to a resident atlas page uploads 4,356 bytes (its
  66×66 cell) instead of the page; a palette row write uploads 1 KiB; a new
  glyph uploads its own rectangle. The whole-page uploads named in the
  consequences of [ADR 0030](0030-gpu-palettes-atlases-and-large-images.md)
  (palette swaps) and [ADR 0043](0043-explicit-atlases.md) (adding an image to
  an atlas) no longer happen once the page is resident.
- A texture that missed many writes, for example one not drawn for a while,
  still uploads whole once.
- Some mobile drivers copy a texture that is changed while an earlier frame
  still reads it, so a region write can cost a driver-side copy. That is no
  worse than the whole upload it replaces.
- The first upload of a new atlas page still sends the whole page, including
  rows not yet used.
- Glyph pages save 1 MiB of memory each.
