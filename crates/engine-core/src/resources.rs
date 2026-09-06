//! Per-runtime resource stores for slim public handles.
//!
//! Public asset handles are small `Copy` keys. The mutable loading, ready,
//! failed, atlas, and backend-install state they name lives here so sprites,
//! text, audio playback, and load request deduplication pass handles by value
//! instead of cloning per-handle shared state. Backend-native objects still live
//! in renderer/audio sidecars; this module stores only framework-owned data.

use std::collections::HashMap;

use thunderdome::{Arena, Index};

use crate::renderer::indexed::{
    IndexedImage, IndexedImageData, IndexedImageState, PaletteVariant, PaletteVariantKey,
    PaletteVariantState,
};
use crate::{
    Atlas, AtlasRegion, AtlasRegionRect, Font, FontPayload, Image, ImageData, ImageSnapshot, Sound,
    SoundData,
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
    atlases: Arena<AtlasState>,
    atlas_regions: Arena<AtlasRegionState>,
    atlas_regions_by_image: HashMap<Image, Vec<AtlasRegion>>,
    indexed_images: Arena<IndexedImageState>,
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
            atlases: Arena::new(),
            atlas_regions: Arena::new(),
            atlas_regions_by_image: HashMap::new(),
            indexed_images: Arena::new(),
            palette_variants: Arena::new(),
            palette_variant_cache: HashMap::new(),
            bitmap_font_texture_ids: HashMap::new(),
        }
    }

    pub(crate) fn insert_loading_image(&mut self) -> Image {
        Image::from_index(self.owner, self.images.insert(ImageState::Loading))
    }

    pub(crate) fn insert_ready_image(&mut self, texture_id: u64, data: ImageData) -> Image {
        let index = self.images.insert(ImageState::Loading);
        let image = Image::from_index(self.owner, index);
        self.images[index] = ImageState::Ready(ImagePayload::new(texture_id, data));
        image
    }

    pub(crate) fn image_handles(&self) -> Vec<Image> {
        self.images
            .iter()
            .map(|(index, _)| Image::from_index(self.owner, index))
            .collect()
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
        self.images.remove(image.index())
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

    pub(crate) fn insert_atlas(&mut self, image: Image) -> Atlas {
        Atlas::from_index(self.owner, self.atlases.insert(AtlasState { image }))
    }

    pub(crate) fn atlas(&self, atlas: Atlas) -> Option<&AtlasState> {
        if atlas.owner() != self.owner {
            return None;
        }
        self.atlases.get(atlas.index())
    }

    pub(crate) fn remove_atlas(&mut self, atlas: Atlas) -> Option<AtlasState> {
        if atlas.owner() != self.owner {
            return None;
        }
        self.atlases.remove(atlas.index())
    }

    pub(crate) fn atlas_handles(&self) -> Vec<Atlas> {
        self.atlases
            .iter()
            .map(|(index, _)| Atlas::from_index(self.owner, index))
            .collect()
    }

    pub(crate) fn insert_atlas_region(
        &mut self,
        atlas: Atlas,
        rect: AtlasRegionRect,
        readiness: AtlasRegionReadiness,
    ) -> AtlasRegion {
        let source_image = self.atlas(atlas).map(|atlas| atlas.image);
        self.insert_atlas_region_with_source(atlas, source_image, rect, readiness)
    }

    pub(crate) fn insert_atlas_region_with_source(
        &mut self,
        atlas: Atlas,
        source_image: Option<Image>,
        rect: AtlasRegionRect,
        readiness: AtlasRegionReadiness,
    ) -> AtlasRegion {
        let region = AtlasRegion::from_index(
            self.owner,
            self.atlas_regions.insert(AtlasRegionState {
                atlas,
                rect,
                source_image,
                readiness,
            }),
        );
        if let Some(image) = source_image {
            self.atlas_regions_by_image
                .entry(image)
                .or_default()
                .push(region);
        }
        region
    }

    pub(crate) fn atlas_region(&self, region: AtlasRegion) -> Option<&AtlasRegionState> {
        if region.owner() != self.owner {
            return None;
        }
        self.atlas_regions.get(region.index())
    }

    pub(crate) fn atlas_region_mut(
        &mut self,
        region: AtlasRegion,
    ) -> Option<&mut AtlasRegionState> {
        if region.owner() != self.owner {
            return None;
        }
        self.atlas_regions.get_mut(region.index())
    }

    pub(crate) fn remove_atlas_region(&mut self, region: AtlasRegion) -> Option<AtlasRegionState> {
        if region.owner() != self.owner {
            return None;
        }
        let removed = self.atlas_regions.remove(region.index());
        if let Some(state) = &removed {
            if let Some(image) = state.source_image {
                if let Some(regions) = self.atlas_regions_by_image.get_mut(&image) {
                    regions.retain(|existing| *existing != region);
                    if regions.is_empty() {
                        self.atlas_regions_by_image.remove(&image);
                    }
                }
            }
        }
        removed
    }

    #[cfg(test)]
    pub(crate) fn atlas_region_count(&self) -> usize {
        self.atlas_regions.len()
    }

    pub(crate) fn atlas_regions_for_atlas(&self, atlas: Atlas) -> Vec<AtlasRegion> {
        self.atlas_regions
            .iter()
            .filter_map(|(index, region)| {
                (region.atlas == atlas).then(|| AtlasRegion::from_index(self.owner, index))
            })
            .collect()
    }

    pub(crate) fn atlas_regions_for_image(&self, image: Image) -> Vec<AtlasRegion> {
        self.atlas_regions_by_image
            .get(&image)
            .cloned()
            .unwrap_or_default()
    }

    pub(crate) fn insert_indexed_image(&mut self, data: IndexedImageData) -> IndexedImage {
        let (width, height, indices) = data.into_parts();
        IndexedImage::from_index(
            self.owner,
            self.indexed_images.insert(IndexedImageState {
                width,
                height,
                indices,
            }),
        )
    }

    pub(crate) fn indexed_image(&self, image: IndexedImage) -> Option<&IndexedImageState> {
        if image.owner() != self.owner {
            return None;
        }
        self.indexed_images.get(image.index())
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
        PaletteVariant::from_index(self.owner, self.palette_variants.insert(state))
    }

    pub(crate) fn palette_variant_handles(&self) -> Vec<PaletteVariant> {
        self.palette_variants
            .iter()
            .map(|(index, _)| PaletteVariant::from_index(self.owner, index))
            .collect()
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
            if let Some(key) = &state.cache_key {
                self.palette_variant_cache.remove(key);
            }
        }
        removed
    }

    pub(crate) fn palette_variants_for_indexed_image(
        &self,
        image: IndexedImage,
    ) -> Vec<PaletteVariant> {
        self.palette_variants
            .iter()
            .filter_map(|(index, variant)| {
                (variant.source == image).then(|| PaletteVariant::from_index(self.owner, index))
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ImagePayload {
    pub(crate) data: ImageData,
    pub(crate) snapshot: ImageSnapshot,
}

impl ImagePayload {
    pub(crate) fn new(id: u64, data: ImageData) -> Self {
        let (width, height) = data.dimensions();
        let pixels = data.pixels_arc();
        Self {
            data,
            snapshot: ImageSnapshot {
                id,
                width,
                height,
                pixels,
            },
        }
    }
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
pub(crate) struct AtlasState {
    pub(crate) image: Image,
}

#[derive(Debug, Clone)]
pub(crate) struct AtlasRegionState {
    pub(crate) atlas: Atlas,
    pub(crate) rect: AtlasRegionRect,
    pub(crate) source_image: Option<Image>,
    pub(crate) readiness: AtlasRegionReadiness,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AtlasRegionReadiness {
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
