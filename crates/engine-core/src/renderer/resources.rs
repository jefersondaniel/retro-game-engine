//! Renderer-owned built-in resource creation, queries, snapshots, and cleanup.
//!
//! Every operation borrows the renderer's explicit `ResourceOwner` directly;
//! the weak owner registry is never used by rendering or steady-state resource
//! access. Owner checks happen before arena/cache mutation, and foreign cleanup
//! remains idempotent.

use crate::resources::{
    foreign_handle_error, AtlasRegionReadiness, FontState, ImagePayload, ImageState, StoreHandle,
};
use crate::{
    BitmapFontData, Font, FontPayload, HandleKind, Image, ImageData, ImageSnapshot, Result,
    StaleHandle, TtfFontData,
};

use super::indexed::{
    check_palette_indices, IndexStorage, IndexedImageState, PaletteVariantKey, PaletteVariantState,
};
use super::primitives::{IndexTextureSnapshot, PalettePageTexture};
use super::texture_id::allocate_texture_id;
use super::{
    Atlas, AtlasRegion, AtlasRegionRect, IndexedImage, IndexedImageData, MaskPolicy, Palette,
    PaletteVariant, Renderer, ResourceStatus,
};

/// An indexed draw source: `rect` is the image within `indices`, which is
/// the image's own texture or the atlas page holding it.
pub(crate) struct IndexedSource {
    pub(crate) indices: IndexTextureSnapshot,
    pub(crate) rect: AtlasRegionRect,
    /// The image's own texture id, which keys a standalone copy.
    pub(crate) image_texture_id: u64,
    pub(crate) palette: PalettePageTexture,
    pub(crate) palette_row: u32,
}

impl IndexedSource {
    pub(crate) fn is_atlased(&self) -> bool {
        self.rect.width != self.indices.width || self.rect.height != self.indices.height
    }
}

impl Renderer {
    pub fn create_image(&mut self, data: ImageData) -> Result<Image> {
        self.validate_image_data(&data)?;
        let texture_id = allocate_texture_id()?;
        Ok(self
            .owner
            .with_store_mut(|stores| stores.insert_ready_image(texture_id, data)))
    }

    /// Images no larger than `ATLAS_MAX_IMAGE` on a side go into a shared
    /// index atlas page; larger ones get a texture of their own (ADR 0030).
    pub fn create_indexed_image(&mut self, data: IndexedImageData) -> Result<IndexedImage> {
        let texture_id = allocate_texture_id()?;
        let (width, height, indices) = data.into_parts();
        let max_index = indices.iter().copied().max().unwrap_or(0);
        let storage = if self.index_atlas.accepts(width, height) {
            IndexStorage::Atlas(self.index_atlas.insert(width, height, &indices)?)
        } else {
            IndexStorage::Own(std::sync::Arc::from(indices.into_boxed_slice()))
        };
        let state = IndexedImageState {
            texture_id,
            width,
            height,
            max_index,
            storage,
        };
        Ok(self
            .owner
            .with_store_mut(|stores| stores.insert_indexed_image(state)))
    }

    pub fn palette_variant(
        &mut self,
        source: IndexedImage,
        palette: Palette,
        policy: MaskPolicy,
    ) -> Result<PaletteVariant> {
        self.ensure_indexed_owner(source)?;
        if self
            .owner
            .with_store(|stores| stores.indexed_image(source).is_none())
        {
            return Err(stale(HandleKind::IndexedImage, source.debug_id()));
        }
        let key = PaletteVariantKey::new(source, palette, policy);
        if let Some(variant) = self
            .owner
            .with_store(|stores| stores.cached_palette_variant(&key))
        {
            return Ok(variant);
        }
        self.owner.with_store(|stores| {
            let indexed = stores
                .indexed_image(source)
                .ok_or_else(|| stale(HandleKind::IndexedImage, source.debug_id()))?;
            check_palette_indices(indexed, key.palette(), key.policy())
        })?;
        let row = self.palette_rows.acquire(key.palette(), key.policy())?;
        let variant = self.owner.with_store_mut(|stores| {
            let state = PaletteVariantState {
                source,
                palette: key.palette().clone(),
                policy: key.policy(),
                cache_key: Some(key.clone()),
                row,
            };
            let variant = stores.insert_palette_variant(state);
            stores.cache_palette_variant(key, variant);
            variant
        });
        Ok(variant)
    }

    /// Give `variant` (and every copy of its handle) a new palette. The
    /// variant moves to the new palette's row; other variants that shared
    /// its old palette keep it.
    pub fn update_palette_variant(
        &mut self,
        variant: PaletteVariant,
        palette: Palette,
    ) -> Result<()> {
        self.ensure_variant_owner(variant)?;
        let (source, policy, old_row) = self.owner.with_store(|stores| {
            let state = stores
                .palette_variant(variant)
                .ok_or_else(|| stale(HandleKind::PaletteVariant, variant.debug_id()))?;
            Ok::<_, anyhow::Error>((state.source, state.policy, state.row))
        })?;
        self.owner.with_store(|stores| {
            let indexed = stores
                .indexed_image(source)
                .ok_or_else(|| stale(HandleKind::IndexedImage, source.debug_id()))?;
            check_palette_indices(indexed, &palette, policy)
        })?;
        let row = self.palette_rows.acquire(&palette, policy)?;
        self.palette_rows.release(old_row);
        self.owner.with_store_mut(|stores| {
            let old_key = stores
                .palette_variant(variant)
                .and_then(|state| state.cache_key.clone());
            if let Some(key) = old_key {
                stores.uncache_palette_variant(&key);
            }
            if let Some(state) = stores.palette_variant_mut(variant) {
                state.palette = palette;
                state.cache_key = None;
                state.row = row;
            }
        });
        Ok(())
    }

    pub fn create_ttf_font(&mut self, data: TtfFontData) -> Result<Font> {
        Ok(self
            .owner
            .with_store_mut(|stores| stores.insert_ready_font(FontPayload::Ttf(data))))
    }

    pub fn create_bitmap_font(&mut self, data: BitmapFontData) -> Result<Font> {
        self.validate_bitmap_font_data(&data)?;
        let texture_id = allocate_texture_id()?;
        Ok(self.owner.with_store_mut(|stores| {
            stores.insert_ready_bitmap_font(texture_id, FontPayload::Bitmap(data))
        }))
    }

    pub fn image_status(&self, image: Image) -> Result<ResourceStatus> {
        self.ensure_image_owner(image)?;
        self.owner.with_store(|stores| match stores.image(image) {
            Some(ImageState::Loading) => Ok(ResourceStatus::Loading),
            Some(ImageState::Installing(_)) => Ok(ResourceStatus::Installing),
            Some(ImageState::Ready(_)) => Ok(ResourceStatus::Ready),
            Some(ImageState::Failed(_)) => Ok(ResourceStatus::Failed),
            None => Err(stale(HandleKind::Image, image.debug_id())),
        })
    }

    pub fn image_dimensions(&self, image: Image) -> Result<Option<(u32, u32)>> {
        self.ensure_image_owner(image)?;
        self.owner.with_store(|stores| match stores.image(image) {
            Some(ImageState::Installing(data)) => Ok(Some(data.dimensions())),
            Some(ImageState::Ready(payload)) => Ok(Some(payload.data.dimensions())),
            Some(ImageState::Loading | ImageState::Failed(_)) => Ok(None),
            None => Err(stale(HandleKind::Image, image.debug_id())),
        })
    }

    pub fn image_error(&self, image: Image) -> Result<Option<String>> {
        self.ensure_image_owner(image)?;
        self.owner.with_store(|stores| match stores.image(image) {
            Some(ImageState::Failed(error)) => Ok(Some(error.clone())),
            Some(ImageState::Loading | ImageState::Installing(_) | ImageState::Ready(_)) => {
                Ok(None)
            }
            None => Err(stale(HandleKind::Image, image.debug_id())),
        })
    }

    pub fn font_status(&self, font: Font) -> Result<ResourceStatus> {
        self.ensure_font_owner(font)?;
        self.owner.with_store(|stores| match stores.font(font) {
            Some(FontState::Loading) => Ok(ResourceStatus::Loading),
            Some(FontState::Installing(_)) => Ok(ResourceStatus::Installing),
            Some(FontState::Ready(_)) => Ok(ResourceStatus::Ready),
            Some(FontState::Failed(_)) => Ok(ResourceStatus::Failed),
            None => Err(stale(HandleKind::Font, font.debug_id())),
        })
    }

    pub fn font_error(&self, font: Font) -> Result<Option<String>> {
        self.ensure_font_owner(font)?;
        self.owner.with_store(|stores| match stores.font(font) {
            Some(FontState::Failed(error)) => Ok(Some(error.clone())),
            Some(FontState::Loading | FontState::Installing(_) | FontState::Ready(_)) => Ok(None),
            None => Err(stale(HandleKind::Font, font.debug_id())),
        })
    }

    pub fn atlas_image(&self, atlas: Atlas) -> Result<Image> {
        self.ensure_atlas_owner(atlas)?;
        self.owner
            .with_store(|stores| stores.atlas(atlas).map(|state| state.image))
            .ok_or_else(|| stale(HandleKind::Atlas, atlas.debug_id()))
    }

    pub fn atlas_region_status(&self, region: AtlasRegion) -> Result<ResourceStatus> {
        self.ensure_region_owner(region)?;
        self.owner.with_store(|stores| {
            let state = stores
                .atlas_region(region)
                .ok_or_else(|| stale(HandleKind::AtlasRegion, region.debug_id()))?;
            Ok(match state.readiness {
                AtlasRegionReadiness::Pending => ResourceStatus::Loading,
                AtlasRegionReadiness::Ready => ResourceStatus::Ready,
                AtlasRegionReadiness::Failed(_) => ResourceStatus::Failed,
            })
        })
    }

    pub fn atlas_region_error(&self, region: AtlasRegion) -> Result<Option<String>> {
        self.ensure_region_owner(region)?;
        self.owner.with_store(|stores| {
            let state = stores
                .atlas_region(region)
                .ok_or_else(|| stale(HandleKind::AtlasRegion, region.debug_id()))?;
            Ok(match &state.readiness {
                AtlasRegionReadiness::Failed(error) => Some(error.clone()),
                AtlasRegionReadiness::Pending | AtlasRegionReadiness::Ready => None,
            })
        })
    }

    pub fn atlas_region_rect(&self, region: AtlasRegion) -> Result<AtlasRegionRect> {
        self.ensure_region_owner(region)?;
        self.owner
            .with_store(|stores| stores.atlas_region(region).map(|state| state.rect))
            .ok_or_else(|| stale(HandleKind::AtlasRegion, region.debug_id()))
    }

    pub fn unload_image(&mut self, image: Image) -> Result<()> {
        if image.owner() != self.owner.id() {
            return Ok(());
        }
        if let Some(state) = self
            .owner
            .with_store_mut(|stores| stores.remove_image(image))
        {
            if let ImageState::Ready(payload) = state {
                self.tiles.remove(payload.snapshot.id);
            }
            self.remove_items_using_image(image);
            self.remove_atlases_using_image(image);
        }
        Ok(())
    }

    pub fn unload_indexed_image(&mut self, image: IndexedImage) -> Result<()> {
        if image.owner() != self.owner.id() {
            return Ok(());
        }
        if let Some(state) = self
            .owner
            .with_store_mut(|stores| stores.remove_indexed_image(image))
        {
            self.tiles.remove(state.texture_id);
            if let IndexStorage::Atlas(slot) = state.storage {
                if let Some(page) = self.index_atlas.release(slot) {
                    // Tiles of a page larger than a lowered texture limit.
                    self.tiles.remove(page);
                }
            }
            let variants = self
                .owner
                .with_store(|stores| stores.palette_variants_for_indexed_image(image));
            for variant in variants {
                self.destroy_palette_variant(variant)?;
            }
        }
        Ok(())
    }

    pub fn destroy_palette_variant(&mut self, variant: PaletteVariant) -> Result<()> {
        if variant.owner() != self.owner.id() {
            return Ok(());
        }
        if let Some(state) = self
            .owner
            .with_store_mut(|stores| stores.remove_palette_variant(variant))
        {
            self.palette_rows.release(state.row);
            let before = self.sprites.len();
            self.sprites.retain(|_, sprite| match sprite.source {
                super::SpriteSource::PaletteVariant(source) => source != variant,
                super::SpriteSource::Image(_) | super::SpriteSource::AtlasRegion(_) => true,
            });
            let before_meshes = self.meshes.len();
            self.meshes.retain(|_, mesh| match mesh.source {
                super::MeshSource::PaletteVariant(source) => source != variant,
                super::MeshSource::Image(_) | super::MeshSource::AtlasRegion(_) => true,
            });
            if self.sprites.len() != before || self.meshes.len() != before_meshes {
                self.render_order_dirty = true;
            }
        }
        Ok(())
    }

    pub fn unload_font(&mut self, font: Font) -> Result<()> {
        if font.owner() != self.owner.id() {
            return Ok(());
        }
        if self
            .owner
            .with_store_mut(|stores| stores.remove_font(font))
            .is_some()
        {
            self.ttf_glyph_cache.invalidate_font(font.debug_id());
            let before = self.texts.len();
            self.texts.retain(|_, text| text.font != font);
            if self.texts.len() != before {
                self.render_order_dirty = true;
            }
        }
        Ok(())
    }

    pub(crate) fn image_ready_data(&self, image: Image) -> Option<ImageData> {
        self.owner.with_store(|stores| match stores.image(image) {
            Some(ImageState::Ready(payload)) => Some(payload.data.clone()),
            _ => None,
        })
    }

    pub(crate) fn image_ready_snapshot(&self, image: Image) -> Option<ImageSnapshot> {
        self.owner.with_store(|stores| match stores.image(image) {
            Some(ImageState::Ready(payload)) => Some(payload.snapshot.clone()),
            _ => None,
        })
    }

    /// What a draw with `variant` samples: the index texture holding its
    /// source and where in it, the palette page holding its row, and the row.
    pub(crate) fn palette_variant_texture(&self, variant: PaletteVariant) -> Option<IndexedSource> {
        let (image_texture_id, storage, width, height, row) = self.owner.with_store(|stores| {
            let state = stores.palette_variant(variant)?;
            let indexed = stores.indexed_image(state.source)?;
            Some((
                indexed.texture_id,
                indexed.storage.clone(),
                indexed.width,
                indexed.height,
                state.row,
            ))
        })?;
        let (indices, rect) = match storage {
            IndexStorage::Own(indices) => (
                IndexTextureSnapshot {
                    id: image_texture_id,
                    revision: 0,
                    width,
                    height,
                    indices,
                },
                AtlasRegionRect {
                    x: 0,
                    y: 0,
                    width,
                    height,
                },
            ),
            IndexStorage::Atlas(slot) => (self.index_atlas.page_texture(slot.page)?, slot.rect),
        };
        let palette = self.palette_rows.page_texture(row)?;
        Some(IndexedSource {
            indices,
            rect,
            image_texture_id,
            palette,
            palette_row: row.row,
        })
    }

    pub(crate) fn atlas_region_source(
        &self,
        region: AtlasRegion,
    ) -> Option<(Image, AtlasRegionRect, AtlasRegionReadiness)> {
        self.owner.with_store(|stores| {
            let state = stores.atlas_region(region)?;
            Some((state.source_image?, state.rect, state.readiness.clone()))
        })
    }

    pub(crate) fn set_image_ready(&self, image: Image, data: ImageData) -> Result<()> {
        let texture_id = allocate_texture_id()?;
        self.owner.with_store_mut(|stores| {
            if let Some(state) = stores.image_mut(image) {
                *state = ImageState::Ready(ImagePayload::new(texture_id, data));
            }
        });
        Ok(())
    }

    pub(crate) fn set_font_ready(&self, font: Font, payload: FontPayload) {
        self.owner.with_store_mut(|stores| {
            if let Some(state) = stores.font_mut(font) {
                *state = FontState::Ready(payload);
            }
        });
    }

    #[cfg(test)]
    pub(crate) fn atlas_region_count(&self) -> usize {
        self.owner.with_store(|stores| stores.atlas_region_count())
    }

    pub(crate) fn ensure_image_owner(&self, image: Image) -> Result<()> {
        self.ensure_resource_owner(image, HandleKind::Image, "Image")
    }

    pub(crate) fn ensure_font_owner(&self, font: Font) -> Result<()> {
        self.ensure_resource_owner(font, HandleKind::Font, "Font")
    }

    pub(crate) fn ensure_atlas_owner(&self, atlas: Atlas) -> Result<()> {
        self.ensure_resource_owner(atlas, HandleKind::Atlas, "Atlas")
    }

    pub(crate) fn ensure_region_owner(&self, region: AtlasRegion) -> Result<()> {
        self.ensure_resource_owner(region, HandleKind::AtlasRegion, "AtlasRegion")
    }

    fn ensure_indexed_owner(&self, image: IndexedImage) -> Result<()> {
        self.ensure_resource_owner(image, HandleKind::IndexedImage, "IndexedImage")
    }

    fn ensure_variant_owner(&self, variant: PaletteVariant) -> Result<()> {
        self.ensure_resource_owner(variant, HandleKind::PaletteVariant, "PaletteVariant")
    }

    pub(crate) fn ensure_image_live(&self, image: Image) -> Result<()> {
        self.ensure_image_owner(image)?;
        if self
            .owner
            .with_store(|stores| stores.image(image).is_none())
        {
            return Err(stale(HandleKind::Image, image.debug_id()));
        }
        Ok(())
    }

    pub(crate) fn ensure_region_live(&self, region: AtlasRegion) -> Result<()> {
        self.ensure_region_owner(region)?;
        if self
            .owner
            .with_store(|stores| stores.atlas_region(region).is_none())
        {
            return Err(stale(HandleKind::AtlasRegion, region.debug_id()));
        }
        Ok(())
    }

    pub(crate) fn ensure_variant_live(&self, variant: PaletteVariant) -> Result<()> {
        self.ensure_variant_owner(variant)?;
        if self
            .owner
            .with_store(|stores| stores.palette_variant(variant).is_none())
        {
            return Err(stale(HandleKind::PaletteVariant, variant.debug_id()));
        }
        Ok(())
    }

    fn ensure_resource_owner<H: StoreHandle>(
        &self,
        handle: H,
        kind: HandleKind,
        handle_name: &'static str,
    ) -> Result<()> {
        if handle.owner() != self.owner.id() {
            return Err(foreign_handle_error(
                kind,
                handle.debug_id(),
                handle_name,
                "Renderer",
            ));
        }
        Ok(())
    }
}

fn stale(kind: HandleKind, id: u64) -> anyhow::Error {
    StaleHandle { kind, id }.into()
}
