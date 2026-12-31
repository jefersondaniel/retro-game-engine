//! Texture prewarm requests turned into upload-only primitives (ADR 0033).
//!
//! `Renderer::prewarm` queues sprite sources for the next render. Extraction
//! resolves each one to the textures a draw of it would sample (its image or
//! its atlas page, its palette page, or every tile of an image larger than
//! the maximum texture size) and appends one zero-area quad per distinct
//! texture after every real primitive. Hosts treat them like any draw: the
//! upload goes through the per-frame budget after the frame's real draws, a
//! deferred upload is reported back through `Renderer::record_render`, and a
//! drawn texture counts as recently used for resident-budget eviction. A
//! zero-area quad rasterizes nothing, so no host needs a separate path.
//!
//! `Renderer::prewarm_mesh` does the same for the texture a mesh of a source
//! samples when it wraps a given way, which can be a copy of the source made
//! for that wrap (a repeating linear image's bordered copy): extraction makes
//! the copy, as a mesh's first draw would, and uploads it.
//!
//! Requests are cleared after each extraction: a loading screen repeats them
//! every frame until `Renderer::has_pending_work` is false
//! (`renderer/pending_work.rs`). Extraction records each emitted request's
//! key, and notes requests skipped because their source is still loading.

use glam::Vec2;

use super::super::mesh::{MeshSource, MeshWrap};
use super::super::{
    Color, ColorTransform, ItemId, RenderPrimitive, RenderPrimitiveState, RenderQuad,
    RenderTexture, Renderer, SpriteRegionRect, SpriteSource,
};
use super::primitives::{
    mesh_sprite_source, mesh_texture, prepare_mesh_copy, render_source_texture, tile_source,
    tile_texture, MeshSampling,
};
use crate::AlphaMode;

/// Where a mesh prewarm request stands.
pub(in crate::renderer) enum MeshPrewarm {
    /// The texture to upload.
    Ready(RenderTexture),
    /// Its source is still loading, or the copy it needs isn't made yet.
    Waiting,
    /// Nothing will ever draw: the source failed or is gone, or is too large
    /// for a mesh to draw.
    Nothing,
}

/// How a prewarmed mesh samples: wrapping as asked, with UVs within 0..=1,
/// as a mesh that clamps normally keeps them.
fn prewarm_sampling(wrap: MeshWrap) -> MeshSampling {
    MeshSampling {
        wrap,
        uvs_in_unit_range: true,
    }
}

/// What a mesh of `source` wrapping as `wrap` would upload, once any copy it
/// needs is made.
pub(in crate::renderer) fn mesh_prewarm(
    renderer: &Renderer,
    source: MeshSource,
    wrap: MeshWrap,
) -> MeshPrewarm {
    let sprite = mesh_sprite_source(source);
    let Some((whole, _)) = render_source_texture(renderer, &sprite) else {
        return match renderer.source_loading(&sprite) {
            true => MeshPrewarm::Waiting,
            false => MeshPrewarm::Nothing,
        };
    };
    // A mesh draws nothing from an image too large for one texture.
    if tile_source(&whole)
        .is_some_and(|tiled| renderer.tiles.needs_tiles(tiled.width, tiled.height))
    {
        return MeshPrewarm::Nothing;
    }
    match mesh_texture(renderer, source, prewarm_sampling(wrap)) {
        Some(texture) => MeshPrewarm::Ready(texture),
        None => MeshPrewarm::Waiting,
    }
}

/// The whole of a texture a prewarm quad samples.
fn whole_texture(texture: &RenderTexture) -> SpriteRegionRect {
    let (width, height) = match texture {
        RenderTexture::Image { snapshot, .. } => (snapshot.width, snapshot.height),
        RenderTexture::Indexed { indices, .. } => (indices.width, indices.height),
        RenderTexture::GlyphAtlas { .. } | RenderTexture::BitmapFontPage { .. } => (0, 0),
    };
    SpriteRegionRect {
        x: 0,
        y: 0,
        width,
        height,
    }
}

/// Identity of the texture uploads a prewarm quad causes, for deduplication:
/// an index texture is uploaded once whatever palette row samples it, but an
/// indexed draw also uploads its palette page. The two alpha modes of an
/// atlas page count apart, as a host may hold the page once for each; on one
/// that does not, the second uploads nothing.
pub(in crate::renderer) fn upload_key(texture: &RenderTexture) -> Option<(u64, u64)> {
    match texture {
        RenderTexture::Image {
            snapshot, alpha, ..
        } => {
            let mode = match alpha {
                AlphaMode::Straight => u64::MAX,
                AlphaMode::Premultiplied => u64::MAX - 1,
            };
            Some((snapshot.id, mode))
        }
        RenderTexture::Indexed {
            indices, palette, ..
        } => Some((indices.id, palette.id)),
        RenderTexture::GlyphAtlas { .. } | RenderTexture::BitmapFontPage { .. } => None,
    }
}

/// The key `has_pending_work` matches a request by: the upload key of the
/// whole source texture (tiles of an oversized image share it). `None` when
/// the source is not ready to draw.
pub(in crate::renderer) fn prewarm_key(
    renderer: &Renderer,
    source: &SpriteSource,
) -> Option<(u64, u64)> {
    render_source_texture(renderer, source).and_then(|(texture, _)| upload_key(&texture))
}

fn push_prewarm_quad(
    renderer: &mut Renderer,
    item: ItemId,
    texture: RenderTexture,
    source_rect: SpriteRegionRect,
    primitives: &mut Vec<RenderPrimitive>,
) {
    let Some(key) = upload_key(&texture) else {
        return;
    };
    if !renderer.pending.prewarm_seen.insert(key) {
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

pub(in crate::renderer) fn append_prewarm_primitives(
    renderer: &mut Renderer,
    primitives: &mut Vec<RenderPrimitive>,
) {
    let item = renderer.prewarm_item();
    append_mesh_prewarm_primitives(renderer, item, primitives);
    if renderer.pending.prewarm.is_empty() {
        return;
    }
    let requests = std::mem::take(&mut renderer.pending.prewarm);
    for source in &requests {
        let Some((texture, rect)) = render_source_texture(renderer, source) else {
            if renderer.source_loading(source) {
                renderer.pending.waiting_on_loads = true;
            }
            continue;
        };
        if let Some(key) = upload_key(&texture) {
            renderer.pending.prewarmed.insert(key);
        }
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
                let rect = SpriteRegionRect {
                    x: 0,
                    y: 0,
                    width: tile.size.x,
                    height: tile.size.y,
                };
                (tile_texture(&texture, tile), rect)
            })
            .collect::<Vec<_>>();
        for (texture, rect) in tile_textures {
            push_prewarm_quad(renderer, item, texture, rect, primitives);
        }
    }
    // Keep the request buffer's capacity for next frame's requests.
    renderer.pending.prewarm = requests;
    renderer.pending.prewarm.clear();
}

fn append_mesh_prewarm_primitives(
    renderer: &mut Renderer,
    item: ItemId,
    primitives: &mut Vec<RenderPrimitive>,
) {
    if renderer.pending.mesh_prewarm.is_empty() {
        return;
    }
    let requests = std::mem::take(&mut renderer.pending.mesh_prewarm);
    for &(source, wrap) in &requests {
        prepare_mesh_copy(renderer, source, prewarm_sampling(wrap));
        match mesh_prewarm(renderer, source, wrap) {
            MeshPrewarm::Ready(texture) => {
                if let Some(key) = upload_key(&texture) {
                    renderer.pending.prewarmed.insert(key);
                }
                let rect = whole_texture(&texture);
                push_prewarm_quad(renderer, item, texture, rect, primitives);
            }
            MeshPrewarm::Waiting => {
                if renderer.source_loading(&mesh_sprite_source(source)) {
                    renderer.pending.waiting_on_loads = true;
                }
            }
            MeshPrewarm::Nothing => {}
        }
    }
    // Keep the request buffer's capacity for next frame's requests.
    renderer.pending.mesh_prewarm = requests;
    renderer.pending.mesh_prewarm.clear();
}
