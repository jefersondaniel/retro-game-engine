+++
title = "Atlas"
+++

`Atlas` is a group of separate images that the engine packs into shared textures, its pages, so their sprites draw in few draw calls. The game creates it, adds images with `Renderer::create_image_in`, `Renderer::create_indexed_image_in` or `Assets::load_image_in`, and destroys it when the images are no longer needed.

Every image gets a texture of its own unless it is created in an atlas. Full-color and indexed images keep separate pages inside one atlas; indexed sprites of one atlas batch together whatever their palettes. The engine sizes the pages from the GPU limit (at most 2048 pixels a side, growing in height as images arrive), and an image too large for a page gets a texture of its own that still belongs to the atlas. Images of different atlases never share a page.

`Renderer::destroy_atlas` unloads every image in the atlas, including images still loading into it, their palette variants and sprite sheets, and the sprites and meshes showing them; hosts free the pages on the GPU in the next frame. One image can still leave early with `unload_image` or `unload_indexed_image`, and a later image that fits can reuse its space; a page whose images are all gone is freed. `Renderer::atlas_memory` tells what an atlas takes, so a game that keeps a cache of pictures can hold it under a budget, freeing old ones with `unload_image_if_unused` or `unload_indexed_image_if_unused`: they free a picture only when no sprite or mesh draws it, hidden ones too.

Such a cache adds pictures with `Renderer::try_create_image_in` or `Renderer::try_create_indexed_image_in`, which add one only while the atlas then takes at most a given number of bytes. When it would take more, nothing changes: `AtlasAdmission::Full` hands the data back, so the cache can free a picture nothing draws and try again without decoding it twice. Freeing a picture frees its cell, but a page's memory goes only with its last picture: `Renderer::atlas_pages` lists what each page takes and holds, and `Renderer::image_atlas_page` and `Renderer::indexed_image_atlas_page` say which page a picture lies on, so the cache can free the pictures of one page to give its memory back.

## Use it

Group images that are used and freed together: one atlas per level, screen or character. A few large images, such as backgrounds, are better on their own textures. Adding an image can upload just its area and border. A new page, a page that grows, or a page missing older changes can require a whole upload.

The GPU may still be drawing earlier frames from a page, and writing into such a page makes tile-based GPUs copy it whole. The engine prefers an idle or new page. An ordinary insert can reuse a busy page when four busy pages already have room. Inserts with a byte limit avoid that fallback. `AtlasMemory::idle_free_bytes` is the room they can take now. An atlas whose images come and go during play, with pages freed whole to stay within a budget, can ask for smaller pages with `Renderer::create_atlas_with(AtlasConfig { page_size })`: each page then frees less at a time and costs less to copy.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-atlas -->

```rust
/// One level's pictures, packed together and freed together.
pub struct LevelPictures {
    pub atlas: Atlas,
    pub coin: Image,
    pub key: Image,
    pub enemy: IndexedImage,
}
pub fn load_level_pictures(
    ctx: &mut FrameContext<'_>,
    enemy: IndexedImageData,
) -> anyhow::Result<LevelPictures> {
    let atlas = ctx.renderer.create_atlas()?;
    // Files are packed when they finish loading; use the handles at once.
    let coin = ctx.assets.load_image_in(atlas, "items/coin.png");
    let key = ctx.assets.load_image_in(atlas, "items/key.png");
    // Indexed pictures get pages of their own inside the same atlas.
    let enemy = ctx.renderer.create_indexed_image_in(atlas, enemy)?;
    Ok(LevelPictures {
        atlas,
        coin,
        key,
        enemy,
    })
}
pub fn leave_level(ctx: &mut FrameContext<'_>, pictures: LevelPictures) -> anyhow::Result<()> {
    // Every image in the atlas, and every sprite showing one, goes at once.
    ctx.renderer.destroy_atlas(pictures.atlas)
}
```
<!-- END COMPILED: reference-atlas -->

<!-- API: engine::Atlas -->

<!-- API: engine::AtlasConfig -->

<!-- API: engine::AtlasMemory -->

<!-- API: engine::AtlasAdmission -->

<!-- API: engine::AtlasPageId -->

<!-- API: engine::AtlasPageMemory -->

## Continue

Related types: [Image](@/reference/image.md), [IndexedImage](@/reference/indexed-image.md), [SpriteSheet](@/reference/sprite-sheet.md), [Assets](@/reference/assets.md).

[Sprite sheets and atlases](@/concepts/sprite-sheets-atlases.md) explains when to use an atlas, a sprite sheet, or neither. [Freeing resources](@/concepts/resource-lifetime.md) lists what each cleanup call removes.
