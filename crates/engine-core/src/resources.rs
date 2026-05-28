//! Central resource stores for slim public handles.
//!
//! Public asset handles are small `Copy` keys. The mutable loading, ready,
//! failed, atlas, and backend-install state they name lives here so sprites,
//! text, audio playback, and load request deduplication pass handles by value
//! instead of cloning per-handle shared state. Backend-native objects still live
//! in renderer/audio sidecars; this module stores only framework-owned data.

use std::cell::RefCell;
use std::collections::HashMap;

use thunderdome::{Arena, Index};

use crate::renderer::indexed::{
    IndexedImage, IndexedImageData, IndexedImageState, PaletteVariant, PaletteVariantKey,
    PaletteVariantState,
};
use crate::{
    Atlas, AtlasRegion, AtlasRegionRect, BackendSoundId, Font, FontPayload, Image, ImageData,
    ImageSnapshot, Sound, SoundData,
};

thread_local! {
    static RESOURCE_STORES: RefCell<ResourceStores> = RefCell::new(ResourceStores::default());
}

pub(crate) fn with_resources<R>(f: impl FnOnce(&ResourceStores) -> R) -> R {
    RESOURCE_STORES.with(|stores| f(&stores.borrow()))
}

pub(crate) fn with_resources_mut<R>(f: impl FnOnce(&mut ResourceStores) -> R) -> R {
    RESOURCE_STORES.with(|stores| f(&mut stores.borrow_mut()))
}

#[derive(Default)]
pub(crate) struct ResourceStores {
    images: Arena<ImageState>,
    sounds: Arena<SoundState>,
    fonts: Arena<FontState>,
    atlases: Arena<AtlasState>,
    atlas_regions: Arena<AtlasRegionState>,
    atlas_regions_by_image: HashMap<Image, Vec<AtlasRegion>>,
    indexed_images: Arena<IndexedImageState>,
    palette_variants: Arena<PaletteVariantState>,
    palette_variant_cache: HashMap<PaletteVariantKey, PaletteVariant>,
}

impl ResourceStores {
    pub(crate) fn insert_loading_image(&mut self) -> Image {
        Image::from_index(self.images.insert(ImageState::Loading))
    }

    pub(crate) fn insert_ready_image(&mut self, data: ImageData) -> Image {
        let index = self.images.insert(ImageState::Loading);
        let image = Image::from_index(index);
        self.images[index] = ImageState::Ready(ImagePayload::new(image.debug_id(), data));
        image
    }

    pub(crate) fn image(&self, image: Image) -> Option<&ImageState> {
        self.images.get(image.index())
    }

    pub(crate) fn image_mut(&mut self, image: Image) -> Option<&mut ImageState> {
        self.images.get_mut(image.index())
    }

    pub(crate) fn remove_image(&mut self, image: Image) -> Option<ImageState> {
        self.images.remove(image.index())
    }

    pub(crate) fn insert_loading_sound(&mut self) -> Sound {
        Sound::from_index(self.sounds.insert(SoundState::Loading))
    }

    pub(crate) fn sound(&self, sound: Sound) -> Option<&SoundState> {
        self.sounds.get(sound.index())
    }

    pub(crate) fn sound_mut(&mut self, sound: Sound) -> Option<&mut SoundState> {
        self.sounds.get_mut(sound.index())
    }

    pub(crate) fn remove_sound(&mut self, sound: Sound) -> Option<SoundState> {
        self.sounds.remove(sound.index())
    }

    pub(crate) fn insert_loading_font(&mut self) -> Font {
        Font::from_index(self.fonts.insert(FontState::Loading))
    }

    pub(crate) fn insert_ready_font(&mut self, payload: FontPayload) -> Font {
        Font::from_index(self.fonts.insert(FontState::Ready(payload)))
    }

    pub(crate) fn font(&self, font: Font) -> Option<&FontState> {
        self.fonts.get(font.index())
    }

    pub(crate) fn font_handles(&self) -> Vec<Font> {
        self.fonts
            .iter()
            .map(|(index, _)| Font::from_index(index))
            .collect()
    }

    pub(crate) fn font_mut(&mut self, font: Font) -> Option<&mut FontState> {
        self.fonts.get_mut(font.index())
    }

    pub(crate) fn remove_font(&mut self, font: Font) -> Option<FontState> {
        self.fonts.remove(font.index())
    }

    pub(crate) fn insert_atlas(&mut self, image: Image) -> Atlas {
        Atlas::from_index(self.atlases.insert(AtlasState { image }))
    }

    pub(crate) fn atlas(&self, atlas: Atlas) -> Option<&AtlasState> {
        self.atlases.get(atlas.index())
    }

    pub(crate) fn remove_atlas(&mut self, atlas: Atlas) -> Option<AtlasState> {
        self.atlases.remove(atlas.index())
    }

    pub(crate) fn atlas_handles(&self) -> Vec<Atlas> {
        self.atlases
            .iter()
            .map(|(index, _)| Atlas::from_index(index))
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
        let region = AtlasRegion::from_index(self.atlas_regions.insert(AtlasRegionState {
            atlas,
            rect,
            source_image,
            readiness,
        }));
        if let Some(image) = source_image {
            self.atlas_regions_by_image
                .entry(image)
                .or_default()
                .push(region);
        }
        region
    }

    pub(crate) fn atlas_region(&self, region: AtlasRegion) -> Option<&AtlasRegionState> {
        self.atlas_regions.get(region.index())
    }

    pub(crate) fn atlas_region_mut(
        &mut self,
        region: AtlasRegion,
    ) -> Option<&mut AtlasRegionState> {
        self.atlas_regions.get_mut(region.index())
    }

    pub(crate) fn remove_atlas_region(&mut self, region: AtlasRegion) -> Option<AtlasRegionState> {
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

    pub(crate) fn atlas_regions_for_atlas(&self, atlas: Atlas) -> Vec<AtlasRegion> {
        self.atlas_regions
            .iter()
            .filter_map(|(index, region)| {
                (region.atlas == atlas).then(|| AtlasRegion::from_index(index))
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
        IndexedImage::from_index(self.indexed_images.insert(IndexedImageState {
            width,
            height,
            indices,
        }))
    }

    pub(crate) fn indexed_image(&self, image: IndexedImage) -> Option<&IndexedImageState> {
        self.indexed_images.get(image.index())
    }

    pub(crate) fn remove_indexed_image(
        &mut self,
        image: IndexedImage,
    ) -> Option<IndexedImageState> {
        self.indexed_images.remove(image.index())
    }

    pub(crate) fn insert_palette_variant(&mut self, state: PaletteVariantState) -> PaletteVariant {
        PaletteVariant::from_index(self.palette_variants.insert(state))
    }

    pub(crate) fn palette_variant(&self, variant: PaletteVariant) -> Option<&PaletteVariantState> {
        self.palette_variants.get(variant.index())
    }

    pub(crate) fn palette_variant_mut(
        &mut self,
        variant: PaletteVariant,
    ) -> Option<&mut PaletteVariantState> {
        self.palette_variants.get_mut(variant.index())
    }

    pub(crate) fn remove_palette_variant(
        &mut self,
        variant: PaletteVariant,
    ) -> Option<PaletteVariantState> {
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
                (variant.source == image).then(|| PaletteVariant::from_index(index))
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
    Ready(InstalledSound),
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InstalledSound {
    pub(crate) data: SoundData,
    pub(crate) backend_id: BackendSoundId,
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
    fn from_index(index: Index) -> Self;
    fn index(self) -> Index;
}
