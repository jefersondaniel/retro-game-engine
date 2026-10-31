//! Engine-managed atlas pages for small indexed images (ADR 0030).
//!
//! `Renderer::create_indexed_image` places every image no larger than
//! `ATLAS_MAX_IMAGE` on a side into a shared one-byte-per-texel page, so
//! sprites from many images share one texture and batch into few draws.
//! Larger images keep their own texture (and are tiled if they exceed the
//! maximum texture size, `tiles.rs`).
//!
//! Pages are shelf-packed: each image goes on the shelf whose height wastes
//! least, or opens a new shelf. Each image is surrounded by a one-texel gutter
//! that repeats its edge texels, so a sample that rounds just past the image's
//! edge reads the edge, as clamp-to-edge sampling of a texture of its own
//! would. Unloading an image frees its space only when its whole page empties;
//! reusing holes is deferred (backlog: Index Atlas Compaction).
//!
//! Adding an image changes the page, and the page's revision makes hosts
//! upload it again once in the next frame. Writes are copy-on-write, so a
//! snapshot a host still holds never changes.

use std::sync::Arc;

use glam::UVec2;

use crate::Result;

use super::primitives::IndexTextureSnapshot;
use super::texture_id::allocate_texture_id;
use super::AtlasRegionRect;

/// Largest width or height of an image placed in an atlas page.
pub(crate) const ATLAS_MAX_IMAGE: u32 = 512;
/// Side of an atlas page, unless the maximum texture size is smaller.
pub(crate) const ATLAS_PAGE_SIZE: u32 = 2048;
const GUTTER: u32 = 1;

#[derive(Debug)]
pub(crate) struct IndexAtlas {
    page_size: u32,
    /// `None` marks a page whose images were all unloaded; new pages reuse
    /// the slot.
    pages: Vec<Option<AtlasPage>>,
}

/// Where an image lies in the atlas: its page and its texels in the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AtlasSlot {
    pub(crate) page: u32,
    pub(crate) rect: AtlasRegionRect,
}

#[derive(Debug)]
struct AtlasPage {
    texture_id: u64,
    revision: u64,
    size: u32,
    pixels: Arc<[u8]>,
    shelves: Vec<Shelf>,
    /// Top of the space below the last shelf.
    next_shelf_y: u32,
    images: u32,
}

#[derive(Debug)]
struct Shelf {
    y: u32,
    height: u32,
    next_x: u32,
}

impl IndexAtlas {
    pub(crate) fn new(max_texture_size: UVec2) -> Self {
        Self {
            page_size: page_size(max_texture_size),
            pages: Vec::new(),
        }
    }

    /// New pages use the new size; existing pages keep theirs.
    pub(crate) fn set_max_texture_size(&mut self, max_texture_size: UVec2) {
        self.page_size = page_size(max_texture_size);
    }

    pub(crate) fn accepts(&self, width: u32, height: u32) -> bool {
        width <= ATLAS_MAX_IMAGE
            && height <= ATLAS_MAX_IMAGE
            && width + 2 * GUTTER <= self.page_size
            && height + 2 * GUTTER <= self.page_size
    }

    /// Copy `indices` (`width` x `height`, row-major) into a page.
    pub(crate) fn insert(&mut self, width: u32, height: u32, indices: &[u8]) -> Result<AtlasSlot> {
        anyhow::ensure!(
            self.accepts(width, height),
            "a {width}x{height} image does not fit an index atlas page"
        );
        anyhow::ensure!(
            indices.len() == width as usize * height as usize,
            "indexed image has {} indices, expected {}",
            indices.len(),
            width as usize * height as usize
        );
        let (cell_width, cell_height) = (width + 2 * GUTTER, height + 2 * GUTTER);
        let (page, x, y) = match self.find_space(cell_width, cell_height) {
            Some(space) => space,
            None => {
                let page = self.add_page()?;
                let space = self.pages[page as usize]
                    .as_mut()
                    .and_then(|state| state.open_shelf(cell_width, cell_height))
                    .ok_or_else(|| anyhow::anyhow!("an empty atlas page has no room"))?;
                (page, space.0, space.1)
            }
        };
        let state = self.pages[page as usize]
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("atlas page {page} is missing"))?;
        state.write(x, y, width, height, indices);
        state.images += 1;
        Ok(AtlasSlot {
            page,
            rect: AtlasRegionRect {
                x: x + GUTTER,
                y: y + GUTTER,
                width,
                height,
            },
        })
    }

    /// Forget one image of `slot`'s page, freeing the page when it empties.
    /// Returns the texture id of a freed page, whose derived copies (tiles)
    /// the caller drops.
    pub(crate) fn release(&mut self, slot: AtlasSlot) -> Option<u64> {
        let entry = self.pages.get_mut(slot.page as usize)?;
        let page = entry.as_mut()?;
        page.images = page.images.saturating_sub(1);
        if page.images > 0 {
            return None;
        }
        let texture_id = page.texture_id;
        *entry = None;
        Some(texture_id)
    }

    pub(crate) fn page_texture(&self, page: u32) -> Option<IndexTextureSnapshot> {
        let page = self.pages.get(page as usize)?.as_ref()?;
        Some(IndexTextureSnapshot {
            id: page.texture_id,
            revision: page.revision,
            width: page.size,
            height: page.size,
            indices: page.pixels.clone(),
        })
    }

    #[cfg(test)]
    pub(crate) fn page_count(&self) -> usize {
        self.pages.iter().flatten().count()
    }

    /// The best existing shelf for a cell, or a new shelf on some page.
    fn find_space(&mut self, width: u32, height: u32) -> Option<(u32, u32, u32)> {
        let mut best: Option<(u32, usize, u32)> = None;
        for (page_index, page) in self.pages.iter().enumerate() {
            // Pages made before a reset lowered the texture limit stop
            // taking images; they would only draw through tiles.
            let Some(page) = page.as_ref().filter(|page| page.size <= self.page_size) else {
                continue;
            };
            for (shelf_index, shelf) in page.shelves.iter().enumerate() {
                if shelf.height < height || page.size - shelf.next_x < width {
                    continue;
                }
                let waste = shelf.height - height;
                if best.is_none_or(|(_, _, best_waste)| waste < best_waste) {
                    best = Some((page_index as u32, shelf_index, waste));
                }
            }
        }
        // A shelf much taller than the cell wastes its page; prefer a new
        // shelf when one fits.
        let acceptable = best.filter(|&(_, _, waste)| waste <= height / 4);
        if let Some((page, shelf, _)) = acceptable {
            return Some(self.take_shelf_space(page, shelf, width));
        }
        let page_size = self.page_size;
        for (page_index, page) in self.pages.iter_mut().enumerate() {
            if let Some((x, y)) = page
                .as_mut()
                .filter(|page| page.size <= page_size)
                .and_then(|page| page.open_shelf(width, height))
            {
                return Some((page_index as u32, x, y));
            }
        }
        best.map(|(page, shelf, _)| self.take_shelf_space(page, shelf, width))
    }

    fn take_shelf_space(&mut self, page: u32, shelf: usize, width: u32) -> (u32, u32, u32) {
        let state = self.pages[page as usize]
            .as_mut()
            .expect("find_space only returns live pages");
        let shelf = &mut state.shelves[shelf];
        let x = shelf.next_x;
        shelf.next_x += width;
        (page, x, shelf.y)
    }

    fn add_page(&mut self) -> Result<u32> {
        let side = self.page_size as usize;
        let mut pixels = Vec::new();
        pixels.try_reserve_exact(side * side)?;
        pixels.resize(side * side, 0);
        let page = AtlasPage {
            texture_id: allocate_texture_id()?,
            revision: 0,
            size: self.page_size,
            pixels: Arc::from(pixels.into_boxed_slice()),
            shelves: Vec::new(),
            next_shelf_y: 0,
            images: 0,
        };
        match self.pages.iter().position(Option::is_none) {
            Some(free) => {
                self.pages[free] = Some(page);
                Ok(free as u32)
            }
            None => {
                self.pages.push(Some(page));
                Ok((self.pages.len() - 1) as u32)
            }
        }
    }
}

impl AtlasPage {
    /// Open a shelf for a cell below the existing ones, taking its space.
    fn open_shelf(&mut self, width: u32, height: u32) -> Option<(u32, u32)> {
        if self.size - self.next_shelf_y < height || self.size < width {
            return None;
        }
        let y = self.next_shelf_y;
        self.next_shelf_y += height;
        self.shelves.push(Shelf {
            y,
            height,
            next_x: width,
        });
        Some((0, y))
    }

    /// Write an image into the cell at (`x`, `y`) with its gutter.
    fn write(&mut self, x: u32, y: u32, width: u32, height: u32, indices: &[u8]) {
        let side = self.size as usize;
        let (x, y, width, height) = (x as usize, y as usize, width as usize, height as usize);
        if Arc::get_mut(&mut self.pixels).is_none() {
            // A host may still hold last frame's snapshot; copy only then.
            self.pixels = Arc::from(self.pixels.to_vec().into_boxed_slice());
        }
        let pixels = Arc::get_mut(&mut self.pixels).expect("pixels were just made unique");
        for row in 0..height {
            let source = &indices[row * width..(row + 1) * width];
            let start = (y + 1 + row) * side + x;
            pixels[start + 1..start + 1 + width].copy_from_slice(source);
            pixels[start] = source[0];
            pixels[start + 1 + width] = source[width - 1];
        }
        let cell = width + 2;
        pixels.copy_within((y + 1) * side + x..(y + 1) * side + x + cell, y * side + x);
        pixels.copy_within(
            (y + height) * side + x..(y + height) * side + x + cell,
            (y + height + 1) * side + x,
        );
        self.revision += 1;
    }
}

fn page_size(max_texture_size: UVec2) -> u32 {
    ATLAS_PAGE_SIZE
        .min(max_texture_size.x)
        .min(max_texture_size.y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::uvec2;

    fn atlas(side: u32) -> IndexAtlas {
        IndexAtlas::new(uvec2(side, side))
    }

    fn texel(atlas: &IndexAtlas, page: u32, x: u32, y: u32) -> u8 {
        let page = atlas.page_texture(page).unwrap();
        page.indices[(y * page.width + x) as usize]
    }

    #[test]
    fn images_keep_their_texels_inside_a_gutter_that_repeats_the_edges() {
        let mut atlas = atlas(16);
        let slot = atlas.insert(2, 2, &[1, 2, 3, 4]).unwrap();
        assert_eq!(slot.rect, AtlasRegionRect::new(1, 1, 2, 2).unwrap());
        let rows = (0..4)
            .map(|y| (0..4).map(|x| texel(&atlas, 0, x, y)).collect::<Vec<_>>())
            .collect::<Vec<_>>();
        assert_eq!(
            rows,
            [[1, 1, 2, 2], [1, 1, 2, 2], [3, 3, 4, 4], [3, 3, 4, 4]]
        );
    }

    #[test]
    fn similar_heights_share_a_shelf_and_full_pages_open_new_ones() {
        let mut atlas = atlas(16);
        let a = atlas.insert(4, 4, &[0; 16]).unwrap();
        let b = atlas.insert(4, 4, &[0; 16]).unwrap();
        assert_eq!((b.page, b.rect.y), (a.page, a.rect.y));
        assert_eq!(b.rect.x, a.rect.x + 6);
        // A much shorter image opens its own shelf below.
        let c = atlas.insert(2, 1, &[0; 2]).unwrap();
        assert_eq!(c.rect.y, 7);
        // 14 rows are not enough for another 6-row shelf after 6 + 3 rows.
        let d = atlas.insert(12, 12, &[0; 144]).unwrap();
        assert_eq!(d.page, 1);
        assert_eq!(atlas.page_count(), 2);
    }

    #[test]
    fn revisions_track_writes_and_held_snapshots_do_not_change() {
        let mut atlas = atlas(16);
        atlas.insert(1, 1, &[5]).unwrap();
        let before = atlas.page_texture(0).unwrap();
        atlas.insert(1, 1, &[6]).unwrap();
        let after = atlas.page_texture(0).unwrap();
        assert_eq!(after.revision, before.revision + 1);
        assert_eq!(after.id, before.id);
        assert!(!before.indices.contains(&6));
        assert!(after.indices.contains(&6));
    }

    #[test]
    fn pages_free_when_their_last_image_goes_and_their_slot_is_reused() {
        let mut atlas = atlas(16);
        let a = atlas.insert(12, 12, &[0; 144]).unwrap();
        let b = atlas.insert(12, 12, &[0; 144]).unwrap();
        let old_id = atlas.page_texture(0).unwrap().id;
        assert_eq!(atlas.release(a), Some(old_id));
        assert_eq!(atlas.page_count(), 1);
        assert!(atlas.page_texture(0).is_none());
        let c = atlas.insert(12, 12, &[0; 144]).unwrap();
        assert_eq!(c.page, 0);
        assert_ne!(atlas.page_texture(0).unwrap().id, old_id);
        atlas.release(b);
        atlas.release(c);
        assert_eq!(atlas.page_count(), 0);
    }

    #[test]
    fn pages_larger_than_a_lowered_limit_take_no_more_images() {
        let mut atlas = atlas(16);
        let a = atlas.insert(1, 1, &[1]).unwrap();
        atlas.set_max_texture_size(uvec2(8, 8));
        let b = atlas.insert(1, 1, &[2]).unwrap();
        assert_ne!(a.page, b.page);
        assert_eq!(atlas.page_texture(b.page).unwrap().width, 8);
        // The old page keeps drawing its images until they are unloaded.
        let new_page = atlas.page_texture(b.page).unwrap().id;
        assert_eq!(atlas.release(b), Some(new_page));
        assert_eq!(atlas.page_texture(a.page).unwrap().width, 16);
    }

    #[test]
    fn only_small_images_that_fit_a_page_are_accepted() {
        let atlas = IndexAtlas::new(uvec2(4096, 4096));
        assert!(atlas.accepts(512, 512));
        assert!(!atlas.accepts(513, 4));
        assert!(!IndexAtlas::new(uvec2(256, 256)).accepts(255, 2));
        assert_eq!(atlas.page_size, ATLAS_PAGE_SIZE);
    }
}
