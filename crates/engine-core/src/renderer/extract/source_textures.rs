//! The texture the last sprite of a run drew from, kept while the run is
//! extracted.
//!
//! A `RenderTexture` holds shared handles to its pixels and change log, and
//! cloning or dropping one is an atomic operation, which costs a memory
//! barrier on 32-bit ARM. Neighboring sprites mostly draw from one texture:
//! images packed in one atlas page, frames of one image, palette variants
//! of one page. So extraction asks for a sprite's texture by its identity
//! first, the texture's id and revision, which needs no clone, and lends
//! out the texture it kept when that matches; only a sprite whose texture
//! differs from the last one's clones a new one.
//!
//! Within one extraction nothing writes into textures, so a texture with
//! the same id and revision holds the same pixels and changes: what is lent
//! is what `render_source_texture` would have returned.

use super::super::sprite::SpriteSource;
use super::super::{RenderTexture, Renderer, SpriteRegionRect};
use super::primitives::{render_source_texture, tile_source};
use crate::resources::SpriteRegionReadiness;
use crate::AlphaMode;
use crate::TextureFilter;

/// What tells a sprite's texture apart, as `RenderTexture` would hold it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TextureIdentity {
    Image {
        id: u64,
        revision: u64,
        filter: TextureFilter,
        alpha: AlphaMode,
    },
    Indexed {
        id: u64,
        revision: u64,
        palette_page: u64,
        palette_revision: u64,
        palette_row: u32,
    },
}

#[derive(Debug)]
struct KeptTexture {
    /// `None` when the source's identity could not be found, which keeps
    /// the texture from being lent again.
    identity: Option<TextureIdentity>,
    texture: RenderTexture,
    /// The texture is larger than one GPU texture, and sprites drawing from
    /// it are split into tiles (`tiles.rs`).
    tiled: bool,
}

/// A sprite's texture, lent by `SourceTextures`.
pub(in crate::renderer) struct SpriteTexture<'a> {
    pub(in crate::renderer) texture: &'a RenderTexture,
    pub(in crate::renderer) source_rect: SpriteRegionRect,
    pub(in crate::renderer) tiled: bool,
}

/// The last texture a run's sprites drew from. Make one per extraction.
#[derive(Debug, Default)]
pub(in crate::renderer) struct SourceTextures {
    kept: Option<KeptTexture>,
}

impl SourceTextures {
    /// The texture `source` draws from and its rectangle there, or `None`
    /// while it isn't ready.
    pub(in crate::renderer) fn sprite_texture(
        &mut self,
        renderer: &Renderer,
        source: &SpriteSource,
    ) -> Option<SpriteTexture<'_>> {
        let identity = source_identity(renderer, source);
        let kept_identity = self.kept.as_ref().and_then(|kept| kept.identity);
        if let Some((identity, source_rect)) =
            identity.filter(|(identity, _)| kept_identity == Some(*identity))
        {
            let kept = self.kept.as_ref()?;
            debug_assert_eq!(kept.identity, Some(identity));
            return Some(SpriteTexture {
                texture: &kept.texture,
                source_rect,
                tiled: kept.tiled,
            });
        }
        let (texture, source_rect) = render_source_texture(renderer, source)?;
        let tiled = tile_source(&texture)
            .is_some_and(|source| renderer.tiles.needs_tiles(source.width, source.height));
        let kept = self.kept.insert(KeptTexture {
            identity: identity.map(|(identity, _)| identity),
            texture,
            tiled,
        });
        Some(SpriteTexture {
            texture: &kept.texture,
            source_rect,
            tiled,
        })
    }
}

/// The identity of the texture `source` draws from and its rectangle
/// there, found as `render_source_texture` finds them but without cloning
/// any pixels.
fn source_identity(
    renderer: &Renderer,
    source: &SpriteSource,
) -> Option<(TextureIdentity, SpriteRegionRect)> {
    match source {
        SpriteSource::Image(image) => {
            let (id, revision, rect, sampling) = renderer
                .owner
                .with_store(|stores| stores.image_texture_identity(*image))?;
            Some((
                TextureIdentity::Image {
                    id,
                    revision,
                    filter: sampling.filter,
                    alpha: sampling.alpha,
                },
                rect,
            ))
        }
        SpriteSource::SpriteRegion(region) => {
            let (image, rect, readiness) = renderer.sprite_region_source(*region)?;
            if !matches!(readiness, SpriteRegionReadiness::Ready) {
                return None;
            }
            let (id, revision, origin, sampling) = renderer
                .owner
                .with_store(|stores| stores.image_texture_identity(image))?;
            Some((
                TextureIdentity::Image {
                    id,
                    revision,
                    filter: sampling.filter,
                    alpha: sampling.alpha,
                },
                SpriteRegionRect {
                    x: origin.x + rect.x,
                    y: origin.y + rect.y,
                    ..rect
                },
            ))
        }
        SpriteSource::PaletteVariant(variant) => {
            let (id, revision, rect, row) = renderer.owner.with_store(|stores| {
                let state = stores.palette_variant(*variant)?;
                let (id, revision, rect) = stores.indexed_texture_identity(state.source)?;
                Some((id, revision, rect, state.row))
            })?;
            let (palette_page, palette_revision) = renderer.palette_rows.page_identity(row)?;
            Some((
                TextureIdentity::Indexed {
                    id,
                    revision,
                    palette_page,
                    palette_revision,
                    palette_row: row.row,
                },
                rect,
            ))
        }
    }
}
