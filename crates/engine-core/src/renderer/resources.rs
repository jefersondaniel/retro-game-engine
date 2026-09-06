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

use super::indexed::{convert_palette_variant, PaletteVariantKey, PaletteVariantState};
use super::texture_id::allocate_texture_id;
use super::{
    Atlas, AtlasRegion, AtlasRegionRect, IndexedImage, IndexedImageData, MaskPolicy, Palette,
    PaletteVariant, Renderer, ResourceStatus,
};

impl Renderer {
    pub fn create_image(&mut self, data: ImageData) -> Result<Image> {
        self.validate_image_data(&data)?;
        let texture_id = allocate_texture_id()?;
        Ok(self
            .owner
            .with_store_mut(|stores| stores.insert_ready_image(texture_id, data)))
    }

    pub fn create_indexed_image(&mut self, data: IndexedImageData) -> Result<IndexedImage> {
        self.validate_texture_dimensions(data.width(), data.height(), "indexed image")?;
        Ok(self
            .owner
            .with_store_mut(|stores| stores.insert_indexed_image(data)))
    }

    pub fn palette_variant(
        &mut self,
        source: IndexedImage,
        palette: Palette,
        policy: MaskPolicy,
    ) -> Result<PaletteVariant> {
        self.ensure_indexed_owner(source)?;
        self.owner.with_store(|stores| {
            let indexed = stores
                .indexed_image(source)
                .ok_or_else(|| stale(HandleKind::IndexedImage, source.debug_id()))?;
            self.validate_texture_dimensions(indexed.width, indexed.height, "palette variant")
        })?;
        let key = PaletteVariantKey::new(source, palette, policy);
        if let Some(variant) = self
            .owner
            .with_store(|stores| stores.cached_palette_variant(&key))
        {
            self.owner.with_store(|stores| {
                if let Some(error) = stores
                    .palette_variant(variant)
                    .and_then(|state| state.failure.as_ref())
                {
                    anyhow::bail!("{error}");
                }
                Ok(())
            })?;
            return Ok(variant);
        }
        let payload = self.owner.with_store(|stores| {
            let indexed = stores
                .indexed_image(source)
                .ok_or_else(|| anyhow::anyhow!("indexed image handle is stale"))?;
            convert_palette_variant(indexed, key.palette(), key.policy(), 1)
        })?;
        let texture_id = allocate_texture_id()?;
        let variant = self.owner.with_store_mut(|stores| {
            let state = PaletteVariantState {
                texture_id,
                source,
                palette: key.palette().clone(),
                policy: key.policy(),
                cache_key: Some(key.clone()),
                payload: Some(payload),
                failure: None,
            };
            let variant = stores.insert_palette_variant(state);
            stores.cache_palette_variant(key, variant);
            variant
        });
        Ok(variant)
    }

    pub fn update_palette_variant(
        &mut self,
        variant: PaletteVariant,
        palette: Palette,
    ) -> Result<()> {
        self.ensure_variant_owner(variant)?;
        let (source, policy, revision) = self.owner.with_store(|stores| {
            let state = stores
                .palette_variant(variant)
                .ok_or_else(|| stale(HandleKind::PaletteVariant, variant.debug_id()))?;
            if let Some(error) = &state.failure {
                anyhow::bail!("{error}");
            }
            let revision = state
                .payload
                .as_ref()
                .map(|payload| payload.revision + 1)
                .unwrap_or(1);
            Ok::<_, anyhow::Error>((state.source, state.policy, revision))
        })?;
        let payload = self.owner.with_store(|stores| {
            let indexed = stores
                .indexed_image(source)
                .ok_or_else(|| stale(HandleKind::IndexedImage, source.debug_id()))?;
            self.validate_texture_dimensions(indexed.width, indexed.height, "palette variant")?;
            convert_palette_variant(indexed, &palette, policy, revision)
        })?;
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
                state.payload = Some(payload);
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
        if self
            .owner
            .with_store_mut(|stores| stores.remove_image(image))
            .is_some()
        {
            self.remove_items_using_image(image);
            self.remove_atlases_using_image(image);
        }
        Ok(())
    }

    pub fn unload_indexed_image(&mut self, image: IndexedImage) -> Result<()> {
        if image.owner() != self.owner.id() {
            return Ok(());
        }
        if self
            .owner
            .with_store_mut(|stores| stores.remove_indexed_image(image))
            .is_some()
        {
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
        if self
            .owner
            .with_store_mut(|stores| stores.remove_palette_variant(variant))
            .is_some()
        {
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

    pub(crate) fn palette_variant_snapshot(
        &self,
        variant: PaletteVariant,
    ) -> Option<(ImageSnapshot, u64)> {
        self.owner.with_store(|stores| {
            stores.palette_variant(variant).and_then(|state| {
                if state.failure.is_some() {
                    return None;
                }
                state.payload.as_ref().map(|payload| {
                    (
                        ImageSnapshot {
                            id: state.texture_id,
                            width: payload.width,
                            height: payload.height,
                            pixels: payload.pixels.clone(),
                        },
                        payload.revision,
                    )
                })
            })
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
