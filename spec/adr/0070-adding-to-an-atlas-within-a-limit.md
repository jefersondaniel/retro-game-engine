# 0070. Adding to an atlas within a limit, and what each page holds

- Status: Accepted
- Date: 2026-11-11

## Context

ADR 0068 lets a game free a picture from an atlas when nothing draws it,
and tells it what the atlas takes, so a game can keep a cache of pictures
under a budget of its own. Two things were still missing.

- **Knowing before adding.** A game could only add a picture and then look
  at `atlas_memory`. When the picture had grown a page or opened one, freeing
  it again gave back its cell but not the page's rows, which go only with the
  page's last picture. The texels were also already written and the page
  marked for upload.
- **Knowing which pictures to free.** Freeing the coldest pictures frees
  cells across every page, but no page's memory comes back until one empties.
  A cache that must give memory back needs to know which page each picture is
  on and what each page holds, so it can empty one.

The palette pages were not counted anywhere: they belong to the renderer,
and every atlas's indexed pictures draw through them.

Precedent: glyphon's `TextAtlas` reports `PrepareError::AtlasFull` and leaves
the atlas as it was, so its caller can trim and retry. WebRender's texture
cache allocates with `etagere` and evicts by its own policy, choosing what to
evict from what each allocation is used for.

## Decision

- `Renderer::try_create_image_in(atlas, data, most_total_bytes)` and
  `try_create_indexed_image_in(..)` add a picture only where
  `AtlasMemory::total_bytes` stays at most `most_total_bytes`. That total is
  full-color and indexed pages together, plus pictures too large for a
  page. They return `AtlasAdmission::Created(handle)`, or
  `AtlasAdmission::Full(data)` with the data as it was given. On `Full`
  nothing changes: no cell is kept, no page grows or opens, no texel is
  written and no revision moves. Errors stay errors. A place on a page no
  page has to grow for adds nothing, so it is taken even by an atlas
  already over its limit.
- The limit is the caller's, given on each call. The atlas keeps no limit
  of its own, so `create_image_in` and `create_indexed_image_in` take every
  picture as before.
- `Renderer::atlas_pages(atlas, &mut Vec<AtlasPageMemory>)` lists what each
  page takes (`page_bytes`, `cell_bytes`) and how many pictures it holds.
  `image_atlas_page` and `indexed_image_atlas_page` give a picture's
  `AtlasPageId`. No two pages any atlas has had share an id. A picture
  stays on its page while it lives.
- `Renderer::palette_memory() -> PaletteMemory { page_bytes, rows_in_use }`.
  Palette pages stay once made, and rows are shared by palette and mask, so
  their memory is the most rows used at once, in whole pages. Freeing empty
  palette pages is not part of this decision.

## Consequences

- A cache tries to add, and on `Full` frees a picture nothing draws and
  tries again, with the same data. When it must give memory back, it frees
  the pictures of one page, chosen from `atlas_pages`.
- What a picture's place costs is decided where it is placed. A picture
  that fits only by growing a page costs the new rows. One that fits on no
  page costs a new page. One too large for a page costs its own bytes.
- The atlas's placement is unchanged when no limit is given.
