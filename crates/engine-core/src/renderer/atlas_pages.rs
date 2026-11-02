//! The texture pages of one game-created `Atlas` (ADR 0043), for one texel
//! format: four bytes per texel for full-color images, one for indexed ones.
//!
//! An atlas keeps one `AtlasPages` per format, because a texture holds one
//! format and full-color and indexed images draw through different shaders.
//! Pages belong to their atlas: images of two atlases never share a texture,
//! so destroying an atlas frees all of its pages at once.
//!
//! A page is as wide as the page size from its first image on, and only as
//! tall as its shelves need: it starts at `MIN_PAGE_HEIGHT` rows and doubles
//! when a new shelf would not fit, up to a square page. An atlas holding a
//! few small pictures so takes a few hundred KiB instead of a whole page
//! (16 MiB for a 2048-pixel full-color page).
//!
//! Pages are shelf-packed: each image goes on the shelf whose height wastes
//! least, or opens a new shelf. Each image is surrounded by a one-texel gutter
//! that repeats its edge texels, so a sample that rounds just past the image's
//! edge reads the edge, as clamp-to-edge sampling of a texture of its own
//! would. Unloading one image frees its space only when its whole page
//! empties; reusing holes is deferred (backlog: Atlas Compaction).
//!
//! Adding an image bumps the page's revision and logs the image's cell in the
//! page's `TextureChanges`, so hosts holding the page upload only that cell
//! (ADR 0045). Writes are copy-on-write, so a snapshot a host still holds
//! never changes (hosts drop their snapshots after every render, so in
//! practice the page is not copied).

use std::sync::Arc;

use glam::UVec2;

use crate::Result;

use super::texture_id::allocate_texture_id;
use super::{SpriteRegionRect, TextureChanges};

/// Side of an atlas page, unless the maximum texture size is smaller.
pub(crate) const ATLAS_PAGE_SIZE: u32 = 2048;
/// Rows a new page starts with, unless its first shelf needs more.
const MIN_PAGE_HEIGHT: u32 = 64;
const GUTTER: u32 = 1;

#[derive(Debug)]
pub(crate) struct AtlasPages {
    bytes_per_texel: usize,
    page_size: u32,
    /// `None` marks a page whose images were all unloaded; new pages reuse
    /// the slot.
    pages: Vec<Option<AtlasPage>>,
    /// Texture ids of pages that grew since `take_grown_pages`. Growing
    /// changes a page's height, so what was extracted from it is stale.
    grown: Vec<u64>,
}

/// Where an image lies in an atlas: its page and its texels in the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AtlasSlot {
    pub(crate) page: u32,
    pub(crate) rect: SpriteRegionRect,
}

/// A page's texels as hosts upload them.
#[derive(Debug, Clone)]
pub(crate) struct PageTexture {
    pub(crate) id: u64,
    pub(crate) revision: u64,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) pixels: Arc<[u8]>,
    pub(crate) changes: TextureChanges,
}

#[derive(Debug)]
struct AtlasPage {
    texture_id: u64,
    revision: u64,
    /// The page size when the page was made; also the most it can grow to.
    size: u32,
    /// Rows the page has now (`MIN_PAGE_HEIGHT` up to `size`).
    height: u32,
    pixels: Arc<[u8]>,
    /// The cells written by revision, so hosts upload only new images
    /// (ADR 0045).
    changes: TextureChanges,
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

impl AtlasPages {
    pub(crate) fn new(bytes_per_texel: usize, max_texture_size: UVec2) -> Self {
        Self {
            bytes_per_texel,
            page_size: page_size(max_texture_size),
            pages: Vec::new(),
            grown: Vec::new(),
        }
    }

    /// New pages use the new size; existing pages keep theirs.
    pub(crate) fn set_max_texture_size(&mut self, max_texture_size: UVec2) {
        self.page_size = page_size(max_texture_size);
    }

    /// Whether an image fits a page with its gutter. Larger images get a
    /// texture of their own that still belongs to the atlas.
    pub(crate) fn accepts(&self, width: u32, height: u32) -> bool {
        width + 2 * GUTTER <= self.page_size && height + 2 * GUTTER <= self.page_size
    }

    /// Copy `texels` (`width` x `height`, row-major) into a page.
    pub(crate) fn insert(&mut self, width: u32, height: u32, texels: &[u8]) -> Result<AtlasSlot> {
        anyhow::ensure!(
            self.accepts(width, height),
            "a {width}x{height} image does not fit an atlas page"
        );
        anyhow::ensure!(width > 0 && height > 0, "an atlas image must not be empty");
        let expected = width as usize * height as usize * self.bytes_per_texel;
        anyhow::ensure!(
            texels.len() == expected,
            "atlas image has {} bytes, expected {expected}",
            texels.len(),
        );
        let (cell_width, cell_height) = (width + 2 * GUTTER, height + 2 * GUTTER);
        let bytes_per_texel = self.bytes_per_texel;
        let (page, x, y) = match self.find_space(cell_width, cell_height)? {
            Some(space) => space,
            None => {
                let page = self.add_page(cell_height)?;
                let space = self.pages[page as usize]
                    .as_mut()
                    .map(|state| state.open_shelf(bytes_per_texel, cell_width, cell_height))
                    .transpose()?
                    .flatten()
                    .ok_or_else(|| anyhow::anyhow!("an empty atlas page has no room"))?;
                (page, space.0, space.1)
            }
        };
        let state = self.pages[page as usize]
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("atlas page {page} is missing"))?;
        state.write(bytes_per_texel, x, y, width, height, texels);
        state.images += 1;
        Ok(AtlasSlot {
            page,
            rect: SpriteRegionRect {
                x: x + GUTTER,
                y: y + GUTTER,
                width,
                height,
            },
        })
    }

    /// Forget one image of `slot`'s page, freeing the page when it empties.
    /// Returns the texture id of a freed page, whose GPU texture and derived
    /// copies (tiles) the caller releases.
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

    pub(crate) fn page_texture(&self, page: u32) -> Option<PageTexture> {
        let page = self.pages.get(page as usize)?.as_ref()?;
        Some(PageTexture {
            id: page.texture_id,
            revision: page.revision,
            width: page.size,
            height: page.height,
            pixels: page.pixels.clone(),
            changes: page.changes.clone(),
        })
    }

    /// Texture ids of every live page, which the caller releases when the
    /// atlas is destroyed.
    pub(crate) fn page_texture_ids(&self) -> impl Iterator<Item = u64> + '_ {
        self.pages.iter().flatten().map(|page| page.texture_id)
    }

    /// Copy one image's texels out of its page.
    pub(crate) fn copy_out(&self, slot: AtlasSlot) -> Option<Vec<u8>> {
        let page = self.pages.get(slot.page as usize)?.as_ref()?;
        let row = slot.rect.width as usize * self.bytes_per_texel;
        let stride = page.size as usize * self.bytes_per_texel;
        let mut texels = Vec::with_capacity(row * slot.rect.height as usize);
        for y in slot.rect.y..slot.rect.y + slot.rect.height {
            let start = y as usize * stride + slot.rect.x as usize * self.bytes_per_texel;
            texels.extend_from_slice(&page.pixels[start..start + row]);
        }
        Some(texels)
    }

    /// Move the texture ids of pages that grew since the last call into
    /// `into`.
    pub(crate) fn take_grown_pages(&mut self, into: &mut Vec<u64>) {
        into.append(&mut self.grown);
    }

    #[cfg(test)]
    pub(crate) fn page_count(&self) -> usize {
        self.pages.iter().flatten().count()
    }

    /// The best existing shelf for a cell, or a new shelf on some page.
    fn find_space(&mut self, width: u32, height: u32) -> Result<Option<(u32, u32, u32)>> {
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
            return Ok(Some(self.take_shelf_space(page, shelf, width)));
        }
        let page_size = self.page_size;
        let bytes_per_texel = self.bytes_per_texel;
        for (page_index, page) in self.pages.iter_mut().enumerate() {
            let Some(page) = page.as_mut().filter(|page| page.size <= page_size) else {
                continue;
            };
            let rows = page.height;
            if let Some((x, y)) = page.open_shelf(bytes_per_texel, width, height)? {
                if page.height != rows {
                    self.grown.push(page.texture_id);
                }
                return Ok(Some((page_index as u32, x, y)));
            }
        }
        Ok(best.map(|(page, shelf, _)| self.take_shelf_space(page, shelf, width)))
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

    /// A new page tall enough for a first shelf of `first_height` rows.
    fn add_page(&mut self, first_height: u32) -> Result<u32> {
        let height = grown_height(MIN_PAGE_HEIGHT, first_height, self.page_size);
        let bytes = self.page_size as usize * height as usize * self.bytes_per_texel;
        let mut pixels = Vec::new();
        pixels.try_reserve_exact(bytes)?;
        pixels.resize(bytes, 0);
        let page = AtlasPage {
            texture_id: allocate_texture_id()?,
            revision: 0,
            size: self.page_size,
            height,
            pixels: Arc::from(pixels.into_boxed_slice()),
            changes: TextureChanges::none(),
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
    /// Open a shelf for a cell below the existing ones, taking its space and
    /// growing the page when the shelf needs more rows.
    fn open_shelf(&mut self, texel: usize, width: u32, height: u32) -> Result<Option<(u32, u32)>> {
        if self.size - self.next_shelf_y < height || self.size < width {
            return Ok(None);
        }
        let needed = self.next_shelf_y + height;
        if needed > self.height {
            self.grow(texel, grown_height(self.height, needed, self.size))?;
        }
        let y = self.next_shelf_y;
        self.next_shelf_y += height;
        self.shelves.push(Shelf {
            y,
            height,
            next_x: width,
        });
        Ok(Some((0, y)))
    }

    /// Add zeroed rows at the bottom. Rows are whole, so the texels already
    /// written keep their offsets.
    fn grow(&mut self, texel: usize, height: u32) -> Result<()> {
        let bytes = self.size as usize * height as usize * texel;
        let mut pixels = Vec::new();
        pixels.try_reserve_exact(bytes)?;
        pixels.extend_from_slice(&self.pixels);
        pixels.resize(bytes, 0);
        self.pixels = Arc::from(pixels.into_boxed_slice());
        self.height = height;
        self.revision += 1;
        Ok(())
    }

    /// Write an image into the cell at (`x`, `y`) with its gutter.
    fn write(&mut self, texel: usize, x: u32, y: u32, width: u32, height: u32, texels: &[u8]) {
        let stride = self.size as usize * texel;
        let (x, y, width, height) = (x as usize, y as usize, width as usize, height as usize);
        if Arc::get_mut(&mut self.pixels).is_none() {
            // A host may still hold last frame's snapshot; copy only then.
            self.pixels = Arc::from(self.pixels.to_vec().into_boxed_slice());
        }
        let pixels = Arc::get_mut(&mut self.pixels).expect("pixels were just made unique");
        let row = width * texel;
        for line in 0..height {
            let source = &texels[line * row..(line + 1) * row];
            let start = (y + 1 + line) * stride + x * texel;
            pixels[start + texel..start + texel + row].copy_from_slice(source);
            pixels[start..start + texel].copy_from_slice(&source[..texel]);
            pixels[start + texel + row..start + 2 * texel + row]
                .copy_from_slice(&source[row - texel..]);
        }
        let cell = (width + 2) * texel;
        let left = x * texel;
        pixels.copy_within(
            (y + 1) * stride + left..(y + 1) * stride + left + cell,
            y * stride + left,
        );
        pixels.copy_within(
            (y + height) * stride + left..(y + height) * stride + left + cell,
            (y + height + 1) * stride + left,
        );
        self.revision += 1;
        self.changes.record(
            self.revision,
            SpriteRegionRect {
                x: x as u32,
                y: y as u32,
                width: width as u32 + 2,
                height: height as u32 + 2,
            },
        );
    }
}

/// `current` doubled until it holds `needed` rows, at most `max`.
fn grown_height(current: u32, needed: u32, max: u32) -> u32 {
    let mut height = current.max(1);
    while height < needed {
        height = height.saturating_mul(2);
    }
    height.min(max)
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

    fn pages(side: u32) -> AtlasPages {
        AtlasPages::new(1, uvec2(side, side))
    }

    fn texel(pages: &AtlasPages, page: u32, x: u32, y: u32) -> u8 {
        let page = pages.page_texture(page).unwrap();
        page.pixels[(y * page.width + x) as usize]
    }

    #[test]
    fn images_keep_their_texels_inside_a_gutter_that_repeats_the_edges() {
        let mut pages = pages(16);
        let slot = pages.insert(2, 2, &[1, 2, 3, 4]).unwrap();
        assert_eq!(slot.rect, SpriteRegionRect::new(1, 1, 2, 2).unwrap());
        let rows = (0..4)
            .map(|y| (0..4).map(|x| texel(&pages, 0, x, y)).collect::<Vec<_>>())
            .collect::<Vec<_>>();
        assert_eq!(
            rows,
            [[1, 1, 2, 2], [1, 1, 2, 2], [3, 3, 4, 4], [3, 3, 4, 4]]
        );
        assert_eq!(pages.copy_out(slot).unwrap(), [1, 2, 3, 4]);
    }

    #[test]
    fn full_color_gutters_repeat_whole_texels() {
        let mut pages = AtlasPages::new(4, uvec2(8, 8));
        let red = [255, 0, 0, 255];
        let blue = [0, 0, 255, 255];
        let slot = pages.insert(2, 1, &[red, blue].concat()).unwrap();
        let page = pages.page_texture(slot.page).unwrap();
        let at = |x: usize, y: usize| &page.pixels[(y * 8 + x) * 4..(y * 8 + x) * 4 + 4];
        for y in 0..3 {
            assert_eq!(at(0, y), red);
            assert_eq!(at(1, y), red);
            assert_eq!(at(2, y), blue);
            assert_eq!(at(3, y), blue);
        }
        assert_eq!(pages.copy_out(slot).unwrap(), [red, blue].concat());
    }

    #[test]
    fn similar_heights_share_a_shelf_and_full_pages_open_new_ones() {
        let mut pages = pages(16);
        let a = pages.insert(4, 4, &[0; 16]).unwrap();
        let b = pages.insert(4, 4, &[0; 16]).unwrap();
        assert_eq!((b.page, b.rect.y), (a.page, a.rect.y));
        assert_eq!(b.rect.x, a.rect.x + 6);
        // A much shorter image opens its own shelf below.
        let c = pages.insert(2, 1, &[0; 2]).unwrap();
        assert_eq!(c.rect.y, 7);
        // 14 rows are not enough for another 6-row shelf after 6 + 3 rows.
        let d = pages.insert(12, 12, &[0; 144]).unwrap();
        assert_eq!(d.page, 1);
        assert_eq!(pages.page_count(), 2);
    }

    #[test]
    fn revisions_track_writes_and_held_snapshots_do_not_change() {
        let mut pages = pages(16);
        pages.insert(1, 1, &[5]).unwrap();
        let before = pages.page_texture(0).unwrap();
        pages.insert(1, 1, &[6]).unwrap();
        let after = pages.page_texture(0).unwrap();
        assert_eq!(after.revision, before.revision + 1);
        assert_eq!(after.id, before.id);
        assert!(!before.pixels.contains(&6));
        assert!(after.pixels.contains(&6));
    }

    #[test]
    fn each_insert_logs_its_cell_with_the_gutter() {
        let mut pages = pages(64);
        pages.insert(4, 4, &[0; 16]).unwrap();
        let first = pages.page_texture(0).unwrap();
        let slot = pages.insert(3, 2, &[0; 6]).unwrap();
        let page = pages.page_texture(0).unwrap();
        let regions: Vec<_> = page.changes.since(first.revision).unwrap().collect();
        let cell = SpriteRegionRect {
            x: slot.rect.x - 1,
            y: slot.rect.y - 1,
            width: 5,
            height: 4,
        };
        assert_eq!(regions, [cell]);
    }

    #[test]
    fn writes_after_snapshots_are_dropped_do_not_copy_the_page() {
        let mut pages = pages(64);
        pages.insert(4, 4, &[0; 16]).unwrap();
        let before = Arc::as_ptr(&pages.page_texture(0).unwrap().pixels);
        pages.insert(4, 4, &[1; 16]).unwrap();
        assert_eq!(Arc::as_ptr(&pages.page_texture(0).unwrap().pixels), before);
    }

    #[test]
    fn pages_free_when_their_last_image_goes_and_their_slot_is_reused() {
        let mut pages = pages(16);
        let a = pages.insert(12, 12, &[0; 144]).unwrap();
        let b = pages.insert(12, 12, &[0; 144]).unwrap();
        let old_id = pages.page_texture(0).unwrap().id;
        assert_eq!(pages.release(a), Some(old_id));
        assert_eq!(pages.page_count(), 1);
        assert!(pages.page_texture(0).is_none());
        let c = pages.insert(12, 12, &[0; 144]).unwrap();
        assert_eq!(c.page, 0);
        assert_ne!(pages.page_texture(0).unwrap().id, old_id);
        pages.release(b);
        pages.release(c);
        assert_eq!(pages.page_count(), 0);
    }

    #[test]
    fn pages_larger_than_a_lowered_limit_take_no_more_images() {
        let mut pages = pages(16);
        let a = pages.insert(1, 1, &[1]).unwrap();
        pages.set_max_texture_size(uvec2(8, 8));
        let b = pages.insert(1, 1, &[2]).unwrap();
        assert_ne!(a.page, b.page);
        assert_eq!(pages.page_texture(b.page).unwrap().width, 8);
        // The old page keeps drawing its images until they are unloaded.
        let new_page = pages.page_texture(b.page).unwrap().id;
        assert_eq!(pages.release(b), Some(new_page));
        assert_eq!(pages.page_texture(a.page).unwrap().width, 16);
    }

    #[test]
    fn pages_start_short_and_grow_keeping_their_texels() {
        let mut atlas = pages(256);
        let first = atlas.insert(2, 2, &[7; 4]).unwrap();
        let page = atlas.page_texture(0).unwrap();
        assert_eq!((page.width, page.height), (256, MIN_PAGE_HEIGHT));
        // Each wide image takes a 62-row shelf of its own: below the first
        // 4-row shelf, the second shelf ends at row 128 and the third at 190.
        atlas.insert(200, 60, &[1; 12_000]).unwrap();
        assert_eq!(atlas.page_texture(0).unwrap().height, 128);
        atlas.insert(200, 60, &[2; 12_000]).unwrap();
        assert_eq!(atlas.page_texture(0).unwrap().height, 128);
        atlas.insert(200, 60, &[3; 12_000]).unwrap();
        let grown = atlas.page_texture(0).unwrap();
        assert_eq!(grown.height, 256);
        assert!(grown.revision > page.revision);
        assert_eq!(grown.pixels.len(), 256 * 256);
        assert_eq!(atlas.copy_out(first).unwrap(), [7; 4]);
        // A first image taller than the minimum starts a taller page.
        let mut tall = pages(256);
        tall.insert(1, 100, &[0; 100]).unwrap();
        assert_eq!(tall.page_texture(0).unwrap().height, 128);
    }

    #[test]
    fn any_image_whose_cell_fits_a_page_is_accepted() {
        let pages = AtlasPages::new(1, uvec2(4096, 4096));
        assert!(pages.accepts(2046, 2046));
        assert!(!pages.accepts(2047, 4));
        assert!(!AtlasPages::new(1, uvec2(256, 256)).accepts(255, 2));
        assert_eq!(pages.page_size, ATLAS_PAGE_SIZE);
    }
}
