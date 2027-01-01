//! Renderer-owned built-in resource creation, queries, snapshots, and cleanup.
//!
//! Every operation borrows the renderer's explicit `ResourceOwner` directly;
//! the weak owner registry is never used by rendering or steady-state resource
//! access. Owner checks happen before arena/cache mutation, and foreign cleanup
//! remains idempotent.

use crate::resources::{
    foreign_handle_error, FontState, ImagePayload, ImageSampling, ImageState, ImageStorage,
    SpriteRegionReadiness, StoreHandle,
};
use crate::{
    BitmapFontData, Font, FontPayload, HandleKind, Image, ImageData, ImageSnapshot, Result,
    StaleHandle, TtfFontData,
};

use super::gpu_uses::{GpuCompletion, GpuSubmission};
use super::indexed::{
    check_palette_indices, IndexStorage, IndexedImageState, PaletteVariantKey, PaletteVariantState,
};
use super::layer_runs::Dependency;
use super::primitives::{IndexTextureSnapshot, PalettePageTexture};
use super::texture_id::allocate_texture_id;
use super::{
    IndexedImage, IndexedImageData, IndexedImageView, MaskPolicy, Palette, PaletteVariant,
    Renderer, ResourceStatus, SpriteRegion, SpriteRegionRect, SpriteSheet,
};

/// An indexed draw source: `rect` is the image within `indices`, which is
/// the image's own texture or the atlas page holding it.
pub(crate) struct IndexedSource {
    pub(crate) indices: IndexTextureSnapshot,
    pub(crate) rect: SpriteRegionRect,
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
    /// An image with a texture of its own. To draw many small images in few
    /// draws, create them in an `Atlas` instead (`create_image_in`).
    pub fn create_image(&mut self, data: ImageData) -> Result<Image> {
        self.validate_image_data(&data)?;
        let texture_id = allocate_texture_id()?;
        let payload = ImagePayload::own(texture_id, data, self.backend_caps);
        Ok(self
            .owner
            .with_store_mut(|stores| stores.insert_ready_image(payload)))
    }

    /// An indexed image with a texture of its own, whatever its size; one
    /// larger than the maximum texture size draws as tiles. To batch many
    /// small indexed images, create them in an `Atlas` instead
    /// (`create_indexed_image_in`, ADR 0043).
    pub fn create_indexed_image(&mut self, data: IndexedImageData) -> Result<IndexedImage> {
        self.create_indexed_image_from_view(data.view())
    }

    /// `create_indexed_image` from indices the caller keeps: they are copied
    /// before this returns, so one buffer can be decoded into and lent again
    /// for each image of a long run (ADR 0091). The image is the same as the
    /// one `IndexedImageData` with those indices makes.
    pub fn create_indexed_image_from_view(
        &mut self,
        image: IndexedImageView<'_>,
    ) -> Result<IndexedImage> {
        let texture_id = allocate_texture_id()?;
        let state = IndexedImageState {
            texture_id,
            width: image.width(),
            height: image.height(),
            max_index: image.largest_index(),
            // An `Arc<[u8]>` has its counts before its bytes, so even an
            // owned `Vec` is copied into it: lending the indices costs nothing.
            storage: IndexStorage::Own(std::sync::Arc::from(image.indices())),
            atlas: None,
            variants: Vec::new(),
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
        // The row identifies the palette, so one lookup by palette settles
        // both whether a row exists and, with the source, whether a variant
        // does.
        let existing_row = self.palette_rows.find(&palette, policy);
        if let Some(row) = existing_row {
            let key = PaletteVariantKey { source, row };
            if let Some(variant) = self
                .owner
                .with_store(|stores| stores.cached_palette_variant(&key))
            {
                return Ok(variant);
            }
        }
        self.owner.with_store(|stores| {
            let indexed = stores
                .indexed_image(source)
                .ok_or_else(|| stale(HandleKind::IndexedImage, source.debug_id()))?;
            check_palette_indices(indexed, &palette, policy)
        })?;
        let row = match existing_row {
            Some(row) => {
                self.palette_rows.retain(row);
                row
            }
            None => self.palette_rows.write(&palette, policy, &self.gpu_uses)?,
        };
        let variant = self.owner.with_store_mut(|stores| {
            let state = PaletteVariantState {
                source,
                policy,
                cached: true,
                row,
            };
            let key = state.cache_key();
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
        let row = self
            .palette_rows
            .acquire(&palette, policy, &self.gpu_uses)?;
        // Draws of the variant carry its row; rebuild the layers that drew
        // with the old one. Other rows of the page did not change.
        if let Some(page) = self.palette_rows.page_texture(old_row) {
            self.dependency_changed(Dependency::PaletteRow {
                page: page.id,
                row: old_row.row,
            });
        }
        self.palette_rows.release(old_row);
        self.owner.with_store_mut(|stores| {
            let old_key = stores
                .palette_variant(variant)
                .filter(|state| state.cached)
                .map(PaletteVariantState::cache_key);
            if let Some(key) = old_key {
                stores.uncache_palette_variant(&key);
            }
            if let Some(state) = stores.palette_variant_mut(variant) {
                state.cached = false;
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
        let font = self.owner.with_store_mut(|stores| {
            stores.insert_ready_bitmap_font(texture_id, FontPayload::Bitmap(data))
        });
        let added = self.owner.with_store(|stores| match stores.font(font) {
            Some(FontState::Ready(FontPayload::Bitmap(data))) => {
                self.palette_fonts
                    .add(font, data, &mut self.palette_rows, &self.gpu_uses)
            }
            _ => Ok(()),
        });
        if let Err(error) = added {
            self.owner.with_store_mut(|stores| stores.remove_font(font));
            return Err(error);
        }
        Ok(font)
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
            Some(ImageState::Ready(payload)) => Ok(Some(payload.dimensions())),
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

    pub fn sprite_sheet_image(&self, sheet: SpriteSheet) -> Result<Image> {
        self.ensure_sprite_sheet_owner(sheet)?;
        self.owner
            .with_store(|stores| stores.sprite_sheet(sheet).map(|state| state.image))
            .ok_or_else(|| stale(HandleKind::SpriteSheet, sheet.debug_id()))
    }

    pub fn sprite_region_status(&self, region: SpriteRegion) -> Result<ResourceStatus> {
        self.ensure_region_owner(region)?;
        self.owner.with_store(|stores| {
            let state = stores
                .sprite_region(region)
                .ok_or_else(|| stale(HandleKind::SpriteRegion, region.debug_id()))?;
            Ok(match state.readiness {
                SpriteRegionReadiness::Pending => ResourceStatus::Loading,
                SpriteRegionReadiness::Ready => ResourceStatus::Ready,
                SpriteRegionReadiness::Failed(_) => ResourceStatus::Failed,
            })
        })
    }

    pub fn sprite_region_error(&self, region: SpriteRegion) -> Result<Option<String>> {
        self.ensure_region_owner(region)?;
        self.owner.with_store(|stores| {
            let state = stores
                .sprite_region(region)
                .ok_or_else(|| stale(HandleKind::SpriteRegion, region.debug_id()))?;
            Ok(match &state.readiness {
                SpriteRegionReadiness::Failed(error) => Some(error.clone()),
                SpriteRegionReadiness::Pending | SpriteRegionReadiness::Ready => None,
            })
        })
    }

    pub fn sprite_region_rect(&self, region: SpriteRegion) -> Result<SpriteRegionRect> {
        self.ensure_region_owner(region)?;
        self.owner
            .with_store(|stores| stores.sprite_region(region).map(|state| state.rect))
            .ok_or_else(|| stale(HandleKind::SpriteRegion, region.debug_id()))
    }

    pub fn unload_image(&mut self, image: Image) -> Result<()> {
        if image.owner() != self.owner.id() {
            return Ok(());
        }
        let owning_atlas = self.owner.with_store(|stores| stores.image_atlas(image));
        if let Some(state) = self
            .owner
            .with_store_mut(|stores| stores.remove_image(image))
        {
            if let ImageState::Ready(payload) = state {
                self.release_texture(payload.texture_id);
                match payload.storage {
                    ImageStorage::Packed { atlas, slot } => {
                        let page = self.owner.with_store_mut(|stores| {
                            stores
                                .atlas_mut(atlas)
                                .and_then(|state| state.color.release(slot))
                        });
                        if let Some(page) = page {
                            self.release_texture(page);
                        }
                    }
                    ImageStorage::Own(pixels) => {
                        if let Some(atlas) = owning_atlas {
                            self.forget_standalone_bytes(atlas, pixels.len() as u64);
                        }
                    }
                }
            }
            self.remove_items_using_image(image);
            self.remove_sprite_sheets_using_image(image);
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
            self.release_texture(state.texture_id);
            match (&state.storage, state.atlas) {
                (IndexStorage::Packed(slot), Some(atlas)) => {
                    let page = self.owner.with_store_mut(|stores| {
                        stores
                            .atlas_mut(atlas)
                            .and_then(|atlas| atlas.index.release(*slot))
                    });
                    if let Some(page) = page {
                        self.release_texture(page);
                    }
                }
                (IndexStorage::Own(indices), Some(atlas)) => {
                    self.forget_standalone_bytes(atlas, indices.len() as u64);
                }
                _ => {}
            }
            for variant in state.variants {
                self.destroy_palette_variant(variant)?;
            }
        }
        Ok(())
    }

    /// Unload `image` as [`unload_image`](Self::unload_image) does, unless a
    /// sprite or mesh still draws it, itself or through one of its sprite
    /// regions; hidden ones count, as showing them draws it again. True when
    /// it is gone (or was already), false when something draws it, and then
    /// nothing changes.
    ///
    /// A game that frees images during play, such as a cache of animation
    /// frames under a memory budget, points the items that showed one at
    /// another source first. Asking this way, a mistake keeps the image
    /// instead of removing what draws it. Nothing is walked to answer, so
    /// freeing many images in one frame costs little.
    pub fn unload_image_if_unused(&mut self, image: Image) -> Result<bool> {
        if image.owner() == self.owner.id() && self.image_is_drawn(image) {
            return Ok(false);
        }
        self.unload_image(image)?;
        Ok(true)
    }

    /// Unload `image` as [`unload_indexed_image`](Self::unload_indexed_image)
    /// does, with its palette variants, unless a sprite or mesh still draws
    /// one of them. True when it is gone (or was already), false when
    /// something draws one, and then nothing changes. As
    /// [`unload_image_if_unused`](Self::unload_image_if_unused).
    pub fn unload_indexed_image_if_unused(&mut self, image: IndexedImage) -> Result<bool> {
        if image.owner() == self.owner.id() && self.indexed_image_is_drawn(image) {
            return Ok(false);
        }
        self.unload_indexed_image(image)?;
        Ok(true)
    }

    /// Destroy `variant` as [`destroy_palette_variant`](Self::destroy_palette_variant)
    /// does, unless a sprite or mesh still draws it. True when it is gone (or
    /// was already), false when something draws it, and then nothing changes.
    pub fn destroy_palette_variant_if_unused(&mut self, variant: PaletteVariant) -> Result<bool> {
        if variant.owner() == self.owner.id()
            && self
                .source_uses
                .is_drawn(super::source_uses::DrawnSource::PaletteVariant(variant))
        {
            return Ok(false);
        }
        self.destroy_palette_variant(variant)?;
        Ok(true)
    }

    /// Whether a sprite or mesh draws one of `image`'s palette variants.
    fn indexed_image_is_drawn(&self, image: IndexedImage) -> bool {
        self.owner.with_store(|stores| {
            stores.indexed_image(image).is_some_and(|state| {
                state.variants.iter().any(|&variant| {
                    self.source_uses
                        .is_drawn(super::source_uses::DrawnSource::PaletteVariant(variant))
                })
            })
        })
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
            if self
                .source_uses
                .is_drawn(super::source_uses::DrawnSource::PaletteVariant(variant))
            {
                self.remove_items_where(
                    |sprite| sprite.source == super::SpriteSource::PaletteVariant(variant),
                    |mesh| mesh.source == super::MeshSource::PaletteVariant(variant),
                    |_| false,
                );
            }
        }
        Ok(())
    }

    pub fn unload_font(&mut self, font: Font) -> Result<()> {
        if font.owner() != self.owner.id() {
            return Ok(());
        }
        let bitmap_pages = self
            .owner
            .with_store(|stores| stores.bitmap_font_texture_id(font));
        if self
            .owner
            .with_store_mut(|stores| stores.remove_font(font))
            .is_some()
        {
            // Hosts key the pages of a bitmap font drawn from its own pixels by
            // this one id.
            self.released_textures.extend(bitmap_pages);
            // Drops every glyph page. Applied now, not when the next frame starts:
            // a host makes room for the new pages before that, without the old ones.
            self.ttf_glyph_cache.invalidate_font(font.debug_id());
            self.apply_dropped_glyph_pages();
            self.remove_items_where(|_| false, |_| false, |text| text.font == font);
            self.palette_fonts
                .remove(font, &mut self.palette_rows, &mut self.released_textures);
        }
        Ok(())
    }

    pub(crate) fn image_ready_data(&self, image: Image) -> Option<ImageData> {
        self.owner.with_store(|stores| stores.image_data(image))
    }

    /// The texture a ready image is drawn from (its own, or its atlas page)
    /// and the image's rectangle in it.
    pub(crate) fn image_ready_texture(
        &self,
        image: Image,
    ) -> Option<(ImageSnapshot, SpriteRegionRect)> {
        self.owner.with_store(|stores| stores.image_texture(image))
    }

    /// How a ready image's texels are read when it is drawn.
    pub(crate) fn image_ready_sampling(&self, image: Image) -> Option<ImageSampling> {
        self.owner.with_store(|stores| match stores.image(image) {
            Some(ImageState::Ready(payload)) => Some(payload.sampling),
            _ => None,
        })
    }

    #[cfg(test)]
    pub(crate) fn image_ready_snapshot(&self, image: Image) -> Option<ImageSnapshot> {
        self.image_ready_texture(image)
            .map(|(snapshot, _)| snapshot)
    }

    /// The image's own texture id: its texture when stored on its own, and
    /// the key of its tiles or of a mesh's standalone copy when packed.
    pub(crate) fn image_texture_id(&self, image: Image) -> Option<u64> {
        self.owner.with_store(|stores| match stores.image(image) {
            Some(ImageState::Ready(payload)) => Some(payload.texture_id),
            _ => None,
        })
    }

    /// Forget a texture: drop its tiles and tell hosts to delete it and them.
    pub(crate) fn release_texture(&mut self, texture_id: u64) {
        self.released_textures.push(texture_id);
        self.tiles.remove(texture_id, &mut self.released_textures);
    }

    /// Move the ids of textures freed since the last call into `into`.
    pub(crate) fn take_released_textures(&mut self, into: &mut Vec<u64>) {
        for &texture in &self.released_textures {
            self.gpu_uses.forget(texture);
        }
        into.append(&mut self.released_textures);
    }

    /// Host-facing: a submission the host made and the textures its draws
    /// may sample (ADR 0071).
    pub(crate) fn record_gpu_submission(&mut self, submission: &GpuSubmission<'_>) {
        self.gpu_uses.record_submission(submission);
    }

    /// Host-facing: submissions the host's GPU is known to have finished.
    pub(crate) fn record_gpu_completion(&mut self, completion: GpuCompletion) {
        self.gpu_uses.record_completion(completion);
    }

    /// Writes so far that had to go into a texture a submitted frame may
    /// still be reading, so the GPU may have copied it (ADR 0071): atlas,
    /// palette and glyph pages all count.
    pub fn busy_texture_writes(&self) -> u64 {
        self.gpu_uses.busy_writes() + self.ttf_glyph_cache.busy_page_writes()
    }

    /// Host-facing: placements into atlas, palette and glyph pages so far,
    /// each of which chose its page by which textures are busy (ADR 0088).
    pub(crate) fn texture_page_placements(&self) -> u64 {
        self.gpu_uses.placements() + self.ttf_glyph_cache.placements()
    }

    /// What a draw with `variant` samples: the index texture holding its
    /// source and where in it, the palette page holding its row, and the row.
    pub(crate) fn palette_variant_texture(&self, variant: PaletteVariant) -> Option<IndexedSource> {
        let (image_texture_id, indices, rect, row) = self.owner.with_store(|stores| {
            let state = stores.palette_variant(variant)?;
            let indexed = stores.indexed_image(state.source)?;
            let (indices, rect): (IndexTextureSnapshot, SpriteRegionRect) =
                stores.indexed_texture(state.source)?;
            Some((indexed.texture_id, indices, rect, state.row))
        })?;
        let palette = self.palette_rows.page_texture(row)?;
        Some(IndexedSource {
            indices,
            rect,
            image_texture_id,
            palette,
            palette_row: row.row,
        })
    }

    pub(crate) fn sprite_region_source(
        &self,
        region: SpriteRegion,
    ) -> Option<(Image, SpriteRegionRect, SpriteRegionReadiness)> {
        self.owner.with_store(|stores| {
            let state = stores.sprite_region(region)?;
            Some((state.source_image?, state.rect, state.readiness.clone()))
        })
    }

    /// Make a loaded image drawable: packed into its atlas when it was
    /// loaded into one (`Assets::load_image_in`), otherwise on its own.
    pub(crate) fn set_image_ready(&mut self, image: Image, data: ImageData) -> Result<()> {
        let payload = match self.owner.with_store(|stores| stores.image_atlas(image)) {
            Some(atlas) => self.packed_image_payload(atlas, data)?,
            None => ImagePayload::own(allocate_texture_id()?, data, self.backend_caps),
        };
        self.owner.with_store_mut(|stores| {
            if let Some(state) = stores.image_mut(image) {
                *state = ImageState::Ready(payload);
            }
        });
        Ok(())
    }

    pub(crate) fn set_font_ready(&mut self, font: Font, payload: FontPayload) {
        self.owner.with_store_mut(|stores| {
            if let Some(state) = stores.font_mut(font) {
                *state = FontState::Ready(payload);
            }
        });
    }

    #[cfg(test)]
    pub(crate) fn sprite_region_count(&self) -> usize {
        self.owner.with_store(|stores| stores.sprite_region_count())
    }

    pub(crate) fn ensure_image_owner(&self, image: Image) -> Result<()> {
        self.ensure_resource_owner(image, HandleKind::Image, "Image")
    }

    pub(crate) fn ensure_font_owner(&self, font: Font) -> Result<()> {
        self.ensure_resource_owner(font, HandleKind::Font, "Font")
    }

    pub(crate) fn ensure_sprite_sheet_owner(&self, atlas: SpriteSheet) -> Result<()> {
        self.ensure_resource_owner(atlas, HandleKind::SpriteSheet, "SpriteSheet")
    }

    pub(crate) fn ensure_region_owner(&self, region: SpriteRegion) -> Result<()> {
        self.ensure_resource_owner(region, HandleKind::SpriteRegion, "SpriteRegion")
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

    pub(crate) fn ensure_region_live(&self, region: SpriteRegion) -> Result<()> {
        self.ensure_region_owner(region)?;
        if self
            .owner
            .with_store(|stores| stores.sprite_region(region).is_none())
        {
            return Err(stale(HandleKind::SpriteRegion, region.debug_id()));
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

    pub(super) fn ensure_resource_owner<H: StoreHandle>(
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
