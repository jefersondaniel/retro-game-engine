+++
title = "Fit a game into limited memory"
weight = 51
+++

Suppose the first room plays smoothly and the game closes while the
second loads. Both rooms may fit separately. During the change you
might still have the old room, the new pictures, the compressed files
and the space used to decode them.

Start with a game that can enter and leave one room. Make a list of
what lives through the change, then put a limit on one group of
optional pictures. Keep the player and anything needed to finish the
level outside that group.

## Estimate the peak

Use bytes for the arithmetic. Divide by 1,048,576 for MiB. Here is
a sample budget for the contents of two rooms, before allowing for
the engine or the host.

| What is live at the doorway | Calculation | Bytes |
| --- | --- | ---: |
| Old full-color background | 2048 × 1024 × 4 | 8,388,608 |
| New full-color background | 2048 × 1024 × 4 | 8,388,608 |
| One full-color page of small pictures | 2048 × 512 × 4 | 4,194,304 |
| Ten seconds of decoded stereo sound | 48,000 samples per second × 10 × 2 channels × 2 bytes | 1,920,000 |
| Two grids of 32-bit tile numbers | 2 × 512 × 512 × 4 | 2,097,152 |

That's about **23.8 MiB** for just those payloads. Releasing the old
background before decoding the new one removes 8 MiB from that overlap.
You give up the chance to fade directly between the two pictures.
A small loading screen can cover the gap.

Count the size after decoding. A small compressed file can fill a large
rectangle. An indexed picture uses one byte per pixel plus palette
storage. Use it when the artwork fits a palette. For sound the example
assumes 16-bit samples. [Streaming longer music](@/advanced/advanced-audio.md)
can save decoded space while still keeping compressed bytes and playback
buffers. Count saved copies of levels, queued jobs and temporary vectors
too. Reusing a vector can keep its largest allocation even when empty.

## Check three different numbers

1. Ask `ctx.renderer.atlas_memory(atlas)?.total_bytes()` about one
   [atlas](@/reference/atlas.md). It counts page storage including unused
   cells, plus pictures too large to pack. Adding `cell_bytes` again
   would count part of those pages twice.
2. On OpenGL, read `ctx.render_stats.resident_texture_bytes` after the
   scene has drawn. It describes textures the renderer kept. It misses
   other costs such as geometry, output surfaces and driver allocations.
   The [texture budgets](@/advanced/batching-performance.md#texture-budgets)
   govern uploads and retention. Dropping a texture still leaves the
   game able to draw its image again.
3. Watch the process in the system's memory monitor. Use the same
   reading each time, for example resident memory on desktop. Graphics
   storage may be shared or accounted for separately. Adding all three
   numbers won't give a reliable total. With the
   [CPU renderer](@/advanced/cpu-renderer.md), allow room for the
   drawing buffers even when no textures are uploaded.

Record each reading in the first room, while both rooms are live, and
after the old room has been released and the new one drawn. Repeat the
round trip five times. A high but stable process reading can mean space
kept for reuse. A growing list of live atlases at the same doorway is
a more specific clue. Track the owners as well as bytes.

## Refuse an optional picture before the atlas grows

Use this for pictures you already have as `ImageData`, such as generated
map previews. An ordinary `load_image_in` doesn't take this limit.
Create a separate atlas once with `ctx.renderer.create_atlas()?` and
keep its handle with the previews.

Put this helper beside `impl Game` in `src/lib.rs` with the
[Quick Start](@/quick-start/_index.md) imports. Call it once per new
preview from your loading code. Here the previews may use up to 8 MiB
together in that atlas. The input pixels already occupy memory before
this check.

<!-- BEGIN COMPILED: admit-picture -->

```rust
pub fn cache_picture(
    ctx: &mut FrameContext<'_>,
    atlas: Atlas,
    pixels: ImageData,
) -> engine::Result<Option<Image>> {
    let limit = 8 * 1024 * 1024;
    match ctx.renderer.try_create_image_in(atlas, pixels, limit)? {
        engine::AtlasAdmission::Created(image) => {
            ctx.renderer.prewarm(&SpriteSource::Image(image));
            Ok(Some(image))
        }
        engine::AtlasAdmission::Full(_pixels) => Ok(None),
    }
}
```
<!-- END COMPILED: admit-picture -->

Keep each `Some(image)` in the room and show a placeholder for `None`.
The question mark passes actual errors to the caller. A full atlas is
an expected choice here. To see both outcomes, start with an empty atlas
and a small full-color preview. Try a zero limit first. Expect `None`
and zero atlas bytes. Restore the limit and try again with fresh pixels.
Expect a handle and a rise in page bytes that can exceed the size of
the preview.

`Full` gives back the original pixels and leaves the atlas unchanged.
This helper drops those pixels. If decoding is expensive, keep the
returned data for one retry after making space. Bound that queue too.
The limit checks **growth**. Even an atlas already over the limit can
accept a picture that needs no more bytes.

## Make room and get ready to draw

A hole in a page can take a later picture. Freeing a hole doesn't
shrink the page. Use `atlas_pages` to list page sizes and image counts,
then `image_atlas_page` to find previews sharing a nearly empty page.
Remove unused preview sprites and call `unload_image_if_unused` on
their images. Hidden sprites still hold references. Clearing the last
picture on the page gives back the page's storage.

A large total of empty cells doesn't guarantee a fit. The shape matters
and a limited insert avoids pages the graphics chip may still be reading.
Check `idle_free_bytes` and try on a later frame if the page is busy.
For an entire room, follow the [release order](@/concepts/resource-lifetime.md)
and destroy its private atlas when the room ends.

The helper requests the first upload without drawing. That request
lasts one render. On each following loading frame, repeat `prewarm`
for the accepted images, **without inserting them again**, then check
`has_pending_work`. Use the [loading loop](@/concepts/loading-screens.md)
for the full sequence including file errors. If the pictures won't
stay resident together, try preparing only the first view. Check
[the first playable frame](@/advanced/diagnose-performance.md) for
another burst of uploads before increasing a budget.
