//! Game-created atlases: images the engine packs into shared textures and
//! frees as a unit (ADR 0043).
//!
//! By default every image gets a texture of its own. A game that draws many
//! small images together creates an `Atlas`, adds images to it with
//! `create_image_in`, `create_indexed_image_in` or `Assets::load_image_in`,
//! and destroys it when the images are no longer needed. Sprites of images in
//! one atlas sample a few shared pages, so they batch into few draws. The
//! engine sizes and packs the pages (`atlas_pages.rs`), so games never deal
//! with texture size limits: an image too large for a page gets a texture of
//! its own that still belongs to the atlas.
//!
//! Destroying an atlas unloads every image in it, their palette variants,
//! sprite sheets, and the sprites and meshes showing them, in one pass over
//! the items. Their GPU textures are released to hosts at once
//! (`Renderer::released_textures`). Pre-packed sprite sheets are a different
//! thing (`sprite_sheet.rs`): regions of one image an artist or tool packed.

use std::collections::HashSet;
use std::fmt;

use crate::resources::{
    AtlasState, ImagePayload, ImageSampling, ImageState, ImageStorage, OwnedIndex, ResourceOwnerId,
    StoreHandle,
};
use crate::{HandleKind, Image, ImageData, Result, StaleHandle};

use super::atlas_admission::AtlasAdmission;
use super::atlas_pages::{AtlasPages, ATLAS_PAGE_SIZE};
use super::indexed::{IndexStorage, IndexedImageState};
use super::layer_runs::Dependency;
use super::texture_id::allocate_texture_id;
use super::{
    IndexedImage, IndexedImageData, IndexedImageView, MeshSource, PaletteVariant, Renderer,
    SpriteSource,
};

/// What an atlas takes in memory: its pages, whole, and the images too large
/// for a page. A game that unloads images from an atlas during play can keep
/// it under a budget of its own with these (ADR 0068).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AtlasMemory {
    /// Bytes of the atlas's pages: every row a page has, its free cells too.
    /// A full-color texel takes four bytes, an indexed one one.
    pub page_bytes: u64,
    /// Bytes of the page cells its images take, each with its one-texel
    /// gutter and its shelf's spare rows. What `page_bytes` holds beyond this
    /// is free for more images.
    pub cell_bytes: u64,
    /// Bytes of its images too large for a page, each a texture of its own.
    pub standalone_bytes: u64,
    /// The free bytes of the pages no submitted frame may still be reading:
    /// room an image can take now without the GPU copying a page (ADR 0071).
    /// Busy pages' free bytes are in `page_bytes` but not here.
    pub idle_free_bytes: u64,
}

impl AtlasMemory {
    /// Every byte the atlas takes: its pages and its standalone images.
    pub fn total_bytes(&self) -> u64 {
        self.page_bytes + self.standalone_bytes
    }
}

/// A group of images the engine packs into shared textures and frees
/// together, such as one level's, one screen's or one character's pictures.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Atlas {
    owned: OwnedIndex,
}

impl Atlas {
    pub fn debug_id(self) -> u64 {
        self.owned.index().to_bits()
    }

    pub(crate) fn owner(self) -> ResourceOwnerId {
        self.owned.owner()
    }
}

impl fmt::Debug for Atlas {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Atlas")
            .field("owner", &self.owner().debug_fingerprint())
            .field("debug_id", &self.debug_id())
            .finish_non_exhaustive()
    }
}

impl StoreHandle for Atlas {
    fn from_owned_index(owned: OwnedIndex) -> Self {
        Self { owned }
    }

    fn owned_index(self) -> OwnedIndex {
        self.owned
    }
}

/// How an atlas lays out its pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AtlasConfig {
    /// Texels on a side of each page, a power of two from
    /// `AtlasConfig::SMALLEST_PAGE_SIZE` to `AtlasConfig::DEFAULT_PAGE_SIZE`
    /// (fewer when the GPU's textures can't be that large). Images larger
    /// than a page get a texture of their own. Larger pages batch more
    /// sprites in one draw; smaller ones free less at a time and cost less
    /// when a page must be copied. An atlas whose images come and go during
    /// play, pages freed whole to keep it within a budget, may want smaller
    /// pages (ADR 0071).
    pub page_size: u32,
}

impl AtlasConfig {
    /// The page side `create_atlas` uses, and the largest an atlas may ask
    /// for: 2048 texels.
    pub const DEFAULT_PAGE_SIZE: u32 = ATLAS_PAGE_SIZE;
    /// The smallest page side an atlas may ask for: 256 texels.
    pub const SMALLEST_PAGE_SIZE: u32 = 256;
}

impl Default for AtlasConfig {
    fn default() -> Self {
        Self {
            page_size: Self::DEFAULT_PAGE_SIZE,
        }
    }
}

impl Renderer {
    /// An empty atlas. Its texture pages are made as images are added.
    pub fn create_atlas(&mut self) -> Result<Atlas> {
        self.create_atlas_with(AtlasConfig::default())
    }

    /// An empty atlas whose pages are laid out as `config` says.
    pub fn create_atlas_with(&mut self, config: AtlasConfig) -> Result<Atlas> {
        anyhow::ensure!(
            config.page_size.is_power_of_two()
                && (AtlasConfig::SMALLEST_PAGE_SIZE..=AtlasConfig::DEFAULT_PAGE_SIZE)
                    .contains(&config.page_size),
            "an atlas page size must be a power of two from {} to {}, not {}",
            AtlasConfig::SMALLEST_PAGE_SIZE,
            AtlasConfig::DEFAULT_PAGE_SIZE,
            config.page_size,
        );
        let max = self.backend_caps.max_texture_size;
        Ok(self.owner.with_store_mut(|stores| {
            stores.insert_atlas(AtlasState {
                color: AtlasPages::with_page_size(4, config.page_size, max),
                index: AtlasPages::with_page_size(1, config.page_size, max),
                standalone_bytes: 0,
            })
        }))
    }

    /// A full-color image packed into `atlas`'s pages, so its sprites batch
    /// with the atlas's other images. It is freed with the atlas, or alone
    /// with `unload_image`.
    pub fn create_image_in(&mut self, atlas: Atlas, data: ImageData) -> Result<Image> {
        match self.image_in_within(atlas, data, None)? {
            AtlasAdmission::Created(image) => Ok(image),
            AtlasAdmission::Full(_) => unreachable!("an atlas with no limit takes every image"),
        }
    }

    /// `create_image_in` with at most `most_new_bytes` added to the atlas
    /// (anything when `None`).
    pub(crate) fn image_in_within(
        &mut self,
        atlas: Atlas,
        data: ImageData,
        most_new_bytes: Option<u64>,
    ) -> Result<AtlasAdmission<Image, ImageData>> {
        self.ensure_atlas_live(atlas)?;
        self.validate_image_data(&data)?;
        let payload = match self.packed_image_payload_within(atlas, data, most_new_bytes)? {
            AtlasAdmission::Created(payload) => payload,
            AtlasAdmission::Full(data) => return Ok(AtlasAdmission::Full(data)),
        };
        Ok(AtlasAdmission::Created(self.owner.with_store_mut(
            |stores| {
                let image = stores.insert_ready_image(payload);
                stores.set_image_atlas(image, atlas);
                image
            },
        )))
    }

    /// An indexed image packed into `atlas`'s index pages. Sprites of its
    /// palette variants batch with the atlas's other indexed images, whatever
    /// their palettes.
    pub fn create_indexed_image_in(
        &mut self,
        atlas: Atlas,
        data: IndexedImageData,
    ) -> Result<IndexedImage> {
        self.create_indexed_image_in_from_view(atlas, data.view())
    }

    /// `create_indexed_image_in` from indices the caller keeps: they are
    /// copied into a page, or into a texture of the image's own when it is
    /// too large for one, before this returns (ADR 0091). The image is the
    /// same as the one `IndexedImageData` with those indices makes.
    pub fn create_indexed_image_in_from_view(
        &mut self,
        atlas: Atlas,
        image: IndexedImageView<'_>,
    ) -> Result<IndexedImage> {
        match self.indexed_image_in_within(atlas, image, None)? {
            Some(image) => Ok(image),
            None => unreachable!("an atlas with no limit takes every image"),
        }
    }

    /// `create_indexed_image_in_from_view` with at most `most_new_bytes`
    /// added to the atlas (anything when `None`). `None` when it would add
    /// more, with nothing changed.
    pub(crate) fn indexed_image_in_within(
        &mut self,
        atlas: Atlas,
        image: IndexedImageView<'_>,
        most_new_bytes: Option<u64>,
    ) -> Result<Option<IndexedImage>> {
        self.ensure_atlas_live(atlas)?;
        let texture_id = allocate_texture_id()?;
        let (width, height) = (image.width(), image.height());
        let uses = &self.gpu_uses;
        let packed = self.owner.with_store_mut(|stores| {
            let pages = &mut stores
                .atlas_mut(atlas)
                .expect("the atlas was checked above")
                .index;
            if !pages.accepts(width, height) {
                return Ok(None);
            }
            pages
                .insert_within(width, height, image.indices(), most_new_bytes, uses)
                .map(|slot| Some(slot.map(IndexStorage::Packed)))
        })?;
        let storage = match packed {
            Some(Some(storage)) => storage,
            Some(None) => return Ok(None),
            None => {
                let bytes = image.indices().len() as u64;
                if most_new_bytes.is_some_and(|most| bytes > most) {
                    return Ok(None);
                }
                self.owner.with_store_mut(|stores| {
                    stores
                        .atlas_mut(atlas)
                        .expect("the atlas was checked above")
                        .standalone_bytes += bytes;
                });
                // Copied whether the indices were lent or owned, as an
                // `Arc<[u8]>` keeps its counts before its bytes.
                IndexStorage::Own(std::sync::Arc::from(image.indices()))
            }
        };
        // Found only once the atlas has taken the image, so a refused one
        // costs no scan.
        let max_index = image.largest_index();
        self.pages_grew_in(atlas);
        let state = IndexedImageState {
            texture_id,
            width,
            height,
            max_index,
            storage,
            atlas: Some(atlas),
            variants: Vec::new(),
        };
        Ok(Some(self.owner.with_store_mut(|stores| {
            stores.insert_indexed_image(state)
        })))
    }

    /// Unload every image in `atlas` (and images still loading into it),
    /// their palette variants and sprite sheets, and the sprites and meshes
    /// showing them, then free its pages. Destroying a destroyed or foreign
    /// atlas does nothing.
    pub fn destroy_atlas(&mut self, atlas: Atlas) -> Result<()> {
        if atlas.owner() != self.owner.id() {
            return Ok(());
        }
        let Some((images, indexed)) = self
            .owner
            .with_store(|stores| stores.atlas(atlas).map(|_| stores.atlas_members(atlas)))
        else {
            return Ok(());
        };
        let images: HashSet<Image> = images.into_iter().collect();
        let indexed: HashSet<IndexedImage> = indexed.into_iter().collect();

        // Store entries first: packed images need no slot release, since the
        // atlas's pages all go below.
        let mut released = Vec::new();
        let variants = self.owner.with_store_mut(|stores| {
            for image in &images {
                if let Some(ImageState::Ready(payload)) = stores.remove_image(*image) {
                    released.push(payload.texture_id);
                }
            }
            for image in &indexed {
                if let Some(state) = stores.remove_indexed_image(*image) {
                    released.push(state.texture_id);
                }
            }
            stores.palette_variants_for_indexed_images(&indexed)
        });
        let variants: HashSet<PaletteVariant> = variants.into_iter().collect();
        for variant in &variants {
            if let Some(state) = self
                .owner
                .with_store_mut(|stores| stores.remove_palette_variant(*variant))
            {
                self.palette_rows.release(state.row);
            }
        }
        self.remove_items_using(&images, &variants);
        for image in &images {
            self.remove_sprite_sheets_using_image(*image);
        }
        if let Some(state) = self
            .owner
            .with_store_mut(|stores| stores.remove_atlas(atlas))
        {
            released.extend(state.color.page_texture_ids());
            released.extend(state.index.page_texture_ids());
        }
        for id in released {
            self.release_texture(id);
        }
        Ok(())
    }

    /// The payload of a full-color image added to `atlas`: packed when it
    /// fits a page, otherwise a texture of its own that belongs to the atlas.
    pub(crate) fn packed_image_payload(
        &mut self,
        atlas: Atlas,
        data: ImageData,
    ) -> Result<ImagePayload> {
        match self.packed_image_payload_within(atlas, data, None)? {
            AtlasAdmission::Created(payload) => Ok(payload),
            AtlasAdmission::Full(_) => unreachable!("an atlas with no limit takes every image"),
        }
    }

    /// `packed_image_payload` adding at most `most_new_bytes` to the atlas
    /// (anything when `None`); the data back when it would add more.
    fn packed_image_payload_within(
        &mut self,
        atlas: Atlas,
        data: ImageData,
        most_new_bytes: Option<u64>,
    ) -> Result<AtlasAdmission<ImagePayload, ImageData>> {
        let texture_id = allocate_texture_id()?;
        let (width, height) = data.dimensions();
        let caps = self.backend_caps;
        let uses = &self.gpu_uses;
        self.owner
            .with_store_mut(|stores| {
                let Some(state) = stores.atlas_mut(atlas) else {
                    // The atlas was destroyed while the image loaded; an image
                    // never outlives its atlas, so this only guards the race.
                    return Ok(AtlasAdmission::Created(ImagePayload::own(
                        texture_id, data, caps,
                    )));
                };
                if !state.color.accepts(width, height) {
                    // One byte per texel is the least it can take: without
                    // room for that, it is refused before its texels are read.
                    let least = u64::from(width) * u64::from(height);
                    if most_new_bytes.is_some_and(|most| least > most) {
                        return Ok(AtlasAdmission::Full(data));
                    }
                    // Made first, as only that tells whether the image is grey
                    // and takes one byte per texel. The clone shares the pixels.
                    let payload = ImagePayload::own(texture_id, data.clone(), caps);
                    let bytes = payload.own_texture_bytes();
                    if most_new_bytes.is_some_and(|most| bytes > most) {
                        return Ok(AtlasAdmission::Full(data));
                    }
                    state.standalone_bytes += bytes;
                    return Ok(AtlasAdmission::Created(payload));
                }
                let Some(slot) = state.color.insert_within(
                    width,
                    height,
                    data.pixels(),
                    most_new_bytes,
                    uses,
                )?
                else {
                    return Ok(AtlasAdmission::Full(data));
                };
                Ok(AtlasAdmission::Created(ImagePayload {
                    texture_id,
                    width,
                    height,
                    storage: ImageStorage::Packed { atlas, slot },
                    sampling: ImageSampling::of(&data),
                }))
            })
            .inspect(|_| self.pages_grew_in(atlas))
    }

    /// Adding an image to a page leaves the texels of the images already on
    /// it in place, so what was extracted from the page stays valid, unless
    /// the page grew: its height, and so every texture coordinate into it,
    /// changed. Rebuild the layers that drew from such pages.
    fn pages_grew_in(&mut self, atlas: Atlas) {
        let mut grown = Vec::new();
        self.owner.with_store_mut(|stores| {
            if let Some(state) = stores.atlas_mut(atlas) {
                state.color.take_grown_pages(&mut grown);
                state.index.take_grown_pages(&mut grown);
            }
        });
        for page in grown {
            self.dependency_changed(Dependency::Texture(page));
        }
    }

    /// What `atlas` takes in memory now, a few sums over its pages. The same
    /// bytes go to the GPU once its images are drawn.
    pub fn atlas_memory(&self, atlas: Atlas) -> Result<AtlasMemory> {
        self.ensure_atlas_live(atlas)?;
        Ok(self.owner.with_store(|stores| {
            let state = stores.atlas(atlas).expect("the atlas was checked above");
            AtlasMemory {
                page_bytes: state.color.page_bytes() + state.index.page_bytes(),
                cell_bytes: state.color.cell_bytes() + state.index.cell_bytes(),
                standalone_bytes: state.standalone_bytes,
                idle_free_bytes: state.color.idle_free_bytes(&self.gpu_uses)
                    + state.index.idle_free_bytes(&self.gpu_uses),
            }
        }))
    }

    /// Forget the bytes of an image of `atlas` that had a texture of its
    /// own, as it is unloaded.
    pub(crate) fn forget_standalone_bytes(&mut self, atlas: Atlas, bytes: u64) {
        self.owner.with_store_mut(|stores| {
            if let Some(state) = stores.atlas_mut(atlas) {
                state.standalone_bytes = state.standalone_bytes.saturating_sub(bytes);
            }
        });
    }

    pub(crate) fn ensure_atlas_live(&self, atlas: Atlas) -> Result<()> {
        self.ensure_resource_owner(atlas, HandleKind::Atlas, "Atlas")?;
        if self
            .owner
            .with_store(|stores| stores.atlas(atlas).is_none())
        {
            return Err(StaleHandle {
                kind: HandleKind::Atlas,
                id: atlas.debug_id(),
            }
            .into());
        }
        Ok(())
    }

    /// Drop every sprite and mesh drawing one of `images` (directly or
    /// through a sprite region) or one of `variants`, in one pass.
    fn remove_items_using(&mut self, images: &HashSet<Image>, variants: &HashSet<PaletteVariant>) {
        let owner = self.owner.clone();
        let region_image = |region| {
            owner.with_store(|stores| {
                stores
                    .sprite_region(region)
                    .and_then(|state| state.source_image)
            })
        };
        self.remove_items_where(
            |sprite| match sprite.source {
                SpriteSource::Image(image) => images.contains(&image),
                SpriteSource::SpriteRegion(region) => {
                    region_image(region).is_some_and(|image| images.contains(&image))
                }
                SpriteSource::PaletteVariant(variant) => variants.contains(&variant),
            },
            |mesh| match mesh.source {
                MeshSource::Image(image) => images.contains(&image),
                MeshSource::SpriteRegion(region) => {
                    region_image(region).is_some_and(|image| images.contains(&image))
                }
                MeshSource::PaletteVariant(variant) => variants.contains(&variant),
            },
            |_| false,
        );
    }
}
