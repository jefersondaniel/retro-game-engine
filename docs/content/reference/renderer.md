+++
title = "Renderer"
[extra]
generated_by = "docs-generator"
+++

`Renderer` owns retained presentation state: layers, sprites, meshes, text and their renderable resources. Create items once and patch them when game state changes; the host extracts the resulting scene after the callback rather than asking the game to replay a draw list.

Resource handles and item IDs are scoped to this owner. Methods validate type, ownership and resource availability. A pending image can already back a sprite: the item exists but contributes no visible primitive until installation succeeds.

## Use it

Call this helper from Game::new or a scene-construction phase. Keep the returned FlagResources in game-owned scene state for later mutation and cleanup.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-sprite -->

```rust
pub struct FlagResources {
    pub image: Image,
    pub layer: LayerId,
    pub item: ItemId,
}
pub fn create_flag(ctx: &mut FrameContext<'_>) -> anyhow::Result<FlagResources> {
    let image = ctx.assets.load_image("game/flag.png");
    let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
    let item = ctx.renderer.create_sprite(
        SpriteSource::Image(image),
        SpriteInit::new(layer)
            .position(vec2(32.0, 48.0))
            .origin(vec2(8.0, 8.0)),
    )?;
    ctx.renderer
        .update_sprite(item, SpriteMutation::new().flip_h(true).z(2))?;
    Ok(FlagResources { image, layer, item })
}
```
<!-- END COMPILED: reference-sprite -->

<a id="api-engine-3a-3aRenderer"></a>

## API: `engine::Renderer`

```rust
struct Renderer
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L196)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::Renderer::atlas_memory](#api-engine-3a-3aRenderer-3a-3aatlas-5fmemory) | <code>fn atlas_memory(&amp;self, atlas: engine::Atlas) -&gt; engine::Result&lt;engine::AtlasMemory&gt;</code> | What `atlas` takes in memory now, a few sums over its pages. The same bytes go to the GPU once its images are drawn. |
| [engine::Renderer::atlas_pages](#api-engine-3a-3aRenderer-3a-3aatlas-5fpages) | <code>fn atlas_pages(&amp;self, atlas: engine::Atlas, into: &amp;mut alloc::vec::Vec&lt;engine::AtlasPageMemory&gt;) -&gt; engine::Result&lt;()&gt;</code> | What each page of `atlas` takes and holds, full-color pages first, into `into`, emptied first. Pages are listed in no particular order. |
| [engine::Renderer::busy_texture_writes](#api-engine-3a-3aRenderer-3a-3abusy-5ftexture-5fwrites) | <code>fn busy_texture_writes(&amp;self) -&gt; u64</code> | Writes so far that had to go into a texture a submitted frame may still be reading, so the GPU may have copied it (ADR 0071): atlas, palette and glyph pages all count. |
| [engine::Renderer::clear_color](#api-engine-3a-3aRenderer-3a-3aclear-5fcolor) | <code>fn clear_color(&amp;self) -&gt; engine::Color</code> | Returns the current background clear color. This is independent of retained item color modulation and blending. |
| [engine::Renderer::clear_layer_clip](#api-engine-3a-3aRenderer-3a-3aclear-5flayer-5fclip) | <code>fn clear_layer_clip(&amp;mut self, layer: engine::LayerId) -&gt; engine::Result&lt;()&gt;</code> | Removes the layer's clip without changing its transform or the clips of individual items. |
| [engine::Renderer::clear_mode](#api-engine-3a-3aRenderer-3a-3aclear-5fmode) | <code>fn clear_mode(&amp;self) -&gt; engine::ClearMode</code> | Whether frames start from the clear color or from the frame before. Starts as `ClearMode::Always`. |
| [engine::Renderer::create_atlas](#api-engine-3a-3aRenderer-3a-3acreate-5fatlas) | <code>fn create_atlas(&amp;mut self) -&gt; engine::Result&lt;engine::Atlas&gt;</code> | An empty atlas. Its texture pages are made as images are added. |
| [engine::Renderer::create_atlas_with](#api-engine-3a-3aRenderer-3a-3acreate-5fatlas-5fwith) | <code>fn create_atlas_with(&amp;mut self, config: engine::AtlasConfig) -&gt; engine::Result&lt;engine::Atlas&gt;</code> | An empty atlas whose pages are laid out as `config` says. |
| [engine::Renderer::create_bitmap_font](#api-engine-3a-3aRenderer-3a-3acreate-5fbitmap-5ffont) | <code>fn create_bitmap_font(&amp;mut self, data: engine::BitmapFontData) -&gt; engine::Result&lt;engine::Font&gt;</code> | Installs built bitmap-font data after checking each page against current texture limits. It does not parse an external bitmap-font metadata format. |
| [engine::Renderer::create_image](#api-engine-3a-3aRenderer-3a-3acreate-5fimage) | <code>fn create_image(&amp;mut self, data: engine::ImageData) -&gt; engine::Result&lt;engine::Image&gt;</code> | An image with a texture of its own. To draw many small images in few draws, create them in an `Atlas` instead (`create_image_in`). |
| [engine::Renderer::create_image_in](#api-engine-3a-3aRenderer-3a-3acreate-5fimage-5fin) | <code>fn create_image_in(&amp;mut self, atlas: engine::Atlas, data: engine::ImageData) -&gt; engine::Result&lt;engine::Image&gt;</code> | A full-color image packed into `atlas`'s pages, so its sprites batch with the atlas's other images. It is freed with the atlas, or alone with `unload_image`. |
| [engine::Renderer::create_indexed_image](#api-engine-3a-3aRenderer-3a-3acreate-5findexed-5fimage) | <code>fn create_indexed_image(&amp;mut self, data: engine::IndexedImageData) -&gt; engine::Result&lt;engine::IndexedImage&gt;</code> | An indexed image with a texture of its own, whatever its size; one larger than the maximum texture size draws as tiles. To batch many small indexed images, create them in an `Atlas` instead (`create_indexed_image_in`, ADR 0043). |
| [engine::Renderer::create_indexed_image_from_view](#api-engine-3a-3aRenderer-3a-3acreate-5findexed-5fimage-5ffrom-5fview) | <code>fn create_indexed_image_from_view(&amp;mut self, image: engine::IndexedImageView&lt;'_&gt;) -&gt; engine::Result&lt;engine::IndexedImage&gt;</code> | `create_indexed_image` from indices the caller keeps: they are copied before this returns, so one buffer can be decoded into and lent again for each image of a long run (ADR 0091). The image is the same as the one `IndexedImageData` with those indices makes. |
| [engine::Renderer::create_indexed_image_in](#api-engine-3a-3aRenderer-3a-3acreate-5findexed-5fimage-5fin) | <code>fn create_indexed_image_in(&amp;mut self, atlas: engine::Atlas, data: engine::IndexedImageData) -&gt; engine::Result&lt;engine::IndexedImage&gt;</code> | An indexed image packed into `atlas`'s index pages. Sprites of its palette variants batch with the atlas's other indexed images, whatever their palettes. |
| [engine::Renderer::create_indexed_image_in_from_view](#api-engine-3a-3aRenderer-3a-3acreate-5findexed-5fimage-5fin-5ffrom-5fview) | <code>fn create_indexed_image_in_from_view(&amp;mut self, atlas: engine::Atlas, image: engine::IndexedImageView&lt;'_&gt;) -&gt; engine::Result&lt;engine::IndexedImage&gt;</code> | `create_indexed_image_in` from indices the caller keeps: they are copied into a page, or into a texture of the image's own when it is too large for one, before this returns (ADR 0091). The image is the same as the one `IndexedImageData` with those indices makes. |
| [engine::Renderer::create_layer](#api-engine-3a-3aRenderer-3a-3acreate-5flayer) | <code>fn create_layer(&amp;mut self, config: engine::LayerConfig) -&gt; engine::Result&lt;engine::LayerId&gt;</code> | Creates an owner-local layer with the requested ordering priority. Store the returned LayerId for transforms, clipping and scene cleanup. |
| [engine::Renderer::create_mesh](#api-engine-3a-3aRenderer-3a-3acreate-5fmesh) | <code>fn create_mesh(&amp;mut self, init: engine::MeshInit) -&gt; engine::Result&lt;engine::ItemId&gt;</code> | Creates retained indexed geometry with its source, layer and draw state. Sprite-region UV/wrap restrictions are validated before insertion. |
| [engine::Renderer::create_sprite](#api-engine-3a-3aRenderer-3a-3acreate-5fsprite) | <code>fn create_sprite(&amp;mut self, source: engine::SpriteSource, init: engine::SpriteInit) -&gt; engine::Result&lt;engine::ItemId&gt;</code> | Creates a retained textured quad from source and initialization. Pending sources are allowed; the returned ItemId persists through later typed updates. |
| [engine::Renderer::create_sprite_sheet](#api-engine-3a-3aRenderer-3a-3acreate-5fsprite-5fsheet) | <code>fn create_sprite_sheet(&amp;mut self, image: engine::Image) -&gt; engine::Result&lt;engine::SpriteSheet&gt;</code> | Starts naming rectangles of one picture that an artist or a packing tool already laid out, so sprites can show its parts; add each rectangle with sprite_region. It reads no sheet file format and copies no pixels. The picture may itself be in an Atlas. |
| [engine::Renderer::create_text](#api-engine-3a-3aRenderer-3a-3acreate-5ftext) | <code>fn create_text(&amp;mut self, init: engine::TextInit) -&gt; engine::Result&lt;engine::ItemId&gt;</code> | Creates a retained text item from a font-first TextInit. Zero font size is rejected; pending fonts may be used before installation. |
| [engine::Renderer::create_ttf_font](#api-engine-3a-3aRenderer-3a-3acreate-5fttf-5ffont) | <code>fn create_ttf_font(&amp;mut self, data: engine::TtfFontData) -&gt; engine::Result&lt;engine::Font&gt;</code> | Creates a ready Font from pure validated TTF data. Glyph rasterization remains renderer-managed as text uses the font. |
| [engine::Renderer::destroy_atlas](#api-engine-3a-3aRenderer-3a-3adestroy-5fatlas) | <code>fn destroy_atlas(&amp;mut self, atlas: engine::Atlas) -&gt; engine::Result&lt;()&gt;</code> | Unload every image in `atlas` (and images still loading into it), their palette variants and sprite sheets, and the sprites and meshes showing them, then free its pages. Destroying a destroyed or foreign atlas does nothing. |
| [engine::Renderer::destroy_item](#api-engine-3a-3aRenderer-3a-3adestroy-5fitem) | <code>fn destroy_item(&amp;mut self, item: engine::ItemId) -&gt; engine::Result&lt;()&gt;</code> | Removes a retained sprite, mesh or text item. It is idempotent cleanup; later typed updates on that ID are stale. |
| [engine::Renderer::destroy_layer](#api-engine-3a-3aRenderer-3a-3adestroy-5flayer) | <code>fn destroy_layer(&amp;mut self, layer: engine::LayerId) -&gt; engine::Result&lt;()&gt;</code> | Removes the layer and all retained items in it. Separately loaded image/font/audio resources still require their own owner cleanup. |
| [engine::Renderer::destroy_palette_variant](#api-engine-3a-3aRenderer-3a-3adestroy-5fpalette-5fvariant) | <code>fn destroy_palette_variant(&amp;mut self, variant: engine::PaletteVariant) -&gt; engine::Result&lt;()&gt;</code> | Removes a variant and its dependent retained items and cache entry. Repeated or foreign cleanup is idempotent. |
| [engine::Renderer::destroy_palette_variant_if_unused](#api-engine-3a-3aRenderer-3a-3adestroy-5fpalette-5fvariant-5fif-5funused) | <code>fn destroy_palette_variant_if_unused(&amp;mut self, variant: engine::PaletteVariant) -&gt; engine::Result&lt;bool&gt;</code> | Destroy `variant` as [`destroy_palette_variant`](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3adestroy-5fpalette-5fvariant) does, unless a sprite or mesh still draws it. True when it is gone (or was already), false when something draws it, and then nothing changes. |
| [engine::Renderer::destroy_sprite_region](#api-engine-3a-3aRenderer-3a-3adestroy-5fsprite-5fregion) | <code>fn destroy_sprite_region(&amp;mut self, region: engine::SpriteRegion) -&gt; engine::Result&lt;()&gt;</code> | Removes one region and items that depend on it. Repeated cleanup is idempotent; other regions of the same sheet remain independent. |
| [engine::Renderer::destroy_sprite_sheet](#api-engine-3a-3aRenderer-3a-3adestroy-5fsprite-5fsheet) | <code>fn destroy_sprite_sheet(&amp;mut self, sheet: engine::SpriteSheet) -&gt; engine::Result&lt;()&gt;</code> | Removes the sprite sheet, its regions and dependent retained items. The separately owned source image stays loaded. |
| [engine::Renderer::font_error](#api-engine-3a-3aRenderer-3a-3afont-5ferror) | <code>fn font_error(&amp;self, font: engine::Font) -&gt; engine::Result&lt;core::option::Option&lt;alloc::string::String&gt;&gt;</code> | Returns the retained font's failure message, including decode/install errors. Invalid handles fail the query rather than returning an unrelated font's message. |
| [engine::Renderer::font_metrics](#api-engine-3a-3aRenderer-3a-3afont-5fmetrics) | <code>fn font_metrics(&amp;self, font: engine::Font, font_size_px: u32) -&gt; engine::Result&lt;core::option::Option&lt;engine::FontMetrics&gt;&gt;</code> | `font`'s ascent, descent and line height at `font_size_px`, in logical units, before any `scale`. `None` while the font is loading or after it failed. |
| [engine::Renderer::font_status](#api-engine-3a-3aRenderer-3a-3afont-5fstatus) | <code>fn font_status(&amp;self, font: engine::Font) -&gt; engine::Result&lt;engine::ResourceStatus&gt;</code> | Reports this font's loading/installing/ready/failed state. Text can already retain a pending font; a failed font does not produce glyphs. |
| [engine::Renderer::frame_image](#api-engine-3a-3aRenderer-3a-3aframe-5fimage) | <code>fn frame_image(&amp;self) -&gt; engine::FrameImage</code> | Whether cleared frames are drawn into the kept offscreen image too. Starts as `FrameImage::WhenNeeded`. |
| [engine::Renderer::has_pending_work](#api-engine-3a-3aRenderer-3a-3ahas-5fpending-5fwork) | <code>fn has_pending_work(&amp;self) -&gt; bool</code> | Whether the renderer is still catching up: an image or font that a retained item or a prewarm request uses is still loading, the last render put off a prewarm upload to a later frame, or a source prewarmed this frame has not been uploaded yet. Call it after this frame's [`prewarm`](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aprewarm) requests; once it is false, everything those requests and the visible part of the retained scene use is on the GPU. Items outside the screen are culled and not uploaded (ADR 0046), though their loading files still count: prewarm what must show the moment it scrolls in. |
| [engine::Renderer::image_atlas_page](#api-engine-3a-3aRenderer-3a-3aimage-5fatlas-5fpage) | <code>fn image_atlas_page(&amp;self, image: engine::Image) -&gt; core::option::Option&lt;engine::AtlasPageId&gt;</code> | The page of `atlas` a full-color image lies on. `None` for an image not on a page: loading, too large for one (a texture of its own), not in an atlas, or unloaded. An image stays on its page while it lives. |
| [engine::Renderer::image_dimensions](#api-engine-3a-3aRenderer-3a-3aimage-5fdimensions) | <code>fn image_dimensions(&amp;self, image: engine::Image) -&gt; engine::Result&lt;core::option::Option&lt;(u32, u32)&gt;&gt;</code> | Returns dimensions when CPU image data is available, including installation. Loading or failed resources have no dimensions; stale handles return an error. |
| [engine::Renderer::image_error](#api-engine-3a-3aRenderer-3a-3aimage-5ferror) | <code>fn image_error(&amp;self, image: engine::Image) -&gt; engine::Result&lt;core::option::Option&lt;alloc::string::String&gt;&gt;</code> | Returns a stored image failure message if present. Use with status for diagnostics rather than polling before ordinary pending-sprite construction. |
| [engine::Renderer::image_status](#api-engine-3a-3aRenderer-3a-3aimage-5fstatus) | <code>fn image_status(&amp;self, image: engine::Image) -&gt; engine::Result&lt;engine::ResourceStatus&gt;</code> | Reports loading, installation, readiness or stored failure for an image owned by this renderer. Stale or foreign handles fail the query. |
| [engine::Renderer::indexed_image_atlas_page](#api-engine-3a-3aRenderer-3a-3aindexed-5fimage-5fatlas-5fpage) | <code>fn indexed_image_atlas_page(&amp;self, image: engine::IndexedImage) -&gt; core::option::Option&lt;engine::AtlasPageId&gt;</code> | The page of its atlas an indexed image lies on, as `image_atlas_page`. |
| [engine::Renderer::max_logical_viewport_size](#api-engine-3a-3aRenderer-3a-3amax-5flogical-5fviewport-5fsize) | <code>fn max_logical_viewport_size(&amp;self) -&gt; engine::UVec2</code> | Reports the currently supported logical size limit used for viewport validation. A host capability refresh can change this limit. |
| [engine::Renderer::max_texture_size](#api-engine-3a-3aRenderer-3a-3amax-5ftexture-5fsize) | <code>fn max_texture_size(&amp;self) -&gt; u32</code> | The largest texture side the host's GPU accepts. Images larger than this still draw, as tiles (ADR 0030); games that pack or split their own images can size them from it. |
| [engine::Renderer::measure_text](#api-engine-3a-3aRenderer-3a-3ameasure-5ftext) | <code>fn measure_text(&amp;self, font: engine::Font, font_size_px: u32, text: &amp;str) -&gt; engine::Result&lt;core::option::Option&lt;engine::Vec2&gt;&gt;</code> | The box `text` covers when drawn with `font` at `font_size_px` and no wrapping: the widest line by the line count times the line height, in logical units, before any `scale`. Lines break at `\n`. `None` while the font is loading or after it failed. |
| [engine::Renderer::palette_memory](#api-engine-3a-3aRenderer-3a-3apalette-5fmemory) | <code>fn palette_memory(&amp;self) -&gt; engine::PaletteMemory</code> | What the palette pages of every palette variant take now (ADR 0070). They belong to the renderer, not to an atlas: every atlas's indexed images draw through them. |
| [engine::Renderer::palette_variant](#api-engine-3a-3aRenderer-3a-3apalette-5fvariant) | <code>fn palette_variant(&amp;mut self, source: engine::IndexedImage, palette: engine::Palette, policy: engine::MaskPolicy) -&gt; engine::Result&lt;engine::PaletteVariant&gt;</code> | Returns the cached or new variant for source, palette and mask policy. Identical requests alias one entry, and variants with the same palette and policy share one palette row; index and cap checks occur before insertion. |
| [engine::Renderer::present_color](#api-engine-3a-3aRenderer-3a-3apresent-5fcolor) | <code>fn present_color(&amp;self) -&gt; engine::PresentColor</code> | The color change applied to the whole picture as it is shown. Starts as `PresentColor::identity()`. |
| [engine::Renderer::present_filter](#api-engine-3a-3aRenderer-3a-3apresent-5ffilter) | <code>fn present_filter(&amp;self) -&gt; engine::PresentFilter</code> | How hosts scale the offscreen image onto the output. Starts as `GameConfig::present_filter`. |
| [engine::Renderer::prewarm](#api-engine-3a-3aRenderer-3a-3aprewarm) | <code>fn prewarm(&amp;mut self, source: &amp;engine::SpriteSource)</code> | Ask the next render to upload the textures `source` draws from, and keep them recently used, without drawing anything: its image or its atlas page, its palette page, or every tile of an image larger than the maximum texture size. Prewarming one image of an atlas uploads its whole page. Prewarm uploads take only what the frame's upload budget leaves after its real draws, which always upload (ADR 0069), so a large set takes several frames. Requests last one render: repeat them each frame of a loading screen until [`has_pending_work`](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3ahas-5fpending-5fwork) is false, after which the first draw of every requested source uploads nothing. A source whose image is still loading is uploaded once it arrives. |
| [engine::Renderer::prewarm_mesh](#api-engine-3a-3aRenderer-3a-3aprewarm-5fmesh) | <code>fn prewarm_mesh(&amp;mut self, source: engine::MeshSource, wrap: impl core::convert::Into&lt;engine::MeshWrap&gt;)</code> | Like [`prewarm`](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aprewarm), for what a mesh of `source` that wraps as `wrap`, with UVs within 0..=1 along any axis it clamps, samples. That can be a texture of its own: a linearly filtered image that repeats samples a copy bordered for its wrap, made and uploaded at its first draw otherwise. Prewarm each wrap a mesh may switch to, so switching while the game runs makes and uploads nothing. |
| [engine::Renderer::render_resolution](#api-engine-3a-3aRenderer-3a-3arender-5fresolution) | <code>fn render_resolution(&amp;self) -&gt; engine::RenderResolution</code> | Where hosts rasterize: at the output's resolution or at the logical size. Starts as `GameConfig::render_resolution`. |
| [engine::Renderer::repeat_frame](#api-engine-3a-3aRenderer-3a-3arepeat-5fframe) | <code>fn repeat_frame(&amp;mut self)</code> | Show the last frame again on the next render instead of drawing it. It is for a frame in which the game advanced nothing (under `ClearMode::Never`, drawing it again would draw over the kept image twice, so translucent pictures would build up with the display's rate), and for one the game isn't ready to show, such as one waiting for uploads or for a file: what the layers hold then isn't shown, whatever changed. Hosts present the kept image as it is under either clear mode, and still upload what was prewarmed. It holds for one render. |
| [engine::Renderer::required_frame_image](#api-engine-3a-3aRenderer-3a-3arequired-5fframe-5fimage) | <code>fn required_frame_image(&amp;self) -&gt; engine::FrameImage</code> | The image hosts draw this frame into: `Kept` while frames aren't cleared or the picture is shown with a color change, whatever `frame_image` says. |
| [engine::Renderer::set_clear_color](#api-engine-3a-3aRenderer-3a-3aset-5fclear-5fcolor) | <code>fn set_clear_color(&amp;mut self, color: engine::Color)</code> | Changes the background used by subsequent renders. It does not create an item or change the color of existing sprites. |
| [engine::Renderer::set_clear_mode](#api-engine-3a-3aRenderer-3a-3aset-5fclear-5fmode) | <code>fn set_clear_mode(&amp;mut self, mode: engine::ClearMode)</code> | Stop or resume clearing, from the next rendered frame. `Never` costs an offscreen image and, where the render resolution has none, a copy to the output each frame; see `ClearMode::Never`. |
| [engine::Renderer::set_frame_image](#api-engine-3a-3aRenderer-3a-3aset-5fframe-5fimage) | <code>fn set_frame_image(&amp;mut self, image: engine::FrameImage)</code> | Ask for every frame to be drawn into the kept image (`Kept`), from the next rendered frame, before a game stops clearing; see `FrameImage::Kept` for its cost. |
| [engine::Renderer::set_layer_clip](#api-engine-3a-3aRenderer-3a-3aset-5flayer-5fclip) | <code>fn set_layer_clip(&amp;mut self, layer: engine::LayerId, clip: engine::LayerClip) -&gt; engine::Result&lt;()&gt;</code> | Assigns a layer- or screen-space clip to the layer. It combines with each item's clip when final scissor bounds are resolved. |
| [engine::Renderer::set_layer_color](#api-engine-3a-3aRenderer-3a-3aset-5flayer-5fcolor) | <code>fn set_layer_color(&amp;mut self, layer: engine::LayerId, color: engine::LayerColor) -&gt; engine::Result&lt;()&gt;</code> | Apply a color effect to everything on a layer: fade it to black or white, tint it, or fade it out. Like `set_layer_transform`, this changes a value the graphics chip reads as it draws, so it never rebuilds the layer (ADR 0051). |
| [engine::Renderer::set_layer_transform](#api-engine-3a-3aRenderer-3a-3aset-5flayer-5ftransform) | <code>fn set_layer_transform(&amp;mut self, layer: engine::LayerId, transform: engine::Transform2D) -&gt; engine::Result&lt;()&gt;</code> | Replaces the layer transform applied after each item's local transform. Use a camera translation here rather than moving every world item. |
| [engine::Renderer::set_layer_visible](#api-engine-3a-3aRenderer-3a-3aset-5flayer-5fvisible) | <code>fn set_layer_visible(&amp;mut self, layer: engine::LayerId, visible: bool) -&gt; engine::Result&lt;()&gt;</code> | Show or hide every item on a layer without changing the items' own `visible`: an item draws when both it and its layer are visible. |
| [engine::Renderer::set_logical_viewport](#api-engine-3a-3aRenderer-3a-3aset-5flogical-5fviewport) | <code>fn set_logical_viewport(&amp;mut self, viewport: engine::ViewportConfig) -&gt; engine::Result&lt;()&gt;</code> | Validates and applies a logical size/projection change atomically. Current input is already sampled; later frames use the updated mapping. |
| [engine::Renderer::set_present_color](#api-engine-3a-3aRenderer-3a-3aset-5fpresent-5fcolor) | <code>fn set_present_color(&amp;mut self, color: engine::PresentColor)</code> | Change the whole picture as it is shown, from the next rendered frame, without changing what was drawn; see `PresentColor`. Where the render resolution has no offscreen image, anything but the identity costs one, and a copy to the output each frame, until the identity is back; the image then stays allocated. |
| [engine::Renderer::set_present_filter](#api-engine-3a-3aRenderer-3a-3aset-5fpresent-5ffilter) | <code>fn set_present_filter(&amp;mut self, filter: engine::PresentFilter)</code> | Switch the filter from the next rendered frame. |
| [engine::Renderer::set_render_resolution](#api-engine-3a-3aRenderer-3a-3aset-5frender-5fresolution) | <code>fn set_render_resolution(&amp;mut self, resolution: engine::RenderResolution)</code> | Switch rasterization from the next rendered frame. Games can offer both as a display option. |
| [engine::Renderer::set_text](#api-engine-3a-3aRenderer-3a-3aset-5ftext) | <code>fn set_text(&amp;mut self, item: engine::ItemId, text: &amp;str) -&gt; engine::Result&lt;()&gt;</code> | Write `text` in a text item by copying it into the item's own string, the way a Bevy `Text` is changed in place. Once that string has grown to a text's length, changing it allocates nothing, which suits a timer or a score that changes every second. The item is laid out again only when the text differs. `update_text` with `TextMutation::text` takes an owned `String` instead. |
| [engine::Renderer::set_texture_budget](#api-engine-3a-3aRenderer-3a-3aset-5ftexture-5fbudget) | <code>fn set_texture_budget(&amp;mut self, budget: engine::TextureBudget)</code> | Change the texture budget from the next rendered frame, for example to upload faster behind a loading screen and return to the usual budget for play. |
| [engine::Renderer::sprite_region](#api-engine-3a-3aRenderer-3a-3asprite-5fregion) | <code>fn sprite_region(&amp;mut self, sheet: &amp;engine::SpriteSheet, rect: engine::SpriteRegionRect) -&gt; engine::Result&lt;engine::SpriteRegion&gt;</code> | Creates one region and validates its bounds immediately when the source is ready. Pending images defer bounds validation; failed regions remain queryable and draw nothing. |
| [engine::Renderer::sprite_region_error](#api-engine-3a-3aRenderer-3a-3asprite-5fregion-5ferror) | <code>fn sprite_region_error(&amp;self, region: engine::SpriteRegion) -&gt; engine::Result&lt;core::option::Option&lt;alloc::string::String&gt;&gt;</code> | Returns the bounds/source failure of a sprite region. Pending validation has no error yet; stale handles fail the query. |
| [engine::Renderer::sprite_region_rect](#api-engine-3a-3aRenderer-3a-3asprite-5fregion-5frect) | <code>fn sprite_region_rect(&amp;self, region: engine::SpriteRegion) -&gt; engine::Result&lt;engine::SpriteRegionRect&gt;</code> | Returns the region's source-pixel rectangle after owner/liveness validation. This is metadata, not a normalized UV transform. |
| [engine::Renderer::sprite_region_status](#api-engine-3a-3aRenderer-3a-3asprite-5fregion-5fstatus) | <code>fn sprite_region_status(&amp;self, region: engine::SpriteRegion) -&gt; engine::Result&lt;engine::ResourceStatus&gt;</code> | Maps pending region validation to Loading and completed validation to Ready or Failed. Use this owner query instead of invented methods on SpriteRegion. |
| [engine::Renderer::sprite_regions](#api-engine-3a-3aRenderer-3a-3asprite-5fregions) | <code>fn sprite_regions(&amp;mut self, sheet: &amp;engine::SpriteSheet, rects: impl core::iter::IntoIterator&lt;Item = engine::SpriteRegionRect&gt;) -&gt; engine::Result&lt;alloc::vec::Vec&lt;engine::SpriteRegion&gt;&gt;</code> | Create multiple sprite regions during loading/setup. |
| [engine::Renderer::sprite_sheet_image](#api-engine-3a-3aRenderer-3a-3asprite-5fsheet-5fimage) | <code>fn sprite_sheet_image(&amp;self, sheet: engine::SpriteSheet) -&gt; engine::Result&lt;engine::Image&gt;</code> | Returns the image the sprite sheet cuts up after owner/liveness validation. It is the same shared image handle, not newly loaded pixels. |
| [engine::Renderer::text_size](#api-engine-3a-3aRenderer-3a-3atext-5fsize) | <code>fn text_size(&amp;self, item: engine::ItemId) -&gt; engine::Result&lt;core::option::Option&lt;engine::Vec2&gt;&gt;</code> | The box a retained `Text` item covers from its position, after wrapping at `max_width` and its `scale` (as magnitudes; a mirrored item extends the other way). `None` while its font is loading or after it failed. |
| [engine::Renderer::texture_budget](#api-engine-3a-3aRenderer-3a-3atexture-5fbudget) | <code>fn texture_budget(&amp;self) -&gt; engine::TextureBudget</code> | How much texture data the host uploads per frame and keeps on the GPU. Starts as `GameConfig::texture_budget`. |
| [engine::Renderer::try_create_image_in](#api-engine-3a-3aRenderer-3a-3atry-5fcreate-5fimage-5fin) | <code>fn try_create_image_in(&amp;mut self, atlas: engine::Atlas, data: engine::ImageData, most_total_bytes: u64) -&gt; engine::Result&lt;engine::AtlasAdmission&lt;engine::Image, engine::ImageData&gt;&gt;</code> | Add a full-color image to `atlas` as `create_image_in` does, unless the atlas would then take more than `most_total_bytes` (`AtlasMemory::total_bytes`): its pages and its images too large for a page, full-color and indexed together. A place on a page no page has to grow for costs nothing. When the image would go over, nothing changes and its data comes back in `AtlasAdmission::Full`. An atlas already over the limit takes only images that add nothing. |
| [engine::Renderer::try_create_indexed_image_in](#api-engine-3a-3aRenderer-3a-3atry-5fcreate-5findexed-5fimage-5fin) | <code>fn try_create_indexed_image_in(&amp;mut self, atlas: engine::Atlas, data: engine::IndexedImageData, most_total_bytes: u64) -&gt; engine::Result&lt;engine::AtlasAdmission&lt;engine::IndexedImage, engine::IndexedImageData&gt;&gt;</code> | Add an indexed image to `atlas` as `create_indexed_image_in` does, within `most_total_bytes` as `try_create_image_in` is. |
| [engine::Renderer::try_create_indexed_image_in_from_view](#api-engine-3a-3aRenderer-3a-3atry-5fcreate-5findexed-5fimage-5fin-5ffrom-5fview) | <code>fn try_create_indexed_image_in_from_view&lt;'a&gt;(&amp;mut self, atlas: engine::Atlas, image: engine::IndexedImageView&lt;'a&gt;, most_total_bytes: u64) -&gt; engine::Result&lt;engine::AtlasAdmission&lt;engine::IndexedImage, engine::IndexedImageView&lt;'a&gt;&gt;&gt;</code> | `try_create_indexed_image_in` from indices the caller keeps, as `create_indexed_image_in_from_view` takes them. On `Full` the view comes back, and nothing was copied. |
| [engine::Renderer::unload_font](#api-engine-3a-3aRenderer-3a-3aunload-5ffont) | <code>fn unload_font(&amp;mut self, font: engine::Font) -&gt; engine::Result&lt;()&gt;</code> | Releases a font and dependent retained text according to owner cleanup semantics. Another copied Font does not keep it alive. |
| [engine::Renderer::unload_image](#api-engine-3a-3aRenderer-3a-3aunload-5fimage) | <code>fn unload_image(&amp;mut self, image: engine::Image) -&gt; engine::Result&lt;()&gt;</code> | Removes the owned image and cascades cleanup through dependent sprite sheets and retained items, and releases its texture (or its atlas page, once empty) to hosts. Copies of the handle do not retain the image. |
| [engine::Renderer::unload_image_if_unused](#api-engine-3a-3aRenderer-3a-3aunload-5fimage-5fif-5funused) | <code>fn unload_image_if_unused(&amp;mut self, image: engine::Image) -&gt; engine::Result&lt;bool&gt;</code> | Unload `image` as [`unload_image`](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aunload-5fimage) does, unless a sprite or mesh still draws it, itself or through one of its sprite regions; hidden ones count, as showing them draws it again. True when it is gone (or was already), false when something draws it, and then nothing changes. |
| [engine::Renderer::unload_indexed_image](#api-engine-3a-3aRenderer-3a-3aunload-5findexed-5fimage) | <code>fn unload_indexed_image(&amp;mut self, image: engine::IndexedImage) -&gt; engine::Result&lt;()&gt;</code> | Removes the indexed source, its palette variants and their dependent items. Keep source ownership explicit even if game code mainly uses variants. |
| [engine::Renderer::unload_indexed_image_if_unused](#api-engine-3a-3aRenderer-3a-3aunload-5findexed-5fimage-5fif-5funused) | <code>fn unload_indexed_image_if_unused(&amp;mut self, image: engine::IndexedImage) -&gt; engine::Result&lt;bool&gt;</code> | Unload `image` as [`unload_indexed_image`](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aunload-5findexed-5fimage) does, with its palette variants, unless a sprite or mesh still draws one of them. True when it is gone (or was already), false when something draws one, and then nothing changes. As [`unload_image_if_unused`](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aunload-5fimage-5fif-5funused). |
| [engine::Renderer::update_mesh](#api-engine-3a-3aRenderer-3a-3aupdate-5fmesh) | <code>fn update_mesh(&amp;mut self, item: engine::ItemId, mutation: engine::MeshMutation) -&gt; engine::Result&lt;()&gt;</code> | Validates the resulting source/geometry/wrap combination and patches only selected fields. Invalid updates preserve the existing retained mesh. |
| [engine::Renderer::update_mesh_vertices](#api-engine-3a-3aRenderer-3a-3aupdate-5fmesh-5fvertices) | <code>fn update_mesh_vertices(&amp;mut self, item: engine::ItemId, edit: impl core::ops::FnOnce(&amp;mut [engine::MeshVertex])) -&gt; engine::Result&lt;()&gt;</code> | Rewrite a mesh's vertices in place, keeping its triangles: `edit` receives the current vertices to change. The result is checked like new geometry, and an invalid one leaves the mesh unchanged. After the first call this allocates nothing; send new geometry through `MeshMutation::geometry` to change the vertex count or the triangles. |
| [engine::Renderer::update_palette_variant](#api-engine-3a-3aRenderer-3a-3aupdate-5fpalette-5fvariant) | <code>fn update_palette_variant(&amp;mut self, variant: engine::PaletteVariant, palette: engine::Palette) -&gt; engine::Result&lt;()&gt;</code> | Give `variant` (and every copy of its handle) a new palette. The variant moves to the new palette's row; other variants that shared its old palette keep it. |
| [engine::Renderer::update_sprite](#api-engine-3a-3aRenderer-3a-3aupdate-5fsprite) | <code>fn update_sprite(&amp;mut self, item: engine::ItemId, mutation: engine::SpriteMutation) -&gt; engine::Result&lt;()&gt;</code> | Patches only the fields selected by SpriteMutation. Wrong-kind/stale IDs fail; unchanged source, transform and draw properties remain retained. |
| [engine::Renderer::update_text](#api-engine-3a-3aRenderer-3a-3aupdate-5ftext) | <code>fn update_text(&amp;mut self, item: engine::ItemId, mutation: engine::TextMutation) -&gt; engine::Result&lt;()&gt;</code> | Patches the selected text fields. Content/font/size/options changes invalidate layout as needed without replacing the ItemId. |
| [engine::Renderer::viewport](#api-engine-3a-3aRenderer-3a-3aviewport) | <code>fn viewport(&amp;self) -&gt; engine::ViewportConfig</code> | Returns the current logical viewport configuration. It does not report the host's physical drawable dimensions. |

<a id="api-engine-3a-3aRenderer-3a-3aatlas-5fmemory"></a>

#### `engine::Renderer::atlas_memory`

```rust
fn atlas_memory(&self, atlas: engine::Atlas) -> engine::Result<engine::AtlasMemory>
```

Implementation bounds:

```rust
impl engine::Renderer
```

What `atlas` takes in memory now, a few sums over its pages. The same
bytes go to the GPU once its images are drawn.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas.rs#L417)

<a id="api-engine-3a-3aRenderer-3a-3aatlas-5fpages"></a>

#### `engine::Renderer::atlas_pages`

```rust
fn atlas_pages(&self, atlas: engine::Atlas, into: &mut alloc::vec::Vec<engine::AtlasPageMemory>) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Renderer
```

What each page of `atlas` takes and holds, full-color pages first,
into `into`, emptied first. Pages are listed in no particular order.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas_admission.rs#L140)

<a id="api-engine-3a-3aRenderer-3a-3abusy-5ftexture-5fwrites"></a>

#### `engine::Renderer::busy_texture_writes`

```rust
fn busy_texture_writes(&self) -> u64
```

Implementation bounds:

```rust
impl engine::Renderer
```

Writes so far that had to go into a texture a submitted frame may
still be reading, so the GPU may have copied it (ADR 0071): atlas,
palette and glyph pages all count.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/resources.rs#L544)

<a id="api-engine-3a-3aRenderer-3a-3aclear-5fcolor"></a>

#### `engine::Renderer::clear_color`

```rust
fn clear_color(&self) -> engine::Color
```

Implementation bounds:

```rust
impl engine::Renderer
```

Returns the current background clear color. This is independent of retained item color modulation and blending.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L284)

<a id="api-engine-3a-3aRenderer-3a-3aclear-5flayer-5fclip"></a>

#### `engine::Renderer::clear_layer_clip`

```rust
fn clear_layer_clip(&mut self, layer: engine::LayerId) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Removes the layer's clip without changing its transform or the clips of individual items.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L525)

<a id="api-engine-3a-3aRenderer-3a-3aclear-5fmode"></a>

#### `engine::Renderer::clear_mode`

```rust
fn clear_mode(&self) -> engine::ClearMode
```

Implementation bounds:

```rust
impl engine::Renderer
```

Whether frames start from the clear color or from the frame before.
Starts as `ClearMode::Always`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L318)

<a id="api-engine-3a-3aRenderer-3a-3acreate-5fatlas"></a>

#### `engine::Renderer::create_atlas`

```rust
fn create_atlas(&mut self) -> engine::Result<engine::Atlas>
```

Implementation bounds:

```rust
impl engine::Renderer
```

An empty atlas. Its texture pages are made as images are added.

Creates an empty atlas: a group of pictures the engine packs into shared textures, so sprites showing them can be drawn together in fewer draw calls. Add pictures with create_image_in, create_indexed_image_in or Assets::load_image_in, and free them all at once with destroy_atlas. Use one atlas per set of pictures that appear and go away together, such as a level, a screen or a character.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas.rs#L133)

<a id="api-engine-3a-3aRenderer-3a-3acreate-5fatlas-5fwith"></a>

#### `engine::Renderer::create_atlas_with`

```rust
fn create_atlas_with(&mut self, config: engine::AtlasConfig) -> engine::Result<engine::Atlas>
```

Implementation bounds:

```rust
impl engine::Renderer
```

An empty atlas whose pages are laid out as `config` says.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas.rs#L138)

<a id="api-engine-3a-3aRenderer-3a-3acreate-5fbitmap-5ffont"></a>

#### `engine::Renderer::create_bitmap_font`

```rust
fn create_bitmap_font(&mut self, data: engine::BitmapFontData) -> engine::Result<engine::Font>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Installs built bitmap-font data after checking each page against current texture limits. It does not parse an external bitmap-font metadata format.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/resources.rs#L199)

<a id="api-engine-3a-3aRenderer-3a-3acreate-5fimage"></a>

#### `engine::Renderer::create_image`

```rust
fn create_image(&mut self, data: engine::ImageData) -> engine::Result<engine::Image>
```

Implementation bounds:

```rust
impl engine::Renderer
```

An image with a texture of its own. To draw many small images in few
draws, create them in an `Atlas` instead (`create_image_in`).

Installs validated CPU ImageData as an owner-managed ready image with a texture of its own. Sprites draw images larger than the GPU texture limit as tiles; meshes draw nothing from them. To batch many small images, use create_image_in with an Atlas.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/resources.rs#L49)

<a id="api-engine-3a-3aRenderer-3a-3acreate-5fimage-5fin"></a>

#### `engine::Renderer::create_image_in`

```rust
fn create_image_in(&mut self, atlas: engine::Atlas, data: engine::ImageData) -> engine::Result<engine::Image>
```

Implementation bounds:

```rust
impl engine::Renderer
```

A full-color image packed into `atlas`'s pages, so its sprites batch
with the atlas's other images. It is freed with the atlas, or alone
with `unload_image`.

Like create_image, but packs the picture into the atlas instead of giving it a texture of its own. Sprites, sprite sheets and meshes use the returned Image as usual. A picture too large for an atlas page gets its own texture but is still freed with the atlas. Adding a picture to a page that is already on the GPU sends only that picture's area in the next frame, so atlases can grow during play.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas.rs#L161)

<a id="api-engine-3a-3aRenderer-3a-3acreate-5findexed-5fimage"></a>

#### `engine::Renderer::create_indexed_image`

```rust
fn create_indexed_image(&mut self, data: engine::IndexedImageData) -> engine::Result<engine::IndexedImage>
```

Implementation bounds:

```rust
impl engine::Renderer
```

An indexed image with a texture of its own, whatever its size; one
larger than the maximum texture size draws as tiles. To batch many
small indexed images, create them in an `Atlas` instead
(`create_indexed_image_in`, ADR 0043).

Stores a validated indexed source of any size with a texture of its own; sources larger than the GPU texture limit draw as tiles in sprites. Draw it through a PaletteVariant, which pairs it with a palette; the indices upload once, whatever the palette. To batch many small indexed images, use create_indexed_image_in with an Atlas.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/resources.rs#L61)

<a id="api-engine-3a-3aRenderer-3a-3acreate-5findexed-5fimage-5ffrom-5fview"></a>

#### `engine::Renderer::create_indexed_image_from_view`

```rust
fn create_indexed_image_from_view(&mut self, image: engine::IndexedImageView<'_>) -> engine::Result<engine::IndexedImage>
```

Implementation bounds:

```rust
impl engine::Renderer
```

`create_indexed_image` from indices the caller keeps: they are copied
before this returns, so one buffer can be decoded into and lent again
for each image of a long run (ADR 0091). The image is the same as the
one `IndexedImageData` with those indices makes.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/resources.rs#L69)

<a id="api-engine-3a-3aRenderer-3a-3acreate-5findexed-5fimage-5fin"></a>

#### `engine::Renderer::create_indexed_image_in`

```rust
fn create_indexed_image_in(&mut self, atlas: engine::Atlas, data: engine::IndexedImageData) -> engine::Result<engine::IndexedImage>
```

Implementation bounds:

```rust
impl engine::Renderer
```

An indexed image packed into `atlas`'s index pages. Sprites of its
palette variants batch with the atlas's other indexed images, whatever
their palettes.

Like create_indexed_image, but packs the indexed picture into the atlas. Indexed and full-color pictures go on separate pages of the same atlas. Sprites showing any palette variant of the atlas's indexed pictures can be drawn together, whatever their palettes.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas.rs#L194)

<a id="api-engine-3a-3aRenderer-3a-3acreate-5findexed-5fimage-5fin-5ffrom-5fview"></a>

#### `engine::Renderer::create_indexed_image_in_from_view`

```rust
fn create_indexed_image_in_from_view(&mut self, atlas: engine::Atlas, image: engine::IndexedImageView<'_>) -> engine::Result<engine::IndexedImage>
```

Implementation bounds:

```rust
impl engine::Renderer
```

`create_indexed_image_in` from indices the caller keeps: they are
copied into a page, or into a texture of the image's own when it is
too large for one, before this returns (ADR 0091). The image is the
same as the one `IndexedImageData` with those indices makes.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas.rs#L206)

<a id="api-engine-3a-3aRenderer-3a-3acreate-5flayer"></a>

#### `engine::Renderer::create_layer`

```rust
fn create_layer(&mut self, config: engine::LayerConfig) -> engine::Result<engine::LayerId>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Creates an owner-local layer with the requested ordering priority. Store the returned LayerId for transforms, clipping and scene cleanup.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L440)

<a id="api-engine-3a-3aRenderer-3a-3acreate-5fmesh"></a>

#### `engine::Renderer::create_mesh`

```rust
fn create_mesh(&mut self, init: engine::MeshInit) -> engine::Result<engine::ItemId>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Creates retained indexed geometry with its source, layer and draw state. Sprite-region UV/wrap restrictions are validated before insertion.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/items.rs#L86)

<a id="api-engine-3a-3aRenderer-3a-3acreate-5fsprite"></a>

#### `engine::Renderer::create_sprite`

```rust
fn create_sprite(&mut self, source: engine::SpriteSource, init: engine::SpriteInit) -> engine::Result<engine::ItemId>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Creates a retained textured quad from source and initialization. Pending sources are allowed; the returned ItemId persists through later typed updates.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/items.rs#L38)

<a id="api-engine-3a-3aRenderer-3a-3acreate-5fsprite-5fsheet"></a>

#### `engine::Renderer::create_sprite_sheet`

```rust
fn create_sprite_sheet(&mut self, image: engine::Image) -> engine::Result<engine::SpriteSheet>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Starts naming rectangles of one picture that an artist or a packing tool already laid out, so sprites can show its parts; add each rectangle with sprite_region. It reads no sheet file format and copies no pixels. The picture may itself be in an Atlas.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite_sheet.rs#L91)

<a id="api-engine-3a-3aRenderer-3a-3acreate-5ftext"></a>

#### `engine::Renderer::create_text`

```rust
fn create_text(&mut self, init: engine::TextInit) -> engine::Result<engine::ItemId>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Creates a retained text item from a font-first TextInit. Zero font size is rejected; pending fonts may be used before installation.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/items.rs#L159)

<a id="api-engine-3a-3aRenderer-3a-3acreate-5fttf-5ffont"></a>

#### `engine::Renderer::create_ttf_font`

```rust
fn create_ttf_font(&mut self, data: engine::TtfFontData) -> engine::Result<engine::Font>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Creates a ready Font from pure validated TTF data. Glyph rasterization remains renderer-managed as text uses the font.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/resources.rs#L193)

<a id="api-engine-3a-3aRenderer-3a-3adestroy-5fatlas"></a>

#### `engine::Renderer::destroy_atlas`

```rust
fn destroy_atlas(&mut self, atlas: engine::Atlas) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Unload every image in `atlas` (and images still loading into it),
their palette variants and sprite sheets, and the sprites and meshes
showing them, then free its pages. Destroying a destroyed or foreign
atlas does nothing.

Frees an atlas and everything in it: its pictures (also those still loading into it), their palette variants and sprite sheets, and the sprites and meshes that show them. The GPU memory is released in the next frame. Destroying an atlas that is already gone does nothing.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas.rs#L283)

<a id="api-engine-3a-3aRenderer-3a-3adestroy-5fitem"></a>

#### `engine::Renderer::destroy_item`

```rust
fn destroy_item(&mut self, item: engine::ItemId) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Removes a retained sprite, mesh or text item. It is idempotent cleanup; later typed updates on that ID are stale.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/items.rs#L277)

<a id="api-engine-3a-3aRenderer-3a-3adestroy-5flayer"></a>

#### `engine::Renderer::destroy_layer`

```rust
fn destroy_layer(&mut self, layer: engine::LayerId) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Removes the layer and all retained items in it. Separately loaded image/font/audio resources still require their own owner cleanup.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L540)

<a id="api-engine-3a-3aRenderer-3a-3adestroy-5fpalette-5fvariant"></a>

#### `engine::Renderer::destroy_palette_variant`

```rust
fn destroy_palette_variant(&mut self, variant: engine::PaletteVariant) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Removes a variant and its dependent retained items and cache entry. Repeated or foreign cleanup is idempotent.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/resources.rs#L438)

<a id="api-engine-3a-3aRenderer-3a-3adestroy-5fpalette-5fvariant-5fif-5funused"></a>

#### `engine::Renderer::destroy_palette_variant_if_unused`

```rust
fn destroy_palette_variant_if_unused(&mut self, variant: engine::PaletteVariant) -> engine::Result<bool>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Destroy `variant` as [`destroy_palette_variant`](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3adestroy-5fpalette-5fvariant)
does, unless a sprite or mesh still draws it. True when it is gone (or
was already), false when something draws it, and then nothing changes.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/resources.rs#L414)

<a id="api-engine-3a-3aRenderer-3a-3adestroy-5fsprite-5fregion"></a>

#### `engine::Renderer::destroy_sprite_region`

```rust
fn destroy_sprite_region(&mut self, region: engine::SpriteRegion) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Removes one region and items that depend on it. Repeated cleanup is idempotent; other regions of the same sheet remain independent.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite_sheet.rs#L222)

<a id="api-engine-3a-3aRenderer-3a-3adestroy-5fsprite-5fsheet"></a>

#### `engine::Renderer::destroy_sprite_sheet`

```rust
fn destroy_sprite_sheet(&mut self, sheet: engine::SpriteSheet) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Removes the sprite sheet, its regions and dependent retained items. The separately owned source image stays loaded.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite_sheet.rs#L205)

<a id="api-engine-3a-3aRenderer-3a-3afont-5ferror"></a>

#### `engine::Renderer::font_error`

```rust
fn font_error(&self, font: engine::Font) -> engine::Result<core::option::Option<alloc::string::String>>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Returns the retained font's failure message, including decode/install errors. Invalid handles fail the query rather than returning an unrelated font's message.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/resources.rs#L262)

<a id="api-engine-3a-3aRenderer-3a-3afont-5fmetrics"></a>

#### `engine::Renderer::font_metrics`

```rust
fn font_metrics(&self, font: engine::Font, font_size_px: u32) -> engine::Result<core::option::Option<engine::FontMetrics>>
```

Implementation bounds:

```rust
impl engine::Renderer
```

`font`'s ascent, descent and line height at `font_size_px`, in
logical units, before any `scale`. `None` while the font is loading
or after it failed.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/text_metrics.rs#L70)

<a id="api-engine-3a-3aRenderer-3a-3afont-5fstatus"></a>

#### `engine::Renderer::font_status`

```rust
fn font_status(&self, font: engine::Font) -> engine::Result<engine::ResourceStatus>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Reports this font's loading/installing/ready/failed state. Text can already retain a pending font; a failed font does not produce glyphs.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/resources.rs#L251)

<a id="api-engine-3a-3aRenderer-3a-3aframe-5fimage"></a>

#### `engine::Renderer::frame_image`

```rust
fn frame_image(&self) -> engine::FrameImage
```

Implementation bounds:

```rust
impl engine::Renderer
```

Whether cleared frames are drawn into the kept offscreen image too.
Starts as `FrameImage::WhenNeeded`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L331)

<a id="api-engine-3a-3aRenderer-3a-3ahas-5fpending-5fwork"></a>

#### `engine::Renderer::has_pending_work`

```rust
fn has_pending_work(&self) -> bool
```

Implementation bounds:

```rust
impl engine::Renderer
```

Whether the renderer is still catching up: an image or font that a
retained item or a prewarm request uses is still loading, the last render put
off a prewarm upload to a later frame, or a
source prewarmed this frame has not been uploaded yet. Call it after
this frame's [`prewarm`](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aprewarm) requests; once it is false,
everything those requests and the visible part of the retained scene
use is on the GPU. Items outside the screen are culled and not
uploaded (ADR 0046), though their loading files still count: prewarm
what must show the moment it scrolls in.

Sources that failed to load count as done: check asset errors
separately.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/pending_work.rs#L110)

<a id="api-engine-3a-3aRenderer-3a-3aimage-5fatlas-5fpage"></a>

#### `engine::Renderer::image_atlas_page`

```rust
fn image_atlas_page(&self, image: engine::Image) -> core::option::Option<engine::AtlasPageId>
```

Implementation bounds:

```rust
impl engine::Renderer
```

The page of `atlas` a full-color image lies on. `None` for an image
not on a page: loading, too large for one (a texture of its own), not
in an atlas, or unloaded. An image stays on its page while it lives.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas_admission.rs#L113)

<a id="api-engine-3a-3aRenderer-3a-3aimage-5fdimensions"></a>

#### `engine::Renderer::image_dimensions`

```rust
fn image_dimensions(&self, image: engine::Image) -> engine::Result<core::option::Option<(u32, u32)>>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Returns dimensions when CPU image data is available, including installation. Loading or failed resources have no dimensions; stale handles return an error.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/resources.rs#L230)

<a id="api-engine-3a-3aRenderer-3a-3aimage-5ferror"></a>

#### `engine::Renderer::image_error`

```rust
fn image_error(&self, image: engine::Image) -> engine::Result<core::option::Option<alloc::string::String>>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Returns a stored image failure message if present. Use with status for diagnostics rather than polling before ordinary pending-sprite construction.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/resources.rs#L240)

<a id="api-engine-3a-3aRenderer-3a-3aimage-5fstatus"></a>

#### `engine::Renderer::image_status`

```rust
fn image_status(&self, image: engine::Image) -> engine::Result<engine::ResourceStatus>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Reports loading, installation, readiness or stored failure for an image owned by this renderer. Stale or foreign handles fail the query.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/resources.rs#L219)

<a id="api-engine-3a-3aRenderer-3a-3aindexed-5fimage-5fatlas-5fpage"></a>

#### `engine::Renderer::indexed_image_atlas_page`

```rust
fn indexed_image_atlas_page(&self, image: engine::IndexedImage) -> core::option::Option<engine::AtlasPageId>
```

Implementation bounds:

```rust
impl engine::Renderer
```

The page of its atlas an indexed image lies on, as
`image_atlas_page`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas_admission.rs#L127)

<a id="api-engine-3a-3aRenderer-3a-3amax-5flogical-5fviewport-5fsize"></a>

#### `engine::Renderer::max_logical_viewport_size`

```rust
fn max_logical_viewport_size(&self) -> engine::UVec2
```

Implementation bounds:

```rust
impl engine::Renderer
```

Reports the currently supported logical size limit used for viewport validation. A host capability refresh can change this limit.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L292)

<a id="api-engine-3a-3aRenderer-3a-3amax-5ftexture-5fsize"></a>

#### `engine::Renderer::max_texture_size`

```rust
fn max_texture_size(&self) -> u32
```

Implementation bounds:

```rust
impl engine::Renderer
```

The largest texture side the host's GPU accepts. Images larger than
this still draw, as tiles (ADR 0030); games that pack or split their
own images can size them from it.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L299)

<a id="api-engine-3a-3aRenderer-3a-3ameasure-5ftext"></a>

#### `engine::Renderer::measure_text`

```rust
fn measure_text(&self, font: engine::Font, font_size_px: u32, text: &str) -> engine::Result<core::option::Option<engine::Vec2>>
```

Implementation bounds:

```rust
impl engine::Renderer
```

The box `text` covers when drawn with `font` at `font_size_px` and no
wrapping: the widest line by the line count times the line height,
in logical units, before any `scale`. Lines break at `\n`. `None`
while the font is loading or after it failed.

This does not allocate, so a game can measure every frame.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/text_metrics.rs#L42)

<a id="api-engine-3a-3aRenderer-3a-3apalette-5fmemory"></a>

#### `engine::Renderer::palette_memory`

```rust
fn palette_memory(&self) -> engine::PaletteMemory
```

Implementation bounds:

```rust
impl engine::Renderer
```

What the palette pages of every palette variant take now (ADR 0070).
They belong to the renderer, not to an atlas: every atlas's indexed
images draw through them.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/palette_rows.rs#L459)

<a id="api-engine-3a-3aRenderer-3a-3apalette-5fvariant"></a>

#### `engine::Renderer::palette_variant`

```rust
fn palette_variant(&mut self, source: engine::IndexedImage, palette: engine::Palette, policy: engine::MaskPolicy) -> engine::Result<engine::PaletteVariant>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Returns the cached or new variant for source, palette and mask policy. Identical requests alias one entry, and variants with the same palette and policy share one palette row; index and cap checks occur before insertion.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/resources.rs#L90)

<a id="api-engine-3a-3aRenderer-3a-3apresent-5fcolor"></a>

#### `engine::Renderer::present_color`

```rust
fn present_color(&self) -> engine::PresentColor
```

Implementation bounds:

```rust
impl engine::Renderer
```

The color change applied to the whole picture as it is shown.
Starts as `PresentColor::identity()`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L354)

<a id="api-engine-3a-3aRenderer-3a-3apresent-5ffilter"></a>

#### `engine::Renderer::present_filter`

```rust
fn present_filter(&self) -> engine::PresentFilter
```

Implementation bounds:

```rust
impl engine::Renderer
```

How hosts scale the offscreen image onto the output. Starts as
`GameConfig::present_filter`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L410)

<a id="api-engine-3a-3aRenderer-3a-3aprewarm"></a>

#### `engine::Renderer::prewarm`

```rust
fn prewarm(&mut self, source: &engine::SpriteSource)
```

Implementation bounds:

```rust
impl engine::Renderer
```

Ask the next render to upload the textures `source` draws from, and
keep them recently used, without drawing anything: its image or its
atlas page, its palette page, or every tile of an image larger than
the maximum texture size. Prewarming one image of an atlas uploads its
whole page. Prewarm uploads take only what the frame's upload budget
leaves after its real draws, which always upload (ADR 0069), so a
large set takes several frames. Requests last one render: repeat them
each frame of a loading screen until
[`has_pending_work`](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3ahas-5fpending-5fwork) is false, after which
the first draw of every requested source uploads nothing. A source
whose image is still loading is uploaded once it arrives.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/pending_work.rs#L84)

<a id="api-engine-3a-3aRenderer-3a-3aprewarm-5fmesh"></a>

#### `engine::Renderer::prewarm_mesh`

```rust
fn prewarm_mesh(&mut self, source: engine::MeshSource, wrap: impl core::convert::Into<engine::MeshWrap>)
```

Implementation bounds:

```rust
impl engine::Renderer
```

Like [`prewarm`](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aprewarm), for what a mesh of `source` that
wraps as `wrap`, with UVs within 0..=1 along any axis it clamps,
samples. That can be a texture of its own: a linearly filtered image
that repeats samples a copy bordered for its wrap, made and uploaded
at its first draw otherwise. Prewarm each wrap a mesh may switch to,
so switching while the game runs makes and uploads nothing.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/pending_work.rs#L94)

<a id="api-engine-3a-3aRenderer-3a-3arender-5fresolution"></a>

#### `engine::Renderer::render_resolution`

```rust
fn render_resolution(&self) -> engine::RenderResolution
```

Implementation bounds:

```rust
impl engine::Renderer
```

Where hosts rasterize: at the output's resolution or at the logical
size. Starts as `GameConfig::render_resolution`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L398)

<a id="api-engine-3a-3aRenderer-3a-3arepeat-5fframe"></a>

#### `engine::Renderer::repeat_frame`

```rust
fn repeat_frame(&mut self)
```

Implementation bounds:

```rust
impl engine::Renderer
```

Show the last frame again on the next render instead of drawing it.
It is for a frame in which the game advanced nothing (under
`ClearMode::Never`, drawing it again would draw over the kept image
twice, so translucent pictures would build up with the display's
rate), and for one the game isn't ready to show, such as one waiting
for uploads or for a file: what the layers hold then isn't shown,
whatever changed. Hosts present the kept image as it is under either
clear mode, and still upload what was prewarmed. It holds for one
render.

Only what holds the last frame can show it again: an offscreen image
the render resolution has (`Logical`, `LogicalCapped` on native hosts)
or one `FrameImage::Kept` asks for, while it wasn't just made or
resized; on the web host at those resolutions, also the canvas a
frame went straight to, while its store kept its size, the page
wasn't hidden and the frame was shown under the identity present
color (ADR 0084). Otherwise hosts draw as usual, which is the same
only if nothing changed; a game that must not show a frame keeps an
image with `FrameImage::Kept`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L386)

<a id="api-engine-3a-3aRenderer-3a-3arequired-5fframe-5fimage"></a>

#### `engine::Renderer::required_frame_image`

```rust
fn required_frame_image(&self) -> engine::FrameImage
```

Implementation bounds:

```rust
impl engine::Renderer
```

The image hosts draw this frame into: `Kept` while frames aren't
cleared or the picture is shown with a color change, whatever
`frame_image` says.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L345)

<a id="api-engine-3a-3aRenderer-3a-3aset-5fclear-5fcolor"></a>

#### `engine::Renderer::set_clear_color`

```rust
fn set_clear_color(&mut self, color: engine::Color)
```

Implementation bounds:

```rust
impl engine::Renderer
```

Changes the background used by subsequent renders. It does not create an item or change the color of existing sprites.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L312)

<a id="api-engine-3a-3aRenderer-3a-3aset-5fclear-5fmode"></a>

#### `engine::Renderer::set_clear_mode`

```rust
fn set_clear_mode(&mut self, mode: engine::ClearMode)
```

Implementation bounds:

```rust
impl engine::Renderer
```

Stop or resume clearing, from the next rendered frame. `Never` costs
an offscreen image and, where the render resolution has none, a copy
to the output each frame; see `ClearMode::Never`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L325)

<a id="api-engine-3a-3aRenderer-3a-3aset-5fframe-5fimage"></a>

#### `engine::Renderer::set_frame_image`

```rust
fn set_frame_image(&mut self, image: engine::FrameImage)
```

Implementation bounds:

```rust
impl engine::Renderer
```

Ask for every frame to be drawn into the kept image (`Kept`), from
the next rendered frame, before a game stops clearing; see
`FrameImage::Kept` for its cost.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L338)

<a id="api-engine-3a-3aRenderer-3a-3aset-5flayer-5fclip"></a>

#### `engine::Renderer::set_layer_clip`

```rust
fn set_layer_clip(&mut self, layer: engine::LayerId, clip: engine::LayerClip) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Assigns a layer- or screen-space clip to the layer. It combines with each item's clip when final scissor bounds are resolved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L493)

<a id="api-engine-3a-3aRenderer-3a-3aset-5flayer-5fcolor"></a>

#### `engine::Renderer::set_layer_color`

```rust
fn set_layer_color(&mut self, layer: engine::LayerId, color: engine::LayerColor) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Apply a color effect to everything on a layer: fade it to black or
white, tint it, or fade it out. Like `set_layer_transform`, this
changes a value the graphics chip reads as it draws, so it never
rebuilds the layer (ADR 0051).

Replaces the color effect applied to everything on the layer, after each item's own color and before the clamp and blend. It never rebuilds the layer. Fails with StaleHandle for a destroyed layer.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L478)

<a id="api-engine-3a-3aRenderer-3a-3aset-5flayer-5ftransform"></a>

#### `engine::Renderer::set_layer_transform`

```rust
fn set_layer_transform(&mut self, layer: engine::LayerId, transform: engine::Transform2D) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Replaces the layer transform applied after each item's local transform. Use a camera translation here rather than moving every world item.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L459)

<a id="api-engine-3a-3aRenderer-3a-3aset-5flayer-5fvisible"></a>

#### `engine::Renderer::set_layer_visible`

```rust
fn set_layer_visible(&mut self, layer: engine::LayerId, visible: bool) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Show or hide every item on a layer without changing the items' own
`visible`: an item draws when both it and its layer are visible.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L510)

<a id="api-engine-3a-3aRenderer-3a-3aset-5flogical-5fviewport"></a>

#### `engine::Renderer::set_logical_viewport`

```rust
fn set_logical_viewport(&mut self, viewport: engine::ViewportConfig) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Validates and applies a logical size/projection change atomically. Current input is already sampled; later frames use the updated mapping.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L306)

<a id="api-engine-3a-3aRenderer-3a-3aset-5fpresent-5fcolor"></a>

#### `engine::Renderer::set_present_color`

```rust
fn set_present_color(&mut self, color: engine::PresentColor)
```

Implementation bounds:

```rust
impl engine::Renderer
```

Change the whole picture as it is shown, from the next rendered
frame, without changing what was drawn; see `PresentColor`. Where the
render resolution has no offscreen image, anything but the identity
costs one, and a copy to the output each frame, until the identity
is back; the image then stays allocated.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L363)

<a id="api-engine-3a-3aRenderer-3a-3aset-5fpresent-5ffilter"></a>

#### `engine::Renderer::set_present_filter`

```rust
fn set_present_filter(&mut self, filter: engine::PresentFilter)
```

Implementation bounds:

```rust
impl engine::Renderer
```

Switch the filter from the next rendered frame.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L415)

<a id="api-engine-3a-3aRenderer-3a-3aset-5frender-5fresolution"></a>

#### `engine::Renderer::set_render_resolution`

```rust
fn set_render_resolution(&mut self, resolution: engine::RenderResolution)
```

Implementation bounds:

```rust
impl engine::Renderer
```

Switch rasterization from the next rendered frame. Games can offer
both as a display option.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L404)

<a id="api-engine-3a-3aRenderer-3a-3aset-5ftext"></a>

#### `engine::Renderer::set_text`

```rust
fn set_text(&mut self, item: engine::ItemId, text: &str) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Write `text` in a text item by copying it into the item's own string,
the way a Bevy `Text` is changed in place. Once that string has grown
to a text's length, changing it allocates nothing, which suits a timer
or a score that changes every second. The item is laid out again only
when the text differs. `update_text` with `TextMutation::text` takes an
owned `String` instead.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/items.rs#L263)

<a id="api-engine-3a-3aRenderer-3a-3aset-5ftexture-5fbudget"></a>

#### `engine::Renderer::set_texture_budget`

```rust
fn set_texture_budget(&mut self, budget: engine::TextureBudget)
```

Implementation bounds:

```rust
impl engine::Renderer
```

Change the texture budget from the next rendered frame, for example
to upload faster behind a loading screen and return to the usual
budget for play.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L436)

<a id="api-engine-3a-3aRenderer-3a-3asprite-5fregion"></a>

#### `engine::Renderer::sprite_region`

```rust
fn sprite_region(&mut self, sheet: &engine::SpriteSheet, rect: engine::SpriteRegionRect) -> engine::Result<engine::SpriteRegion>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Creates one region and validates its bounds immediately when the source is ready. Pending images defer bounds validation; failed regions remain queryable and draw nothing.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite_sheet.rs#L108)

<a id="api-engine-3a-3aRenderer-3a-3asprite-5fregion-5ferror"></a>

#### `engine::Renderer::sprite_region_error`

```rust
fn sprite_region_error(&self, region: engine::SpriteRegion) -> engine::Result<core::option::Option<alloc::string::String>>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Returns the bounds/source failure of a sprite region. Pending validation has no error yet; stale handles fail the query.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/resources.rs#L292)

<a id="api-engine-3a-3aRenderer-3a-3asprite-5fregion-5frect"></a>

#### `engine::Renderer::sprite_region_rect`

```rust
fn sprite_region_rect(&self, region: engine::SpriteRegion) -> engine::Result<engine::SpriteRegionRect>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Returns the region's source-pixel rectangle after owner/liveness validation. This is metadata, not a normalized UV transform.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/resources.rs#L305)

<a id="api-engine-3a-3aRenderer-3a-3asprite-5fregion-5fstatus"></a>

#### `engine::Renderer::sprite_region_status`

```rust
fn sprite_region_status(&self, region: engine::SpriteRegion) -> engine::Result<engine::ResourceStatus>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Maps pending region validation to Loading and completed validation to Ready or Failed. Use this owner query instead of invented methods on SpriteRegion.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/resources.rs#L278)

<a id="api-engine-3a-3aRenderer-3a-3asprite-5fregions"></a>

#### `engine::Renderer::sprite_regions`

```rust
fn sprite_regions(&mut self, sheet: &engine::SpriteSheet, rects: impl core::iter::IntoIterator<Item = engine::SpriteRegionRect>) -> engine::Result<alloc::vec::Vec<engine::SpriteRegion>>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Create multiple sprite regions during loading/setup.

This is a convenience wrapper for sprite-sheet metadata that already has
a list of rectangles. It keeps the same pending-image semantics as
[`Renderer::sprite_region`](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3asprite-5fregion): regions backed by a loading image become
drawable after the host-owned prepare path installs and validates the
image.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/sprite_sheet.rs#L146)

<a id="api-engine-3a-3aRenderer-3a-3asprite-5fsheet-5fimage"></a>

#### `engine::Renderer::sprite_sheet_image`

```rust
fn sprite_sheet_image(&self, sheet: engine::SpriteSheet) -> engine::Result<engine::Image>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Returns the image the sprite sheet cuts up after owner/liveness validation. It is the same shared image handle, not newly loaded pixels.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/resources.rs#L271)

<a id="api-engine-3a-3aRenderer-3a-3atext-5fsize"></a>

#### `engine::Renderer::text_size`

```rust
fn text_size(&self, item: engine::ItemId) -> engine::Result<core::option::Option<engine::Vec2>>
```

Implementation bounds:

```rust
impl engine::Renderer
```

The box a retained `Text` item covers from its position, after
wrapping at `max_width` and its `scale` (as magnitudes; a mirrored
item extends the other way). `None` while its font is loading or
after it failed.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/text_metrics.rs#L92)

<a id="api-engine-3a-3aRenderer-3a-3atexture-5fbudget"></a>

#### `engine::Renderer::texture_budget`

```rust
fn texture_budget(&self) -> engine::TextureBudget
```

Implementation bounds:

```rust
impl engine::Renderer
```

How much texture data the host uploads per frame and keeps on the
GPU. Starts as `GameConfig::texture_budget`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L429)

<a id="api-engine-3a-3aRenderer-3a-3atry-5fcreate-5fimage-5fin"></a>

#### `engine::Renderer::try_create_image_in`

```rust
fn try_create_image_in(&mut self, atlas: engine::Atlas, data: engine::ImageData, most_total_bytes: u64) -> engine::Result<engine::AtlasAdmission<engine::Image, engine::ImageData>>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Add a full-color image to `atlas` as `create_image_in` does, unless
the atlas would then take more than `most_total_bytes`
(`AtlasMemory::total_bytes`): its pages and its images too large for
a page, full-color and indexed together. A place on a page no page
has to grow for costs nothing. When the image would go over, nothing
changes and its data comes back in `AtlasAdmission::Full`. An atlas
already over the limit takes only images that add nothing.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas_admission.rs#L65)

<a id="api-engine-3a-3aRenderer-3a-3atry-5fcreate-5findexed-5fimage-5fin"></a>

#### `engine::Renderer::try_create_indexed_image_in`

```rust
fn try_create_indexed_image_in(&mut self, atlas: engine::Atlas, data: engine::IndexedImageData, most_total_bytes: u64) -> engine::Result<engine::AtlasAdmission<engine::IndexedImage, engine::IndexedImageData>>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Add an indexed image to `atlas` as `create_indexed_image_in` does,
within `most_total_bytes` as `try_create_image_in` is.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas_admission.rs#L77)

<a id="api-engine-3a-3aRenderer-3a-3atry-5fcreate-5findexed-5fimage-5fin-5ffrom-5fview"></a>

#### `engine::Renderer::try_create_indexed_image_in_from_view`

```rust
fn try_create_indexed_image_in_from_view<'a>(&mut self, atlas: engine::Atlas, image: engine::IndexedImageView<'a>, most_total_bytes: u64) -> engine::Result<engine::AtlasAdmission<engine::IndexedImage, engine::IndexedImageView<'a>>>
```

Implementation bounds:

```rust
impl engine::Renderer
```

`try_create_indexed_image_in` from indices the caller keeps, as
`create_indexed_image_in_from_view` takes them. On `Full` the view
comes back, and nothing was copied.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/atlas_admission.rs#L95)

<a id="api-engine-3a-3aRenderer-3a-3aunload-5ffont"></a>

#### `engine::Renderer::unload_font`

```rust
fn unload_font(&mut self, font: engine::Font) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Releases a font and dependent retained text according to owner cleanup semantics. Another copied Font does not keep it alive.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/resources.rs#L461)

<a id="api-engine-3a-3aRenderer-3a-3aunload-5fimage"></a>

#### `engine::Renderer::unload_image`

```rust
fn unload_image(&mut self, image: engine::Image) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Removes the owned image and cascades cleanup through dependent sprite sheets and retained items, and releases its texture (or its atlas page, once empty) to hosts. Copies of the handle do not retain the image.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/resources.rs#L312)

<a id="api-engine-3a-3aRenderer-3a-3aunload-5fimage-5fif-5funused"></a>

#### `engine::Renderer::unload_image_if_unused`

```rust
fn unload_image_if_unused(&mut self, image: engine::Image) -> engine::Result<bool>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Unload `image` as [`unload_image`](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aunload-5fimage) does, unless a
sprite or mesh still draws it, itself or through one of its sprite
regions; hidden ones count, as showing them draws it again. True when
it is gone (or was already), false when something draws it, and then
nothing changes.

A game that frees images during play, such as a cache of animation
frames under a memory budget, points the items that showed one at
another source first. Asking this way, a mistake keeps the image
instead of removing what draws it. Nothing is walked to answer, so
freeing many images in one frame costs little.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/resources.rs#L390)

<a id="api-engine-3a-3aRenderer-3a-3aunload-5findexed-5fimage"></a>

#### `engine::Renderer::unload_indexed_image`

```rust
fn unload_indexed_image(&mut self, image: engine::IndexedImage) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Removes the indexed source, its palette variants and their dependent items. Keep source ownership explicit even if game code mainly uses variants.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/resources.rs#L347)

<a id="api-engine-3a-3aRenderer-3a-3aunload-5findexed-5fimage-5fif-5funused"></a>

#### `engine::Renderer::unload_indexed_image_if_unused`

```rust
fn unload_indexed_image_if_unused(&mut self, image: engine::IndexedImage) -> engine::Result<bool>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Unload `image` as [`unload_indexed_image`](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aunload-5findexed-5fimage)
does, with its palette variants, unless a sprite or mesh still draws
one of them. True when it is gone (or was already), false when
something draws one, and then nothing changes. As
[`unload_image_if_unused`](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3aunload-5fimage-5fif-5funused).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/resources.rs#L403)

<a id="api-engine-3a-3aRenderer-3a-3aupdate-5fmesh"></a>

#### `engine::Renderer::update_mesh`

```rust
fn update_mesh(&mut self, item: engine::ItemId, mutation: engine::MeshMutation) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Validates the resulting source/geometry/wrap combination and patches only selected fields. Invalid updates preserve the existing retained mesh.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/items.rs#L97)

<a id="api-engine-3a-3aRenderer-3a-3aupdate-5fmesh-5fvertices"></a>

#### `engine::Renderer::update_mesh_vertices`

```rust
fn update_mesh_vertices(&mut self, item: engine::ItemId, edit: impl core::ops::FnOnce(&mut [engine::MeshVertex])) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Rewrite a mesh's vertices in place, keeping its triangles: `edit`
receives the current vertices to change. The result is checked like
new geometry, and an invalid one leaves the mesh unchanged. After the
first call this allocates nothing; send new geometry through
`MeshMutation::geometry` to change the vertex count or the triangles.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/items.rs#L146)

<a id="api-engine-3a-3aRenderer-3a-3aupdate-5fpalette-5fvariant"></a>

#### `engine::Renderer::update_palette_variant`

```rust
fn update_palette_variant(&mut self, variant: engine::PaletteVariant, palette: engine::Palette) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Give `variant` (and every copy of its handle) a new palette. The
variant moves to the new palette's row; other variants that shared
its old palette keep it.

Recolors an existing variant shared by all its aliases. Validation precedes mutation; failed reset-invalidated variants must be destroyed and recreated rather than revived by update.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/resources.rs#L147)

<a id="api-engine-3a-3aRenderer-3a-3aupdate-5fsprite"></a>

#### `engine::Renderer::update_sprite`

```rust
fn update_sprite(&mut self, item: engine::ItemId, mutation: engine::SpriteMutation) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Patches only the fields selected by SpriteMutation. Wrong-kind/stale IDs fail; unchanged source, transform and draw properties remain retained.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/items.rs#L51)

<a id="api-engine-3a-3aRenderer-3a-3aupdate-5ftext"></a>

#### `engine::Renderer::update_text`

```rust
fn update_text(&mut self, item: engine::ItemId, mutation: engine::TextMutation) -> engine::Result<()>
```

Implementation bounds:

```rust
impl engine::Renderer
```

Patches the selected text fields. Content/font/size/options changes invalidate layout as needed without replacing the ItemId.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/items.rs#L190)

<a id="api-engine-3a-3aRenderer-3a-3aviewport"></a>

#### `engine::Renderer::viewport`

```rust
fn viewport(&self) -> engine::ViewportConfig
```

Implementation bounds:

```rust
impl engine::Renderer
```

Returns the current logical viewport configuration. It does not report the host's physical drawable dimensions.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L288)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl !core::marker::Send for engine::Renderer
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl !core::marker::Sync for engine::Renderer
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl !core::panic::RefUnwindSafe for engine::Renderer
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl !core::panic::UnwindSafe for engine::Renderer
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::Renderer
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::Renderer
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for T where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for T where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for T where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for T where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for T where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for T where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for T
```

</details>



## Continue

Related types: [SpriteInit](@/reference/sprite-init.md), [MeshInit](@/reference/mesh-init.md), [TextInit](@/reference/text-init.md), [ItemId](@/reference/item-id.md).

[Move a sprite](@/tutorials/move-a-sprite.md) builds retained items step by step. [Layers and transforms](@/concepts/layers-transforms.md) explains ordering and cameras.
