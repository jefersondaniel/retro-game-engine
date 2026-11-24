//! Adding an image to an atlas only within a number of bytes, and what each
//! page of an atlas holds (ADR 0070).
//!
//! A game that keeps a cache of pictures in an atlas under a budget asks
//! `try_create_image_in` or `try_create_indexed_image_in` to add one only
//! where the atlas then takes at most the bytes it allows. When it would take
//! more, nothing changes and the data comes back, so the game can free a
//! picture nothing draws and try again without decoding it twice. Freeing one
//! picture frees its cell, but a page's rows go only with its last picture, so
//! `atlas_pages` and the page of each image tell the game which pictures to
//! free to empty a page.

use super::atlas_pages::AtlasSlot;
use super::indexed::IndexStorage;
use super::{Atlas, IndexedImage, IndexedImageData, IndexedImageView, Renderer};
use crate::resources::{ImageState, ImageStorage};
use crate::{Image, ImageData, Result};

/// What adding an image within a number of bytes did.
#[must_use]
#[derive(Debug)]
pub enum AtlasAdmission<T, D> {
    /// The image is in the atlas.
    Created(
        /// Its handle.
        T,
    ),
    /// The atlas would have taken more than the bytes allowed. Nothing
    /// changed: no page grew or opened and no texel was written. The data
    /// comes back, to add later or with no limit.
    Full(
        /// The image's data, as it was given.
        D,
    ),
}

/// One page of an atlas: different from every other page any atlas has had,
/// so a page freed and another made in its place never compare equal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AtlasPageId(u64);

/// What one page of an atlas takes and holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AtlasPageMemory {
    /// Which page.
    pub page: AtlasPageId,
    /// Bytes of its rows, free cells too: what freeing all its images gives
    /// back.
    pub page_bytes: u64,
    /// Bytes of the cells its images take, gutters and shelf rounding
    /// included.
    pub cell_bytes: u64,
    /// How many images it holds.
    pub images: u32,
}

impl Renderer {
    /// Add a full-color image to `atlas` as `create_image_in` does, unless
    /// the atlas would then take more than `most_total_bytes`
    /// (`AtlasMemory::total_bytes`): its pages and its images too large for
    /// a page, full-color and indexed together. A place on a page no page
    /// has to grow for costs nothing. When the image would go over, nothing
    /// changes and its data comes back in `AtlasAdmission::Full`. An atlas
    /// already over the limit takes only images that add nothing.
    pub fn try_create_image_in(
        &mut self,
        atlas: Atlas,
        data: ImageData,
        most_total_bytes: u64,
    ) -> Result<AtlasAdmission<Image, ImageData>> {
        let room = self.atlas_room(atlas, most_total_bytes)?;
        self.image_in_within(atlas, data, Some(room))
    }

    /// Add an indexed image to `atlas` as `create_indexed_image_in` does,
    /// within `most_total_bytes` as `try_create_image_in` is.
    pub fn try_create_indexed_image_in(
        &mut self,
        atlas: Atlas,
        data: IndexedImageData,
        most_total_bytes: u64,
    ) -> Result<AtlasAdmission<IndexedImage, IndexedImageData>> {
        let room = self.atlas_room(atlas, most_total_bytes)?;
        Ok(
            match self.indexed_image_in_within(atlas, data.view(), Some(room))? {
                Some(image) => AtlasAdmission::Created(image),
                None => AtlasAdmission::Full(data),
            },
        )
    }

    /// `try_create_indexed_image_in` from indices the caller keeps, as
    /// `create_indexed_image_in_from_view` takes them. On `Full` the view
    /// comes back, and nothing was copied.
    pub fn try_create_indexed_image_in_from_view<'a>(
        &mut self,
        atlas: Atlas,
        image: IndexedImageView<'a>,
        most_total_bytes: u64,
    ) -> Result<AtlasAdmission<IndexedImage, IndexedImageView<'a>>> {
        let room = self.atlas_room(atlas, most_total_bytes)?;
        Ok(
            match self.indexed_image_in_within(atlas, image, Some(room))? {
                Some(created) => AtlasAdmission::Created(created),
                None => AtlasAdmission::Full(image),
            },
        )
    }

    /// The page of `atlas` a full-color image lies on. `None` for an image
    /// not on a page: loading, too large for one (a texture of its own), not
    /// in an atlas, or unloaded. An image stays on its page while it lives.
    pub fn image_atlas_page(&self, image: Image) -> Option<AtlasPageId> {
        self.owner.with_store(|stores| {
            let Some(ImageState::Ready(payload)) = stores.image(image) else {
                return None;
            };
            let ImageStorage::Packed { atlas, slot } = payload.storage else {
                return None;
            };
            page_id(stores.atlas(atlas)?.color.page_texture_id(slot))
        })
    }

    /// The page of its atlas an indexed image lies on, as
    /// `image_atlas_page`.
    pub fn indexed_image_atlas_page(&self, image: IndexedImage) -> Option<AtlasPageId> {
        self.owner.with_store(|stores| {
            let state = stores.indexed_image(image)?;
            let (IndexStorage::Packed(slot), Some(atlas)) = (&state.storage, state.atlas) else {
                return None;
            };
            let slot: AtlasSlot = *slot;
            page_id(stores.atlas(atlas)?.index.page_texture_id(slot))
        })
    }

    /// What each page of `atlas` takes and holds, full-color pages first,
    /// into `into`, emptied first. Pages are listed in no particular order.
    pub fn atlas_pages(&self, atlas: Atlas, into: &mut Vec<AtlasPageMemory>) -> Result<()> {
        self.ensure_atlas_live(atlas)?;
        into.clear();
        self.owner.with_store(|stores| {
            let state = stores.atlas(atlas).expect("the atlas was checked above");
            let pages = state.color.page_memory().chain(state.index.page_memory());
            into.extend(
                pages.map(|(id, page_bytes, cell_bytes, images)| AtlasPageMemory {
                    page: AtlasPageId(id),
                    page_bytes,
                    cell_bytes,
                    images,
                }),
            );
        });
        Ok(())
    }

    /// The bytes `atlas` may still add within `most_total_bytes`.
    fn atlas_room(&self, atlas: Atlas, most_total_bytes: u64) -> Result<u64> {
        let total = self.atlas_memory(atlas)?.total_bytes();
        Ok(most_total_bytes.saturating_sub(total))
    }
}

fn page_id(texture_id: Option<u64>) -> Option<AtlasPageId> {
    texture_id.map(AtlasPageId)
}
