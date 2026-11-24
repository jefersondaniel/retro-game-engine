# 0068. Atlases reuse freed space, count their memory, and free only what nothing draws

- Status: Superseded by [0090](0090-symphonia-decodes-mp3-and-ogg-vorbis.md) (dependency set only; the atlas decisions stand)
- Date: 2026-11-11
- Supersedes: [0043](0043-explicit-atlases.md) (how unloaded space returns only), [0050](0050-keep-the-screen-on.md) (dependency set only)

## Context

ADR 0043 let a game unload one image from an atlas, but its space came back
only when its whole page emptied (backlog: Atlas Compaction). A game that keeps
a cache of images under a memory budget, unloading old ones as new ones come
during play, never empties a page, so the pages kept growing. Measured with the
sprite sizes of 59 large real sprite sets, a cache holding 8 MiB of images at a
time grew its pages to 32–85 MiB over 20,000 picks with the old packer. The
game also could not ask what an atlas takes, and freeing an image cost a walk
over every item, removing silently any sprite still drawing it.

Precedent: Godot's glyph shelf packer (`ShelfPackTexture`, godotengine/godot@7a37606),
Bevy's `DynamicTextureAtlasBuilder` (bevyengine/bevy@03ed5a2) and LÖVE's font
texture (`Font::createTexture`, love2d/love@def2451) never give one rectangle
back; they drop whole textures. WebRender's texture cache and glyphon's glyph
atlas, which evict during play, allocate with `etagere`, whose shelves give
each cell back and merge free neighbours.

## Decision

- Atlas pages are packed by `etagere::AtlasAllocator` (0.3, no default
  features; brings `euclid`). Unloading an image gives its cell back for the
  next image; a page whose last image goes is still freed whole. A page keeps
  growing a doubling at a time to the rows its cells need, and an image goes
  on a page whose allocator places it within its rows when one does. A page
  takes at most 32,000 images, which keeps the allocator's 16-bit numbering
  within range.
- `Renderer::atlas_memory(atlas) -> AtlasMemory { page_bytes, cell_bytes,
  standalone_bytes }`: what the pages take, whole rows; what images' cells
  take of them; and images too large for a page. A game sets its own budget on
  these. The engine has no budget or eviction of its own for atlases.
- The renderer counts the sprites and meshes drawing each image, sprite region
  and palette variant, hidden ones too. `unload_image_if_unused`,
  `unload_indexed_image_if_unused` and `destroy_palette_variant_if_unused`
  free a resource only when nothing draws it, and return whether they did. The
  destructive `unload_*` and `destroy_*` stay. Freeing what nothing draws walks
  no items, and an indexed image keeps a list of its variants.
- Dependency set, by crate: as in 0050, plus `etagere` in `engine-core`.

## Consequences

- A cache's pages level off. With the same sets and picks they peaked at
  16–28 MiB instead of 32–85, and a cache capped by `page_bytes` holds about
  half its cap in images (median 0.45–0.52, worst 0.25 for the largest
  sprites). Packing a whole set at once takes 1.8% less than before overall
  (1.40 against 1.43 times its images), but up to 29% more for some small sets,
  as `etagere` rounds shelf heights up to 8, 16, 32 or 64 rows so that freed
  shelves fit other images.
- Moving live images out of a sparse page into other pages' free cells could
  raise what a capped cache holds toward the 0.71 of whole packing. It costs
  copies and uploads during play, and stays in the backlog (Atlas Compaction).
- Every change of an item's source updates a count in a map, which allocates
  only while the map grows to its largest size.
