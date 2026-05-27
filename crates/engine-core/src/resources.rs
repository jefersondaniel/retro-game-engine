//! Central resource stores for slim public handles.
//!
//! Public asset handles are small `Copy` keys. The mutable loading, ready,
//! failed, atlas, and backend-install state they name lives here so sprites,
//! text, audio playback, and load request deduplication pass handles by value
//! instead of cloning per-handle shared state. Backend-native objects still live
//! in renderer/audio sidecars; this module stores only framework-owned data.

use std::cell::RefCell;
use std::sync::Arc;

use thunderdome::{Arena, Index};

use crate::{
    Atlas, AtlasRegion, AtlasRegionRect, BackendSoundId, Font, Image, ImageData, ImageSnapshot,
    Sound, SoundData, TtfFontData,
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

    pub(crate) fn insert_ready_font(&mut self, data: TtfFontData) -> Font {
        Font::from_index(self.fonts.insert(FontState::Ready(data)))
    }

    pub(crate) fn font(&self, font: Font) -> Option<&FontState> {
        self.fonts.get(font.index())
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
        AtlasRegion::from_index(self.atlas_regions.insert(AtlasRegionState {
            atlas,
            rect,
            readiness,
        }))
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
        self.atlas_regions.remove(region.index())
    }

    pub(crate) fn atlas_region_handles(&self) -> Vec<AtlasRegion> {
        self.atlas_regions
            .iter()
            .map(|(index, _)| AtlasRegion::from_index(index))
            .collect()
    }

    pub(crate) fn atlas_regions_for_atlas(&self, atlas: Atlas) -> Vec<AtlasRegion> {
        self.atlas_regions
            .iter()
            .filter_map(|(index, region)| {
                (region.atlas == atlas).then(|| AtlasRegion::from_index(index))
            })
            .collect()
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
        let pixels = Arc::from(data.pixels().to_vec().into_boxed_slice());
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
    Installing(TtfFontData),
    Ready(TtfFontData),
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
