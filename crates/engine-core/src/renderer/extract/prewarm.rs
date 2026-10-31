//! Texture prewarm requests turned into upload-only primitives (ADR 0020).
//!
//! `Renderer::prewarm` queues sprite sources for the next render. Extraction
//! resolves each one to the textures a draw of it would sample (its image,
//! index atlas page and palette page, or every tile of an image larger than
//! the maximum texture size) and appends one zero-area quad per distinct
//! texture after every real primitive. Hosts treat them like any draw: the
//! upload goes through the per-frame budget after the frame's real draws, a
//! deferred upload is reported in `RenderStats::deferred_texture_uploads`,
//! and a drawn texture counts as recently used for resident-budget eviction.
//! A zero-area quad rasterizes nothing, so no host needs a separate path.
//!
//! Requests are cleared after each extraction: a loading screen repeats them
//! every frame until the host reports no deferred uploads.

use glam::Vec2;

use super::super::{
    AtlasRegionRect, Color, ColorTransform, ItemId, RenderPrimitive, RenderPrimitiveState,
    RenderQuad, RenderTexture, Renderer,
};
use super::primitives::{render_source_texture, tile_source, tile_texture};

/// Identity of the texture uploads a prewarm quad causes, for deduplication:
/// an index texture is uploaded once whatever palette row samples it, but an
/// indexed draw also uploads its palette page.
fn upload_key(texture: &RenderTexture) -> Option<(u64, u64)> {
    match texture {
        RenderTexture::Image { snapshot, .. } => Some((snapshot.id, u64::MAX)),
        RenderTexture::Indexed {
            indices, palette, ..
        } => Some((indices.id, palette.id)),
        RenderTexture::GlyphAtlas { .. } | RenderTexture::BitmapFontPage { .. } => None,
    }
}

fn push_prewarm_quad(
    renderer: &mut Renderer,
    item: ItemId,
    texture: RenderTexture,
    source_rect: AtlasRegionRect,
    primitives: &mut Vec<RenderPrimitive>,
) {
    let Some(key) = upload_key(&texture) else {
        return;
    };
    if !renderer.prewarm_seen.insert(key) {
        return;
    }
    primitives.push(RenderPrimitive::Quad(RenderQuad {
        item,
        texture,
        source_rect,
        positions: [Vec2::ZERO; 4],
        color_mod: Color::WHITE,
        color_transform: ColorTransform::identity(),
        state: RenderPrimitiveState::default(),
    }));
}

pub(super) fn append_prewarm_primitives(
    renderer: &mut Renderer,
    primitives: &mut Vec<RenderPrimitive>,
) {
    if renderer.prewarm.is_empty() {
        return;
    }
    let item = renderer.prewarm_item();
    renderer.prewarm_seen.clear();
    let requests = std::mem::take(&mut renderer.prewarm);
    for source in &requests {
        let Some((texture, rect)) = render_source_texture(renderer, source) else {
            continue;
        };
        let tiled = tile_source(&texture)
            .filter(|tiled| renderer.tiles.needs_tiles(tiled.width, tiled.height));
        let Some(tiled) = tiled else {
            push_prewarm_quad(renderer, item, texture, rect, primitives);
            continue;
        };
        // Only images larger than the maximum texture size get here, so the
        // list of their tiles is a rare allocation.
        let Ok(tiles) = renderer.tiles.tiles(tiled) else {
            continue;
        };
        let tile_textures = tiles
            .tiles
            .iter()
            .map(|tile| {
                let rect = AtlasRegionRect {
                    x: 0,
                    y: 0,
                    ..tile.rect
                };
                (tile_texture(&texture, tile), rect)
            })
            .collect::<Vec<_>>();
        for (texture, rect) in tile_textures {
            push_prewarm_quad(renderer, item, texture, rect, primitives);
        }
    }
    // Keep the request buffer's capacity for next frame's requests.
    renderer.prewarm = requests;
    renderer.prewarm.clear();
}
