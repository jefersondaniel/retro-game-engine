# 0043. Images get their own texture; atlases are explicit

- Status: Superseded by [0068](0068-atlases-reuse-freed-space-and-free-what-nothing-draws.md) (how an unloaded image's space returns only); the rest stands
- Date: 2026-11-01
- Supersedes: the placement rule of [0030](0030-gpu-palettes-atlases-and-large-images.md) (indexed images up to 512 pixels go into shared index atlas pages); the rest of 0030 stands

## Context

ADR 0030 packed every indexed image up to 512 pixels a side into
renderer-wide 2048 x 2048 index pages. Games that did not know about it paid
costs they could not see: adding a small image during play re-uploaded a
whole page, and unloading images gave back little memory because a page
freed only when all of its images were gone (issue #25). Full-color images
had no packing at all, so a game made of separate PNG files drew one batch
per picture with no way to opt in.

Other engines leave packing to the game. In Godot (95c0fa5) every texture is
its own, and atlases are user-built (`scene/resources/atlas_texture.h`, the
"Texture Atlas" import mode). In Bevy (ae61521) every `Image` is its own
texture, and atlases are user-built with `TextureAtlasBuilder` or
`DynamicTextureAtlasBuilder::add_texture`
(`crates/bevy_image/src/dynamic_texture_atlas_builder.rs`). In LÖVE (ef388d4)
each image is a texture and a `SpriteBatch` draws from one texture the game
chose; releasing it deletes the GL texture at once
(`src/modules/graphics/opengl/Texture.cpp`, `unloadVolatile`). The only
automatic atlases in Godot and Bevy are glyph caches, whose lifetime the
engine controls.

## Decision

- Every image, full-color (`create_image`, `Assets::load_image`) or indexed
  (`create_indexed_image`), gets a texture of its own. Larger than the
  maximum texture size, sprites draw it as tiles (ADR 0030).
- The game packs images by creating an `Atlas` (an owner-scoped store
  handle, `HandleKind::Atlas`) with `Renderer::create_atlas`, adding images
  with `create_image_in`, `create_indexed_image_in` or
  `Assets::load_image_in` (packed when the load completes), and freeing them
  as a unit with `destroy_atlas`.
- An atlas owns two page sets, full-color (RGBA8) and indexed (one byte per
  texel), because one texture has one format and the two draw through
  different shaders. Pages belong to one atlas. The engine sizes them: as
  wide as `min(2048, max texture size)`, starting 64 rows tall and doubling
  as shelves need room, up to square. Images are shelf-packed with a
  one-texel gutter that repeats their edges. An image too large for a page
  gets a texture of its own that still belongs to the atlas.
- Images in an atlas are ordinary `Image` / `IndexedImage` handles. One can
  be unloaded early; its space returns when its page empties. Sprite sheets
  over a packed image offset into its page, and meshes whose UVs repeat or
  leave the image sample a standalone copy.
- `destroy_atlas` unloads every image in the atlas, including images still
  loading into it, with their palette variants, sprite sheets and dependent
  items, in one pass over the items.
- Freed textures leave the GPU in the next frame. The renderer records the
  texture ids of unloaded images, freed pages and their tiles;
  `engine_core::host::take_released_textures` hands them to hosts, which
  pass them to `TextureResidency::queue_released_textures`. The residency
  plans `DeleteResident` for each until a delete is applied, so a skipped
  frame loses none. This applies to every unload, not only to atlases.
- Engine-owned atlases stay automatic: TTF glyph pages and palette pages.
- `ImageSnapshot` carries a `revision`, like index textures, so hosts upload
  an atlas page again when it gains an image.
- The spritesheet view formerly called `Atlas` is `SpriteSheet` (with
  `SpriteRegion` and `SpriteRegionRect`): regions of one image someone
  already packed.

## Consequences

- Costs are predictable: an image a game creates during play uploads only
  its own pixels, and unloading frees its GPU memory in the next frame.
- A game with many small images that does not create an atlas draws one
  batch per texture change. ADR 0030 measured that as costly on low-end
  Android GPUs (44 against 17 draws for its benchmark scene); the cost is now
  visible in `render_stats` and the docs teach when to group pictures.
  `tools/indexed-sprite-bench` creates one atlas per sprite set.
- Images of different atlases never share a batch. Binding several pages per
  draw is a possible later step (backlog: Advanced 2D Renderer Features).
- Adding an image to an atlas still uploads the whole page again; region
  uploads are separate work (issue #25 item 1). Holes left by unloading one
  image are not reused (backlog: Atlas Compaction), which matters less now
  that destroying an atlas frees all its pages.
- A page costs memory in whole rows: a full-color page starts at 512 KiB and
  can reach 16 MiB, an indexed page a quarter of that.
