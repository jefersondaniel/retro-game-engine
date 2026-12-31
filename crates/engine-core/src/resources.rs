//! Per-runtime resource stores for slim public handles.
//!
//! Public asset handles are small `Copy` keys. The mutable loading, ready,
//! failed, sprite sheet, and backend-install state they name lives here so sprites,
//! text, audio playback, and load request deduplication pass handles by value
//! instead of cloning per-handle shared state. Backend-native objects still live
//! in renderer/audio sidecars; this module stores only framework-owned data.

use std::collections::HashMap;

use thunderdome::{Arena, Index};

use crate::renderer::atlas_pages::{AtlasPages, AtlasSlot};
use crate::renderer::indexed::{
    IndexStorage, IndexedImage, IndexedImageState, PaletteVariant, PaletteVariantKey,
    PaletteVariantState,
};
use crate::{
    AlphaMode, Atlas, Font, FontPayload, Image, ImageData, ImageSnapshot, RendererBackendCaps,
    Sound, SoundData, SpriteRegion, SpriteRegionRect, SpriteSheet, TextureFilter, TexturePixels,
};

mod handle;
mod owner;

pub(crate) use handle::{OwnedId, OwnedIndex};
#[cfg(test)]
pub(crate) use owner::{registered_owner_count, reset_weak_lookup_count, weak_lookup_count};
pub(crate) use owner::{with_registered_store_mut, ResourceOwner, ResourceOwnerId};

pub(crate) fn foreign_handle_error(
    kind: crate::HandleKind,
    id: u64,
    handle_name: &str,
    facade_name: &str,
) -> anyhow::Error {
    anyhow::Error::new(crate::StaleHandle { kind, id }).context(format!(
        "foreign {handle_name} handle: {handle_name} and {facade_name} belong to different runtime owners; construct both from one RuntimeBuilder"
    ))
}

pub(crate) fn foreign_facade_error(
    kind: crate::HandleKind,
    id: u64,
    first: &str,
    second: &str,
) -> anyhow::Error {
    anyhow::Error::new(crate::StaleHandle { kind, id }).context(format!(
        "foreign runtime owner: {first} and {second} belong to different runtime owners; construct both from one RuntimeBuilder"
    ))
}

pub(crate) struct ResourceStores {
    owner: ResourceOwnerId,
    images: Arena<ImageState>,
    sounds: Arena<SoundState>,
    fonts: Arena<FontState>,
    sprite_sheets: Arena<SpriteSheetState>,
    sprite_regions: Arena<SpriteRegionState>,
    sprite_regions_by_image: HashMap<Image, Vec<SpriteRegion>>,
    indexed_images: Arena<IndexedImageState>,
    atlases: Arena<AtlasState>,
    /// The atlas each full-color image belongs to, from the moment it is
    /// requested (it may still be loading) until it is unloaded.
    image_atlases: HashMap<Image, Atlas>,
    palette_variants: Arena<PaletteVariantState>,
    palette_variant_cache: HashMap<PaletteVariantKey, PaletteVariant>,
    bitmap_font_texture_ids: HashMap<Font, u64>,
}

impl ResourceStores {
    pub(crate) fn new(owner: ResourceOwnerId) -> Self {
        Self {
            owner,
            images: Arena::new(),
            sounds: Arena::new(),
            fonts: Arena::new(),
            sprite_sheets: Arena::new(),
            sprite_regions: Arena::new(),
            sprite_regions_by_image: HashMap::new(),
            indexed_images: Arena::new(),
            atlases: Arena::new(),
            image_atlases: HashMap::new(),
            palette_variants: Arena::new(),
            palette_variant_cache: HashMap::new(),
            bitmap_font_texture_ids: HashMap::new(),
        }
    }

    pub(crate) fn insert_loading_image(&mut self) -> Image {
        Image::from_index(self.owner, self.images.insert(ImageState::Loading))
    }

    pub(crate) fn insert_ready_image(&mut self, payload: ImagePayload) -> Image {
        Image::from_index(self.owner, self.images.insert(ImageState::Ready(payload)))
    }

    pub(crate) fn image(&self, image: Image) -> Option<&ImageState> {
        if image.owner() != self.owner {
            return None;
        }
        self.images.get(image.index())
    }

    pub(crate) fn image_mut(&mut self, image: Image) -> Option<&mut ImageState> {
        if image.owner() != self.owner {
            return None;
        }
        self.images.get_mut(image.index())
    }

    pub(crate) fn remove_image(&mut self, image: Image) -> Option<ImageState> {
        if image.owner() != self.owner {
            return None;
        }
        self.image_atlases.remove(&image);
        self.images.remove(image.index())
    }

    /// Where a ready image's texels are drawn from: its own texture or its
    /// atlas page, and its rectangle there.
    pub(crate) fn image_texture(&self, image: Image) -> Option<(ImageSnapshot, SpriteRegionRect)> {
        let Some(ImageState::Ready(payload)) = self.image(image) else {
            return None;
        };
        match &payload.storage {
            ImageStorage::Own(pixels) => Some((
                ImageSnapshot {
                    changes: Default::default(),
                    id: payload.texture_id,
                    revision: 0,
                    width: payload.width,
                    height: payload.height,
                    pixels: pixels.clone(),
                },
                SpriteRegionRect {
                    x: 0,
                    y: 0,
                    width: payload.width,
                    height: payload.height,
                },
            )),
            ImageStorage::Packed { atlas, slot } => {
                let page = self.atlas(*atlas)?.color.page_texture(slot.page)?;
                Some((
                    ImageSnapshot {
                        changes: page.changes,
                        id: page.id,
                        revision: page.revision,
                        width: page.width,
                        height: page.height,
                        pixels: page.pixels.into(),
                    },
                    slot.rect,
                ))
            }
        }
    }

    /// What `image_texture` would give, without cloning pixels: the id and
    /// revision of the texture, the image's rectangle in it, and how the
    /// image is sampled.
    pub(crate) fn image_texture_identity(
        &self,
        image: Image,
    ) -> Option<(u64, u64, SpriteRegionRect, ImageSampling)> {
        let Some(ImageState::Ready(payload)) = self.image(image) else {
            return None;
        };
        match &payload.storage {
            ImageStorage::Own(_) => Some((
                payload.texture_id,
                0,
                SpriteRegionRect {
                    x: 0,
                    y: 0,
                    width: payload.width,
                    height: payload.height,
                },
                payload.sampling,
            )),
            ImageStorage::Packed { atlas, slot } => {
                let (id, revision) = self.atlas(*atlas)?.color.page_identity(slot.page)?;
                Some((id, revision, slot.rect, payload.sampling))
            }
        }
    }

    /// A ready image's pixels; an image packed in an atlas is copied out of
    /// its page.
    pub(crate) fn image_data(&self, image: Image) -> Option<ImageData> {
        let Some(ImageState::Ready(payload)) = self.image(image) else {
            return None;
        };
        match &payload.storage {
            ImageStorage::Own(pixels) => Some(ImageData::Rgba8 {
                width: payload.width,
                height: payload.height,
                pixels: pixels.read().into_arc(),
                alpha: payload.sampling.alpha,
                filter: payload.sampling.filter,
                source: None,
            }),
            ImageStorage::Packed { atlas, slot } => {
                let pixels = self.atlas(*atlas)?.color.copy_out(*slot)?;
                let data = match payload.sampling.alpha {
                    AlphaMode::Straight => ImageData::rgba8(payload.width, payload.height, pixels),
                    AlphaMode::Premultiplied => {
                        ImageData::premultiplied_rgba8(payload.width, payload.height, pixels)
                    }
                };
                data.ok()
                    .map(|data| data.with_filter(payload.sampling.filter))
            }
        }
    }

    pub(crate) fn insert_atlas(&mut self, state: AtlasState) -> Atlas {
        Atlas::from_index(self.owner, self.atlases.insert(state))
    }

    pub(crate) fn atlas(&self, atlas: Atlas) -> Option<&AtlasState> {
        if atlas.owner() != self.owner {
            return None;
        }
        self.atlases.get(atlas.index())
    }

    pub(crate) fn atlas_mut(&mut self, atlas: Atlas) -> Option<&mut AtlasState> {
        if atlas.owner() != self.owner {
            return None;
        }
        self.atlases.get_mut(atlas.index())
    }

    pub(crate) fn remove_atlas(&mut self, atlas: Atlas) -> Option<AtlasState> {
        if atlas.owner() != self.owner {
            return None;
        }
        self.atlases.remove(atlas.index())
    }

    pub(crate) fn atlases_mut(&mut self) -> impl Iterator<Item = &mut AtlasState> {
        self.atlases.iter_mut().map(|(_, state)| state)
    }

    /// Record that `image` (loading or ready) belongs to `atlas`.
    pub(crate) fn set_image_atlas(&mut self, image: Image, atlas: Atlas) {
        self.image_atlases.insert(image, atlas);
    }

    pub(crate) fn image_atlas(&self, image: Image) -> Option<Atlas> {
        self.image_atlases.get(&image).copied()
    }

    /// Every full-color and indexed image that belongs to `atlas`.
    pub(crate) fn atlas_members(&self, atlas: Atlas) -> (Vec<Image>, Vec<IndexedImage>) {
        let images = self
            .image_atlases
            .iter()
            .filter_map(|(image, owner)| (*owner == atlas).then_some(*image))
            .collect();
        let indexed = self
            .indexed_images
            .iter()
            .filter_map(|(index, state)| {
                (state.atlas == Some(atlas)).then(|| IndexedImage::from_index(self.owner, index))
            })
            .collect();
        (images, indexed)
    }

    pub(crate) fn insert_loading_sound(&mut self) -> Sound {
        Sound::from_index(self.owner, self.sounds.insert(SoundState::Loading))
    }

    pub(crate) fn sound(&self, sound: Sound) -> Option<&SoundState> {
        if sound.owner() != self.owner {
            return None;
        }
        self.sounds.get(sound.index())
    }

    pub(crate) fn sound_mut(&mut self, sound: Sound) -> Option<&mut SoundState> {
        if sound.owner() != self.owner {
            return None;
        }
        self.sounds.get_mut(sound.index())
    }

    pub(crate) fn remove_sound(&mut self, sound: Sound) -> Option<SoundState> {
        if sound.owner() != self.owner {
            return None;
        }
        self.sounds.remove(sound.index())
    }

    #[cfg(test)]
    pub(crate) fn sound_count(&self) -> usize {
        self.sounds.len()
    }

    pub(crate) fn insert_loading_font(&mut self) -> Font {
        Font::from_index(self.owner, self.fonts.insert(FontState::Loading))
    }

    pub(crate) fn insert_ready_font(&mut self, payload: FontPayload) -> Font {
        Font::from_index(self.owner, self.fonts.insert(FontState::Ready(payload)))
    }

    pub(crate) fn insert_ready_bitmap_font(
        &mut self,
        texture_id: u64,
        payload: FontPayload,
    ) -> Font {
        let font = self.insert_ready_font(payload);
        self.bitmap_font_texture_ids.insert(font, texture_id);
        font
    }

    pub(crate) fn bitmap_font_texture_id(&self, font: Font) -> Option<u64> {
        self.bitmap_font_texture_ids.get(&font).copied()
    }

    pub(crate) fn font(&self, font: Font) -> Option<&FontState> {
        if font.owner() != self.owner {
            return None;
        }
        self.fonts.get(font.index())
    }

    pub(crate) fn font_handles(&self) -> Vec<Font> {
        self.fonts
            .iter()
            .map(|(index, _)| Font::from_index(self.owner, index))
            .collect()
    }

    pub(crate) fn font_mut(&mut self, font: Font) -> Option<&mut FontState> {
        if font.owner() != self.owner {
            return None;
        }
        self.fonts.get_mut(font.index())
    }

    pub(crate) fn remove_font(&mut self, font: Font) -> Option<FontState> {
        if font.owner() != self.owner {
            return None;
        }
        let removed = self.fonts.remove(font.index());
        if removed.is_some() {
            self.bitmap_font_texture_ids.remove(&font);
        }
        removed
    }

    pub(crate) fn insert_sprite_sheet(&mut self, image: Image) -> SpriteSheet {
        SpriteSheet::from_index(
            self.owner,
            self.sprite_sheets.insert(SpriteSheetState { image }),
        )
    }

    pub(crate) fn sprite_sheet(&self, sheet: SpriteSheet) -> Option<&SpriteSheetState> {
        if sheet.owner() != self.owner {
            return None;
        }
        self.sprite_sheets.get(sheet.index())
    }

    pub(crate) fn remove_sprite_sheet(&mut self, sheet: SpriteSheet) -> Option<SpriteSheetState> {
        if sheet.owner() != self.owner {
            return None;
        }
        self.sprite_sheets.remove(sheet.index())
    }

    /// Whether a sprite sheet cuts `image`, without collecting them.
    pub(crate) fn has_sprite_sheet_of(&self, image: Image) -> bool {
        self.sprite_sheets
            .iter()
            .any(|(_, sheet)| sheet.image == image)
    }

    /// The sprite regions cut from `image`.
    pub(crate) fn sprite_regions_of(&self, image: Image) -> &[SpriteRegion] {
        self.sprite_regions_by_image
            .get(&image)
            .map_or(&[], Vec::as_slice)
    }

    pub(crate) fn sprite_sheet_handles(&self) -> Vec<SpriteSheet> {
        self.sprite_sheets
            .iter()
            .map(|(index, _)| SpriteSheet::from_index(self.owner, index))
            .collect()
    }

    pub(crate) fn insert_sprite_region(
        &mut self,
        sheet: SpriteSheet,
        rect: SpriteRegionRect,
        readiness: SpriteRegionReadiness,
    ) -> SpriteRegion {
        let source_image = self.sprite_sheet(sheet).map(|state| state.image);
        self.insert_sprite_region_with_source(sheet, source_image, rect, readiness)
    }

    pub(crate) fn insert_sprite_region_with_source(
        &mut self,
        sheet: SpriteSheet,
        source_image: Option<Image>,
        rect: SpriteRegionRect,
        readiness: SpriteRegionReadiness,
    ) -> SpriteRegion {
        let region = SpriteRegion::from_index(
            self.owner,
            self.sprite_regions.insert(SpriteRegionState {
                sheet,
                rect,
                source_image,
                readiness,
            }),
        );
        if let Some(image) = source_image {
            self.sprite_regions_by_image
                .entry(image)
                .or_default()
                .push(region);
        }
        region
    }

    pub(crate) fn sprite_region(&self, region: SpriteRegion) -> Option<&SpriteRegionState> {
        if region.owner() != self.owner {
            return None;
        }
        self.sprite_regions.get(region.index())
    }

    pub(crate) fn sprite_region_mut(
        &mut self,
        region: SpriteRegion,
    ) -> Option<&mut SpriteRegionState> {
        if region.owner() != self.owner {
            return None;
        }
        self.sprite_regions.get_mut(region.index())
    }

    pub(crate) fn remove_sprite_region(
        &mut self,
        region: SpriteRegion,
    ) -> Option<SpriteRegionState> {
        if region.owner() != self.owner {
            return None;
        }
        let removed = self.sprite_regions.remove(region.index());
        if let Some(state) = &removed {
            if let Some(image) = state.source_image {
                if let Some(regions) = self.sprite_regions_by_image.get_mut(&image) {
                    regions.retain(|existing| *existing != region);
                    if regions.is_empty() {
                        self.sprite_regions_by_image.remove(&image);
                    }
                }
            }
        }
        removed
    }

    #[cfg(test)]
    pub(crate) fn sprite_region_count(&self) -> usize {
        self.sprite_regions.len()
    }

    pub(crate) fn sprite_regions_for_sheet(&self, sheet: SpriteSheet) -> Vec<SpriteRegion> {
        self.sprite_regions
            .iter()
            .filter_map(|(index, region)| {
                (region.sheet == sheet).then(|| SpriteRegion::from_index(self.owner, index))
            })
            .collect()
    }

    pub(crate) fn sprite_regions_for_image(&self, image: Image) -> Vec<SpriteRegion> {
        self.sprite_regions_by_image
            .get(&image)
            .cloned()
            .unwrap_or_default()
    }

    pub(crate) fn insert_indexed_image(&mut self, state: IndexedImageState) -> IndexedImage {
        IndexedImage::from_index(self.owner, self.indexed_images.insert(state))
    }

    pub(crate) fn indexed_image(&self, image: IndexedImage) -> Option<&IndexedImageState> {
        if image.owner() != self.owner {
            return None;
        }
        self.indexed_images.get(image.index())
    }

    /// Where an indexed image's indices are drawn from: the snapshot fields
    /// of its own texture or of its atlas page, and its rectangle there.
    pub(crate) fn indexed_texture(
        &self,
        image: IndexedImage,
    ) -> Option<(crate::IndexTextureSnapshot, SpriteRegionRect)> {
        let state = self.indexed_image(image)?;
        match &state.storage {
            IndexStorage::Own(indices) => Some((
                crate::IndexTextureSnapshot {
                    changes: Default::default(),
                    id: state.texture_id,
                    revision: 0,
                    width: state.width,
                    height: state.height,
                    indices: indices.clone().into(),
                },
                SpriteRegionRect {
                    x: 0,
                    y: 0,
                    width: state.width,
                    height: state.height,
                },
            )),
            IndexStorage::Packed(slot) => {
                let atlas = state.atlas?;
                let page = self.atlas(atlas)?.index.page_texture(slot.page)?;
                Some((
                    crate::IndexTextureSnapshot {
                        changes: page.changes,
                        id: page.id,
                        revision: page.revision,
                        width: page.width,
                        height: page.height,
                        indices: page.pixels.into(),
                    },
                    slot.rect,
                ))
            }
        }
    }

    /// What `indexed_texture` would give, without cloning indices: the id
    /// and revision of the texture, and the image's rectangle in it.
    pub(crate) fn indexed_texture_identity(
        &self,
        image: IndexedImage,
    ) -> Option<(u64, u64, SpriteRegionRect)> {
        let state = self.indexed_image(image)?;
        match &state.storage {
            IndexStorage::Own(_) => Some((
                state.texture_id,
                0,
                SpriteRegionRect {
                    x: 0,
                    y: 0,
                    width: state.width,
                    height: state.height,
                },
            )),
            IndexStorage::Packed(slot) => {
                let atlas = state.atlas?;
                let (id, revision) = self.atlas(atlas)?.index.page_identity(slot.page)?;
                Some((id, revision, slot.rect))
            }
        }
    }

    pub(crate) fn remove_indexed_image(
        &mut self,
        image: IndexedImage,
    ) -> Option<IndexedImageState> {
        if image.owner() != self.owner {
            return None;
        }
        self.indexed_images.remove(image.index())
    }

    pub(crate) fn insert_palette_variant(&mut self, state: PaletteVariantState) -> PaletteVariant {
        let source = state.source;
        let variant = PaletteVariant::from_index(self.owner, self.palette_variants.insert(state));
        if let Some(image) = self.indexed_images.get_mut(source.index()) {
            image.variants.push(variant);
        }
        variant
    }

    pub(crate) fn palette_variant(&self, variant: PaletteVariant) -> Option<&PaletteVariantState> {
        if variant.owner() != self.owner {
            return None;
        }
        self.palette_variants.get(variant.index())
    }

    pub(crate) fn palette_variant_mut(
        &mut self,
        variant: PaletteVariant,
    ) -> Option<&mut PaletteVariantState> {
        if variant.owner() != self.owner {
            return None;
        }
        self.palette_variants.get_mut(variant.index())
    }

    pub(crate) fn remove_palette_variant(
        &mut self,
        variant: PaletteVariant,
    ) -> Option<PaletteVariantState> {
        if variant.owner() != self.owner {
            return None;
        }
        let removed = self.palette_variants.remove(variant.index());
        if let Some(state) = &removed {
            if state.cached {
                self.palette_variant_cache.remove(&state.cache_key());
            }
            if let Some(image) = self.indexed_images.get_mut(state.source.index()) {
                image.variants.retain(|&kept| kept != variant);
            }
        }
        removed
    }

    /// Every palette variant of any of `images`, in one pass.
    pub(crate) fn palette_variants_for_indexed_images(
        &self,
        images: &std::collections::HashSet<IndexedImage>,
    ) -> Vec<PaletteVariant> {
        self.palette_variants
            .iter()
            .filter_map(|(index, variant)| {
                images
                    .contains(&variant.source)
                    .then(|| PaletteVariant::from_index(self.owner, index))
            })
            .collect()
    }

    pub(crate) fn cached_palette_variant(&self, key: &PaletteVariantKey) -> Option<PaletteVariant> {
        self.palette_variant_cache.get(key).copied()
    }

    pub(crate) fn cache_palette_variant(
        &mut self,
        key: PaletteVariantKey,
        variant: PaletteVariant,
    ) {
        self.palette_variant_cache.insert(key, variant);
    }

    pub(crate) fn uncache_palette_variant(&mut self, key: &PaletteVariantKey) {
        self.palette_variant_cache.remove(key);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ImageState {
    Loading,
    Installing(ImageData),
    Ready(ImagePayload),
    Failed(String),
}

/// A ready full-color image. `texture_id` names its own texture, or keys
/// derived copies (tiles, a mesh's standalone copy) of an image packed in an
/// atlas page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ImagePayload {
    pub(crate) texture_id: u64,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) storage: ImageStorage,
    /// How the image is drawn, kept from its `ImageData` because a packed
    /// image's page holds only texels. Images of either `AlphaMode` share
    /// atlas pages: each draw tells the shader how to read its texels.
    pub(crate) sampling: ImageSampling,
}

/// How a full-color image's texels are read when it is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ImageSampling {
    pub(crate) alpha: AlphaMode,
    pub(crate) filter: TextureFilter,
}

impl ImageSampling {
    pub(crate) fn of(data: &ImageData) -> Self {
        Self {
            alpha: data.alpha_mode(),
            filter: data.filter(),
        }
    }
}

/// Where a ready full-color image's pixels live.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ImageStorage {
    /// A texture of its own.
    Own(TexturePixels),
    /// A region of one of its atlas's pages (`atlas_pages.rs`).
    Packed { atlas: Atlas, slot: AtlasSlot },
}

impl ImagePayload {
    /// An image with a texture of its own, held as the host with `caps` needs.
    pub(crate) fn own(texture_id: u64, data: ImageData, caps: RendererBackendCaps) -> Self {
        let (width, height) = data.dimensions();
        Self {
            texture_id,
            width,
            height,
            sampling: ImageSampling::of(&data),
            storage: ImageStorage::Own(data.into_texture_pixels(caps)),
        }
    }

    pub(crate) fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Bytes of the image's own texture; 0 when it is packed in a page.
    pub(crate) fn own_texture_bytes(&self) -> u64 {
        match &self.storage {
            ImageStorage::Own(pixels) => pixels.len() as u64,
            ImageStorage::Packed { .. } => 0,
        }
    }
}

/// A game-created atlas: its full-color pages and its indexed pages.
#[derive(Debug)]
pub(crate) struct AtlasState {
    pub(crate) color: AtlasPages,
    pub(crate) index: AtlasPages,
    /// Bytes of the images too large for a page, each a texture of its own
    /// that belongs to the atlas.
    pub(crate) standalone_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SoundState {
    Loading,
    Installing(SoundData),
    Ready(SoundData),
    Failed(String),
}

#[derive(Debug, Clone)]
pub(crate) enum FontState {
    Loading,
    Installing(FontPayload),
    Ready(FontPayload),
    Failed(String),
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct SpriteSheetState {
    pub(crate) image: Image,
}

#[derive(Debug, Clone)]
pub(crate) struct SpriteRegionState {
    pub(crate) sheet: SpriteSheet,
    pub(crate) rect: SpriteRegionRect,
    pub(crate) source_image: Option<Image>,
    pub(crate) readiness: SpriteRegionReadiness,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SpriteRegionReadiness {
    Pending,
    Ready,
    Failed(String),
}

pub(crate) trait StoreHandle: Copy {
    fn from_owned_index(index: OwnedIndex) -> Self;
    fn owned_index(self) -> OwnedIndex;

    fn from_index(owner: ResourceOwnerId, index: Index) -> Self {
        Self::from_owned_index(OwnedIndex::new(owner, index))
    }

    fn index(self) -> Index {
        self.owned_index().index()
    }

    fn owner(self) -> ResourceOwnerId {
        self.owned_index().owner()
    }

    fn debug_id(self) -> u64 {
        self.index().to_bits()
    }
}
