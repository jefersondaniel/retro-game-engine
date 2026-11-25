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
//! Pages are shelf-packed by `etagere`'s `AtlasAllocator` (ADR 0068), the
//! allocator WebRender packs its texture cache with. Each image takes a cell
//! on the shelf that fits it best, and unloading it gives the cell back:
//! neighbouring free cells merge, and so do empty shelves, so a game that
//! unloads images during play reuses the space instead of growing pages. A
//! page whose last image goes is freed whole. Each image is surrounded by a
//! one-texel gutter that repeats its edge texels, so a sample that rounds
//! just past the image's edge reads the edge, as clamp-to-edge sampling of a
//! texture of its own would.
//!
//! The allocator spans a whole square page, but takes shelves from the top
//! down, so the texels only need the rows down to the lowest cell in use. A
//! page grows to those rows when a cell first needs them. Each page offers
//! the cell its allocator picks, and the image goes on the first page whose
//! pick needs no new rows, else on the first that can grow to it. The
//! allocator picks a shelf of about the image's height over a much taller
//! one, so a short image can open a shelf below a page's rows rather than
//! take a tall shelf's spare height, as the shelf packer before it did; a
//! page grows at most five times, from 64 rows to 2048. A reused cell writes
//! its image and gutter whole; what a freed cell held is left as it was,
//! since nothing samples it.
//!
//! An image goes only on a page the GPU isn't reading (ADR 0071): writing
//! into a page a submitted frame still samples makes tile-based GPUs copy the
//! whole page. When every page with room is busy, a new page opens, unless
//! `MOST_BUSY_PAGES_WITH_ROOM` busy pages could already take the image: then
//! it goes on the smallest of them, and the copy is counted. An insert within
//! a byte limit never does that: it opens a page within the limit or adds
//! nothing, so its caller can free a page instead. That bounds the
//! space busy pages leave unused, on hosts whose GPU never reports a finished
//! frame too.
//!
//! The allocator numbers its cells and shelves in 16 bits. A page takes at
//! most `MOST_IMAGES_PER_PAGE` images, so those numbers never run out.
//!
//! `insert_within` places an image only where the rows and pages it adds take
//! at most a given number of bytes, so a game can keep an atlas within a
//! budget (ADR 0070). It first looks for a cell no page has to grow for, as
//! `insert` does; when none is within the bytes, nothing changes: no cell is
//! kept, no page grows or opens, and no texel is written.
//!
//! Adding an image bumps the page's revision and logs the image's cell in the
//! page's `TextureChanges`, so hosts holding the page upload only that cell
//! (ADR 0045). Writes are copy-on-write, so a snapshot a host still holds
//! never changes (hosts drop their snapshots after every render, so in
//! practice the page is not copied).

use std::sync::Arc;

use etagere::{AllocId, AtlasAllocator};
use glam::UVec2;

use crate::Result;

use super::gpu_uses::GpuUses;
use super::texture_id::allocate_texture_id;
use super::{SpriteRegionRect, TextureChanges};

/// Side of an atlas page, unless the atlas asks for another
/// (`AtlasConfig::page_size`) or the maximum texture size is smaller.
pub(crate) const ATLAS_PAGE_SIZE: u32 = 2048;
/// Rows a new page starts with, unless its first shelf needs more.
const MIN_PAGE_HEIGHT: u32 = 64;
const GUTTER: u32 = 1;
/// Images one page takes. Its allocator keeps a cell for each image, at most
/// one free cell between two, and shelves at least 8 rows tall, so a 2048-row
/// page holds at most `2 * 32_000 + 256` entries: under the 65,535 its 16-bit
/// numbers reach.
const MOST_IMAGES_PER_PAGE: u32 = 32_000;

/// Busy pages that may have room for an image before it goes on one of them
/// instead of a new page. Each of them leaves its free cells unused while the
/// GPU reads it, so this bounds what waiting for idle pages wastes.
const MOST_BUSY_PAGES_WITH_ROOM: usize = 4;

#[derive(Debug)]
pub(crate) struct AtlasPages {
    bytes_per_texel: usize,
    /// The side the atlas asked for, and the side new pages have: that,
    /// unless the maximum texture size is smaller.
    requested_page_size: u32,
    page_size: u32,
    /// `None` marks a page whose images were all unloaded; new pages reuse
    /// the slot.
    pages: Vec<Option<AtlasPage>>,
    /// Texture ids of pages that grew since `take_grown_pages`. Growing
    /// changes a page's height, so what was extracted from it is stale.
    grown: Vec<u64>,
}

/// Where an image lies in an atlas: its page, its texels in the page, and
/// the cell its page's allocator gave it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AtlasSlot {
    pub(crate) page: u32,
    pub(crate) rect: SpriteRegionRect,
    allocation: AllocId,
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
    /// The cells of the whole square page, in use and free.
    allocator: AtlasAllocator,
    images: u32,
}

impl std::fmt::Debug for AtlasPage {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AtlasPage")
            .field("texture_id", &self.texture_id)
            .field("revision", &self.revision)
            .field("size", &self.size)
            .field("height", &self.height)
            .field("images", &self.images)
            .field("allocated_space", &self.allocator.allocated_space())
            .finish_non_exhaustive()
    }
}

/// A cell a page's allocator gave, at (`x`, `y`) in the page.
struct Cell {
    page: u32,
    allocation: AllocId,
    x: u32,
    y: u32,
}

impl AtlasPages {
    #[cfg(test)]
    pub(crate) fn new(bytes_per_texel: usize, max_texture_size: UVec2) -> Self {
        Self::with_page_size(bytes_per_texel, ATLAS_PAGE_SIZE, max_texture_size)
    }

    /// Pages `requested_page_size` texels on a side, or the maximum texture
    /// size when smaller.
    pub(crate) fn with_page_size(
        bytes_per_texel: usize,
        requested_page_size: u32,
        max_texture_size: UVec2,
    ) -> Self {
        Self {
            bytes_per_texel,
            requested_page_size,
            page_size: page_size(requested_page_size, max_texture_size),
            pages: Vec::new(),
            grown: Vec::new(),
        }
    }

    /// New pages use the new size; existing pages keep theirs.
    pub(crate) fn set_max_texture_size(&mut self, max_texture_size: UVec2) {
        self.page_size = page_size(self.requested_page_size, max_texture_size);
    }

    /// Whether an image fits a page with its gutter. Larger images get a
    /// texture of their own that still belongs to the atlas.
    pub(crate) fn accepts(&self, width: u32, height: u32) -> bool {
        width + 2 * GUTTER <= self.page_size && height + 2 * GUTTER <= self.page_size
    }

    /// Copy `texels` (`width` x `height`, row-major) into a page.
    #[cfg(test)]
    pub(crate) fn insert(&mut self, width: u32, height: u32, texels: &[u8]) -> Result<AtlasSlot> {
        self.insert_within(width, height, texels, None, &GpuUses::default())?
            .ok_or_else(|| anyhow::anyhow!("an empty atlas page has no room"))
    }

    /// As `insert`, where the rows and pages the image adds take at most
    /// `most_new_bytes`, or anything when `None`, on a page `uses` doesn't
    /// say is busy where it can. `None` back when no place is within them,
    /// and then nothing has changed.
    pub(crate) fn insert_within(
        &mut self,
        width: u32,
        height: u32,
        texels: &[u8],
        most_new_bytes: Option<u64>,
        uses: &GpuUses,
    ) -> Result<Option<AtlasSlot>> {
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
        // Counted even when a limit refuses the image: its admission
        // depended on which pages are busy too.
        uses.count_placement();
        let (cell_width, cell_height) = (width + 2 * GUTTER, height + 2 * GUTTER);
        let bytes_per_texel = self.bytes_per_texel;
        let cell = match self.find_cell(cell_width, cell_height, most_new_bytes, uses)? {
            Some(cell) => cell,
            None => {
                if most_new_bytes.is_some_and(|most| self.new_page_bytes(cell_height) > most) {
                    return Ok(None);
                }
                // Under a limit a new page is the safe place, or the caller frees
                // one and tries again: only unlimited inserts fall back to busy pages.
                let busy = match most_new_bytes {
                    None => self.find_busy_cell(cell_width, cell_height, uses)?,
                    Some(_) => None,
                };
                match busy {
                    Some(cell) => {
                        uses.count_busy_write();
                        cell
                    }
                    None => {
                        let page = self.add_page(cell_height)?;
                        self.allocate_in(page, cell_width, cell_height, None)?
                            .ok_or_else(|| anyhow::anyhow!("an empty atlas page has no room"))?
                    }
                }
            }
        };
        let state = self.pages[cell.page as usize]
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("atlas page {} is missing", cell.page))?;
        state.write(bytes_per_texel, cell.x, cell.y, width, height, texels);
        state.images += 1;
        Ok(Some(AtlasSlot {
            page: cell.page,
            rect: SpriteRegionRect {
                x: cell.x + GUTTER,
                y: cell.y + GUTTER,
                width,
                height,
            },
            allocation: cell.allocation,
        }))
    }

    /// Forget one image of `slot`'s page, freeing the page when it empties.
    /// Returns the texture id of a freed page, whose GPU texture and derived
    /// copies (tiles) the caller releases.
    pub(crate) fn release(&mut self, slot: AtlasSlot) -> Option<u64> {
        let entry = self.pages.get_mut(slot.page as usize)?;
        let page = entry.as_mut()?;
        page.allocator.deallocate(slot.allocation);
        page.images = page.images.saturating_sub(1);
        if page.images > 0 {
            return None;
        }
        let texture_id = page.texture_id;
        *entry = None;
        Some(texture_id)
    }

    /// The id and revision `page_texture` would give, without cloning its
    /// pixels.
    pub(crate) fn page_identity(&self, page: u32) -> Option<(u64, u64)> {
        let page = self.pages.get(page as usize)?.as_ref()?;
        Some((page.texture_id, page.revision))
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

    /// Bytes the pages' texels take, every row a page has whether its cells
    /// are in use or not: what the atlas costs in memory, and in GPU memory
    /// once uploaded.
    pub(crate) fn page_bytes(&self) -> u64 {
        self.pages
            .iter()
            .flatten()
            .map(|page| u64::from(page.size) * u64::from(page.height) * self.bytes_per_texel as u64)
            .sum()
    }

    /// Bytes of the cells images take, their gutters and the rounding of
    /// shelf heights included.
    pub(crate) fn cell_bytes(&self) -> u64 {
        self.pages
            .iter()
            .flatten()
            .map(|page| {
                page.allocator.allocated_space().max(0) as u64 * self.bytes_per_texel as u64
            })
            .sum()
    }

    /// The free bytes in the rows of the pages `uses` doesn't say are busy.
    pub(crate) fn idle_free_bytes(&self, uses: &GpuUses) -> u64 {
        self.pages
            .iter()
            .flatten()
            .filter(|page| !uses.is_busy(page.texture_id))
            .map(|page| {
                let cells = page.allocator.allocated_space().max(0) as u64;
                let texels = u64::from(page.size) * u64::from(page.height);
                texels.saturating_sub(cells) * self.bytes_per_texel as u64
            })
            .sum()
    }

    /// The texture id of `slot`'s page, which no other page ever has: what
    /// tells the page apart.
    pub(crate) fn page_texture_id(&self, slot: AtlasSlot) -> Option<u64> {
        Some(self.pages.get(slot.page as usize)?.as_ref()?.texture_id)
    }

    /// What each live page takes, by its texture id: its rows, its cells,
    /// and how many images it holds.
    pub(crate) fn page_memory(&self) -> impl Iterator<Item = (u64, u64, u64, u32)> + '_ {
        let bytes_per_texel = self.bytes_per_texel as u64;
        self.pages.iter().flatten().map(move |page| {
            (
                page.texture_id,
                u64::from(page.size) * u64::from(page.height) * bytes_per_texel,
                page.allocator.allocated_space().max(0) as u64 * bytes_per_texel,
                page.images,
            )
        })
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

    /// A cell on a page that takes images and that the GPU isn't reading:
    /// on the first page whose allocator's pick needs no new rows, else on
    /// the first that can grow to its pick adding at most `most_new_bytes`
    /// (anything when `None`).
    fn find_cell(
        &mut self,
        width: u32,
        height: u32,
        most_new_bytes: Option<u64>,
        uses: &GpuUses,
    ) -> Result<Option<Cell>> {
        for growth in [Some(0), most_new_bytes] {
            for page in 0..self.pages.len() as u32 {
                if self.page_is_busy(page, uses) {
                    continue;
                }
                if let Some(cell) = self.allocate_in(page, width, height, growth)? {
                    return Ok(Some(cell));
                }
            }
            if most_new_bytes == Some(0) {
                break;
            }
        }
        Ok(None)
    }

    /// When `MOST_BUSY_PAGES_WITH_ROOM` busy pages have room for the cell
    /// without growing, the cell on the smallest of them; else `None`, and
    /// no page has changed.
    fn find_busy_cell(&mut self, width: u32, height: u32, uses: &GpuUses) -> Result<Option<Cell>> {
        let mut found: [Option<Cell>; MOST_BUSY_PAGES_WITH_ROOM] = Default::default();
        let mut count = 0;
        for page in 0..self.pages.len() as u32 {
            if count == MOST_BUSY_PAGES_WITH_ROOM {
                break;
            }
            if !self.page_is_busy(page, uses) {
                continue;
            }
            if let Some(cell) = self.allocate_in(page, width, height, Some(0))? {
                found[count] = Some(cell);
                count += 1;
            }
        }
        let chosen = (count == MOST_BUSY_PAGES_WITH_ROOM)
            .then(|| {
                (0..count).min_by_key(|&index| {
                    found[index]
                        .as_ref()
                        .and_then(|cell| self.pages[cell.page as usize].as_ref())
                        .map_or(u64::MAX, |page| page.bytes(self.bytes_per_texel))
                })
            })
            .flatten();
        let mut kept = None;
        for (index, cell) in found.into_iter().enumerate() {
            let Some(cell) = cell else { continue };
            if Some(index) == chosen {
                kept = Some(cell);
            } else if let Some(page) = self.pages[cell.page as usize].as_mut() {
                page.allocator.deallocate(cell.allocation);
            }
        }
        Ok(kept)
    }

    fn page_is_busy(&self, page: u32, uses: &GpuUses) -> bool {
        self.pages[page as usize]
            .as_ref()
            .is_some_and(|state| uses.is_busy(state.texture_id))
    }

    /// A `width` x `height` cell on `page`, growing the page to the cell's
    /// rows when that adds at most `most_new_bytes` (anything when `None`).
    /// `None` when the page doesn't take images (freed, larger than a
    /// lowered texture limit, or holding `MOST_IMAGES_PER_PAGE`) or has no
    /// room within them, and then the page is as it was.
    fn allocate_in(
        &mut self,
        page: u32,
        width: u32,
        height: u32,
        most_new_bytes: Option<u64>,
    ) -> Result<Option<Cell>> {
        let page_size = self.page_size;
        let bytes_per_texel = self.bytes_per_texel;
        let Some(state) = self.pages[page as usize]
            .as_mut()
            .filter(|state| state.size <= page_size && state.images < MOST_IMAGES_PER_PAGE)
        else {
            return Ok(None);
        };
        let Some(allocation) = state.allocator.allocate(cell_size(width, height)) else {
            return Ok(None);
        };
        // Cells lie inside the square page, whose side fits a u16.
        let (x, y) = (
            allocation.rectangle.min.x as u32,
            allocation.rectangle.min.y as u32,
        );
        let rows = y + height;
        if rows > state.height {
            let grown = grown_height(state.height, rows, state.size);
            let new_bytes =
                u64::from(state.size) * u64::from(grown - state.height) * bytes_per_texel as u64;
            if most_new_bytes.is_some_and(|most| new_bytes > most) {
                state.allocator.deallocate(allocation.id);
                return Ok(None);
            }
            state.grow(bytes_per_texel, grown);
            self.grown.push(state.texture_id);
        }
        Ok(Some(Cell {
            page,
            allocation: allocation.id,
            x,
            y,
        }))
    }

    /// What a new page for a first shelf of `first_height` rows takes.
    fn new_page_bytes(&self, first_height: u32) -> u64 {
        let height = grown_height(MIN_PAGE_HEIGHT, first_height, self.page_size);
        u64::from(self.page_size) * u64::from(height) * self.bytes_per_texel as u64
    }

    /// A new page tall enough for a first shelf of `first_height` rows.
    fn add_page(&mut self, first_height: u32) -> Result<u32> {
        let height = grown_height(MIN_PAGE_HEIGHT, first_height, self.page_size);
        let bytes = self.page_size as usize * height as usize * self.bytes_per_texel;
        let page = AtlasPage {
            texture_id: allocate_texture_id()?,
            revision: 0,
            size: self.page_size,
            height,
            pixels: zeroed_pixels(bytes),
            changes: TextureChanges::none(),
            allocator: AtlasAllocator::new(cell_size(self.page_size, self.page_size)),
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
    /// The bytes of the rows the page has.
    fn bytes(&self, bytes_per_texel: usize) -> u64 {
        u64::from(self.size) * u64::from(self.height) * bytes_per_texel as u64
    }

    /// Add zeroed rows at the bottom. Rows are whole, so the texels already
    /// written keep their offsets. The taller page is a new buffer, so a
    /// snapshot a host holds keeps the old one.
    fn grow(&mut self, texel: usize, height: u32) {
        let bytes = self.size as usize * height as usize * texel;
        let mut pixels = zeroed_pixels(bytes);
        Arc::get_mut(&mut pixels).expect("a new buffer has no other owner")[..self.pixels.len()]
            .copy_from_slice(&self.pixels);
        self.pixels = pixels;
        self.height = height;
        self.revision += 1;
    }

    /// Write an image into the cell at (`x`, `y`) with its gutter.
    fn write(&mut self, texel: usize, x: u32, y: u32, width: u32, height: u32, texels: &[u8]) {
        let stride = self.size as usize * texel;
        let (x, y, width, height) = (x as usize, y as usize, width as usize, height as usize);
        if Arc::get_mut(&mut self.pixels).is_none() {
            // A host may still hold last frame's snapshot; copy only then,
            // straight into the new shared buffer.
            self.pixels = Arc::from(&self.pixels[..]);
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

/// `bytes` zeroed bytes in the shared buffer snapshots clone, allocated once.
///
/// Building a `Vec` and converting it would allocate the page twice, since
/// an `Arc<[u8]>` keeps its counts before its bytes: twice the page at the
/// peak, and in WebAssembly, whose memory never shrinks, for good (ADR
/// 0083). Like any `Arc` allocation this one cannot fail softly: a host out
/// of memory aborts, as it did on the copy that followed the fallible
/// reserve before.
fn zeroed_pixels(bytes: usize) -> Arc<[u8]> {
    // SAFETY: zeroed bytes are valid `u8`s.
    unsafe { Arc::<[u8]>::new_zeroed_slice(bytes).assume_init() }
}

/// The allocator's size of a cell or page. Pages are at most
/// `ATLAS_PAGE_SIZE` on a side, so their sides fit its `i32`s.
fn cell_size(width: u32, height: u32) -> etagere::Size {
    etagere::size2(width as i32, height as i32)
}

/// `current` doubled until it holds `needed` rows, at most `max`.
fn grown_height(current: u32, needed: u32, max: u32) -> u32 {
    let mut height = current.max(1);
    while height < needed {
        height = height.saturating_mul(2);
    }
    height.min(max)
}

fn page_size(requested: u32, max_texture_size: UVec2) -> u32 {
    requested.min(max_texture_size.x).min(max_texture_size.y)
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

    /// `uses` after a submission that sampled `textures`, with nothing known
    /// finished.
    fn sampled(uses: &mut GpuUses, serial: u64, textures: &[u64]) {
        uses.record_submission(&crate::renderer::GpuSubmission {
            context: 1,
            serial,
            textures,
        });
    }

    #[test]
    fn images_go_on_a_new_page_rather_than_one_the_gpu_reads() {
        let mut pages = pages(64);
        let mut uses = GpuUses::default();
        let first = pages.insert(8, 8, &[1; 64]).unwrap();
        sampled(&mut uses, 1, &[pages.page_texture_id(first).unwrap()]);
        let second = pages
            .insert_within(8, 8, &[2; 64], None, &uses)
            .unwrap()
            .unwrap();
        assert_ne!(second.page, first.page, "the first page is busy");
        assert_eq!(uses.busy_writes(), 0);
        uses.record_completion(crate::renderer::GpuCompletion {
            context: 1,
            finished_through: 1,
        });
        let third = pages
            .insert_within(8, 8, &[3; 64], None, &uses)
            .unwrap()
            .unwrap();
        assert_eq!(
            third.page, first.page,
            "once finished, the page takes images again"
        );
    }

    #[test]
    fn every_image_offered_counts_as_a_placement() {
        let mut pages = pages(64);
        let uses = GpuUses::default();
        pages
            .insert_within(8, 8, &[1; 64], None, &uses)
            .unwrap()
            .unwrap();
        assert_eq!(uses.placements(), 1);
        // A limit that refuses the image chose by the busy pages too.
        assert!(pages
            .insert_within(60, 60, &[2; 3600], Some(0), &uses)
            .unwrap()
            .is_none());
        assert_eq!(uses.placements(), 2);
    }

    #[test]
    fn busy_pages_do_not_grow() {
        let mut pages = pages(256);
        let mut uses = GpuUses::default();
        let first = pages.insert(200, 60, &[1; 200 * 60]).unwrap();
        sampled(&mut uses, 1, &[pages.page_texture_id(first).unwrap()]);
        let below = pages
            .insert_within(200, 60, &[2; 200 * 60], None, &uses)
            .unwrap()
            .unwrap();
        assert_ne!(below.page, first.page);
        assert_eq!(pages.page_texture(first.page).unwrap().height, 64);
    }

    #[test]
    fn once_enough_busy_pages_have_room_an_image_goes_on_the_smallest() {
        let mut pages = pages(128);
        let mut uses = GpuUses::default();
        let mut busy = Vec::new();
        for page in 0..MOST_BUSY_PAGES_WITH_ROOM {
            let slot = pages
                .insert_within(8, 8, &[1; 64], None, &uses)
                .unwrap()
                .unwrap();
            assert_eq!(slot.page as usize, page);
            busy.push(pages.page_texture_id(slot).unwrap());
            sampled(&mut uses, page as u64 + 1, &busy);
        }
        // Make the first page the tallest, so a copy of another costs less.
        uses.record_completion(crate::renderer::GpuCompletion {
            context: 1,
            finished_through: MOST_BUSY_PAGES_WITH_ROOM as u64,
        });
        let tall = pages
            .insert_within(8, 60, &[1; 480], None, &uses)
            .unwrap()
            .unwrap();
        assert_eq!(tall.page, 0);
        sampled(&mut uses, 100, &busy);
        let before = pages.page_count();
        let placed = pages
            .insert_within(8, 8, &[2; 64], None, &uses)
            .unwrap()
            .unwrap();
        assert_eq!(pages.page_count(), before, "no new page");
        assert_eq!(placed.page, 1, "the first short busy page");
        assert_eq!(uses.busy_writes(), 1);
        assert_eq!(pages.copy_out(placed).unwrap(), [2; 64]);
    }

    #[test]
    fn a_limit_with_room_for_a_page_opens_one_rather_than_writing_into_a_busy_page() {
        let mut pages = pages(64);
        let mut uses = GpuUses::default();
        let mut busy = Vec::new();
        for page in 0..MOST_BUSY_PAGES_WITH_ROOM {
            let slot = pages
                .insert_within(8, 8, &[1; 64], None, &uses)
                .unwrap()
                .unwrap();
            busy.push(pages.page_texture_id(slot).unwrap());
            sampled(&mut uses, page as u64 + 1, &busy);
        }
        let placed = pages
            .insert_within(8, 8, &[2; 64], Some(u64::MAX), &uses)
            .unwrap()
            .unwrap();
        assert_eq!(
            placed.page as usize, MOST_BUSY_PAGES_WITH_ROOM,
            "a new page"
        );
        assert_eq!(uses.busy_writes(), 0);
    }

    #[test]
    fn a_limit_refuses_rather_than_writing_into_a_busy_page() {
        let mut pages = pages(64);
        let mut uses = GpuUses::default();
        let mut busy = Vec::new();
        for page in 0..MOST_BUSY_PAGES_WITH_ROOM {
            let slot = pages
                .insert_within(8, 8, &[1; 64], None, &uses)
                .unwrap()
                .unwrap();
            busy.push(pages.page_texture_id(slot).unwrap());
            sampled(&mut uses, page as u64 + 1, &busy);
        }
        let before = pages.page_bytes();
        assert_eq!(
            pages.insert_within(8, 8, &[2; 64], Some(0), &uses).unwrap(),
            None
        );
        assert_eq!(pages.page_bytes(), before);
        assert_eq!(uses.busy_writes(), 0);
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
        // 12 rows are left under their 8-row shelf, too few for a 14-row cell.
        let c = pages.insert(12, 12, &[0; 144]).unwrap();
        assert_eq!(c.page, 1);
        assert_eq!(pages.page_count(), 2);
    }

    #[test]
    fn an_image_goes_in_only_within_the_bytes_it_may_add_and_else_nothing_changes() {
        // A 64-texel page starts whole: 64 x 64 bytes.
        let mut pages = pages(64);
        let a = pages.insert(8, 8, &[1; 64]).unwrap();
        let bytes = pages.page_bytes();
        // A cell beside the first needs no new rows: it goes in adding nothing.
        let b = pages
            .insert_within(8, 8, &[2; 64], Some(0), &GpuUses::default())
            .unwrap();
        assert!(b.is_some_and(|b| b.page == a.page));
        assert_eq!(pages.page_bytes(), bytes);
        // One as tall as a page needs a page of its own.
        let revision = pages.page_texture(a.page).unwrap().revision;
        let tall = [3; 60 * 62];
        assert_eq!(
            pages
                .insert_within(60, 62, &tall, Some(0), &GpuUses::default())
                .unwrap(),
            None
        );
        assert_eq!(
            pages
                .insert_within(60, 62, &tall, Some(64 * 64 - 1), &GpuUses::default())
                .unwrap(),
            None
        );
        assert_eq!(pages.page_bytes(), bytes, "no page grew or opened");
        assert_eq!(pages.page_count(), 1);
        assert_eq!(
            pages.page_texture(a.page).unwrap().revision,
            revision,
            "no texel written"
        );
        let placed = pages
            .insert_within(60, 62, &tall, Some(64 * 64), &GpuUses::default())
            .unwrap();
        assert!(placed.is_some(), "within a whole new page, it opens one");
        assert_eq!(pages.page_count(), 2);
        assert_eq!(pages.page_bytes(), bytes + 64 * 64);
    }

    #[test]
    fn a_page_grows_for_an_image_only_by_the_rows_it_may_add() {
        let mut pages = pages(256);
        let first = pages.insert(8, 8, &[1; 64]).unwrap();
        let before = pages.page_bytes();
        assert_eq!(before, 256 * u64::from(MIN_PAGE_HEIGHT));
        // Its shelf lies below the first one, past the page's 64 rows, so the
        // page doubles to 128; a new page would take as much.
        let below = [3; 100 * 60];
        let growth = 256 * u64::from(MIN_PAGE_HEIGHT);
        assert_eq!(
            pages
                .insert_within(100, 60, &below, Some(growth - 1), &GpuUses::default())
                .unwrap(),
            None
        );
        assert_eq!(pages.page_bytes(), before);
        let placed = pages
            .insert_within(100, 60, &below, Some(growth), &GpuUses::default())
            .unwrap();
        let placed = placed.expect("the page may grow by that much");
        assert_eq!(
            placed.page, first.page,
            "it grew rather than opening a page"
        );
        assert_eq!(pages.page_bytes(), before + growth);
        assert_eq!(pages.page_count(), 1);
    }

    #[test]
    fn page_ids_and_memory_describe_each_live_page() {
        let mut pages = pages(64);
        let a = pages.insert(8, 8, &[1; 64]).unwrap();
        let b = pages.insert(60, 62, &[2; 60 * 62]).unwrap();
        let (first, second) = (
            pages.page_texture_id(a).unwrap(),
            pages.page_texture_id(b).unwrap(),
        );
        assert_ne!(first, second);
        let memory: Vec<_> = pages.page_memory().collect();
        assert_eq!(memory.len(), 2);
        let total: u64 = memory.iter().map(|page| page.1).sum();
        assert_eq!(total, pages.page_bytes());
        let cells: u64 = memory.iter().map(|page| page.2).sum();
        assert_eq!(cells, pages.cell_bytes());
        assert!(memory.iter().all(|page| page.3 == 1));
        pages.release(b);
        assert_eq!(pages.page_texture_id(b), None, "a freed page has no id");
        assert_eq!(pages.page_memory().count(), 1);
    }

    #[test]
    fn an_unloaded_image_leaves_its_cell_to_the_next() {
        let mut pages = pages(64);
        let a = pages.insert(10, 10, &[1; 100]).unwrap();
        let b = pages.insert(10, 10, &[2; 100]).unwrap();
        let bytes = pages.page_bytes();
        assert_eq!(pages.release(a), None, "the page still holds b");
        let before = pages.page_texture(0).unwrap().revision;
        let c = pages.insert(10, 10, &[3; 100]).unwrap();
        assert_eq!((c.page, c.rect), (a.page, a.rect));
        assert_eq!(pages.page_bytes(), bytes, "no new rows");
        assert_eq!(pages.copy_out(c).unwrap(), [3; 100]);
        assert_eq!(pages.copy_out(b).unwrap(), [2; 100]);
        // The reused cell uploads whole, its gutter too.
        let page = pages.page_texture(0).unwrap();
        let regions: Vec<_> = page.changes.since(before).unwrap().collect();
        let cell = SpriteRegionRect {
            x: c.rect.x - 1,
            y: c.rect.y - 1,
            width: 12,
            height: 12,
        };
        assert_eq!(regions, [cell]);
        assert_eq!(
            texel(&pages, 0, c.rect.x - 1, c.rect.y - 1),
            3,
            "gutter rewritten"
        );
    }

    #[test]
    fn a_page_takes_so_many_images_that_its_allocator_never_runs_out() {
        let mut pages = pages(ATLAS_PAGE_SIZE);
        let count = 2 * MOST_IMAGES_PER_PAGE as usize + 6_000;
        let slots: Vec<_> = (0..count)
            .map(|index| pages.insert(1, 1, &[index as u8]).unwrap())
            .collect();
        assert_eq!(pages.page_count(), 3);
        assert!(
            slots.iter().filter(|slot| slot.page == 0).count() <= MOST_IMAGES_PER_PAGE as usize
        );
        // Every other image goes, and as many come back into the cells left.
        for slot in slots.iter().step_by(2) {
            pages.release(*slot);
        }
        let again: Vec<_> = (0..count / 2)
            .map(|_| pages.insert(1, 1, &[7]).unwrap())
            .collect();
        assert_eq!(pages.page_count(), 3, "the freed cells took them");
        for (index, slot) in slots.iter().enumerate().skip(1).step_by(2) {
            assert_eq!(
                pages.copy_out(*slot).unwrap(),
                [index as u8],
                "kept image {index}"
            );
        }
        for slot in again.iter().chain(slots.iter().skip(1).step_by(2)) {
            pages.release(*slot);
        }
        assert_eq!(pages.page_count(), 0);
    }

    #[test]
    fn an_image_goes_where_no_page_has_to_grow() {
        let mut pages = pages(64);
        // The first page's rows are taken by a 62-row cell; the second starts short.
        let tall = pages.insert(30, 60, &[0; 1_800]).unwrap();
        let wide = pages.insert(60, 10, &[0; 600]).unwrap();
        assert_eq!((tall.page, wide.page), (0, 1));
        let rows = pages.page_texture(1).unwrap().height;
        // A short image fits beside the tall one without new rows there.
        let short = pages.insert(10, 10, &[0; 100]).unwrap();
        assert_eq!(short.page, 0);
        assert_eq!(pages.page_texture(1).unwrap().height, rows);
    }

    /// A small deterministic generator, for churn the same on every run.
    struct Lcg(u64);

    impl Lcg {
        fn below(&mut self, bound: u32) -> u32 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            ((self.0 >> 33) % u64::from(bound)) as u32
        }
    }

    #[test]
    fn churn_reuses_space_instead_of_growing() {
        // 150 images of 4 to 203 texels a side live at once, one going and one
        // coming each step. Over 300,000 steps their pages stay one whole 2048
        // page, about half of it in cells, and a short second page that comes
        // and goes; 30,000 steps show the same.
        const LIVE: usize = 150;
        const STEPS: usize = 30_000;
        const WARM_UP: usize = 3_000;
        let mut pages = pages(ATLAS_PAGE_SIZE);
        let mut random = Lcg(7);
        let mut live = Vec::with_capacity(LIVE);
        let mut most = [0; 2];
        for step in 0..STEPS {
            if live.len() < LIVE {
                let (width, height) = (4 + random.below(200), 4 + random.below(200));
                let texels = vec![0; (width * height) as usize];
                live.push(pages.insert(width, height, &texels).unwrap());
            } else {
                let index = random.below(LIVE as u32) as usize;
                pages.release(live.swap_remove(index));
            }
            if step >= WARM_UP {
                let half = usize::from(step >= (WARM_UP + STEPS) / 2);
                most[half] = most[half].max(pages.page_bytes());
            }
        }
        let whole_page = u64::from(ATLAS_PAGE_SIZE) * u64::from(ATLAS_PAGE_SIZE);
        assert!(most[1] <= most[0], "no growth: {most:?}");
        assert!(most[1] < 2 * whole_page, "under two pages: {most:?}");
        for slot in live.drain(..) {
            pages.release(slot);
        }
        assert_eq!(pages.page_count(), 0);
        assert_eq!(pages.page_bytes(), 0);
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
    fn a_page_is_allocated_once_when_it_opens_grows_or_is_copied() {
        use crate::allocation_counter::count_allocations_of_at_least;
        let mut pages = pages(ATLAS_PAGE_SIZE);
        let wide = vec![3; 2000 * 1000];
        // The first image opens a page of 1024 rows.
        let opened = count_allocations_of_at_least(2 << 20, || {
            pages.insert(2000, 1000, &wide).unwrap();
        });
        assert_eq!(pages.page_texture(0).unwrap().pixels.len(), 2 << 20);
        assert_eq!(opened, 1, "a new page is one buffer, not a Vec and a copy");
        // The second needs the whole page, which doubles once.
        let held = pages.page_texture(0).unwrap();
        let grown = count_allocations_of_at_least(2 << 20, || {
            pages.insert(2000, 1000, &wide).unwrap();
        });
        assert_eq!(pages.page_texture(0).unwrap().pixels.len(), 4 << 20);
        assert_eq!(grown, 1, "a taller page is one buffer");
        drop(held);
        // A write while a host holds the page copies it, once.
        let held = pages.page_texture(0).unwrap();
        let copied = count_allocations_of_at_least(4 << 20, || {
            pages.insert(1, 1, &[9]).unwrap();
        });
        assert_eq!(
            copied, 1,
            "a page a host holds is copied straight into its new buffer"
        );
        drop(held);
    }

    #[test]
    fn growing_keeps_the_texels_and_leaves_a_held_snapshot_as_it_was() {
        let mut atlas = pages(256);
        atlas.insert(200, 60, &[1; 12_000]).unwrap();
        let before = atlas.page_texture(0).unwrap();
        assert_eq!(before.height, MIN_PAGE_HEIGHT);
        let held: Vec<u8> = before.pixels.to_vec();
        let second = atlas.insert(200, 60, &[2; 12_000]).unwrap();
        let after = atlas.page_texture(0).unwrap();
        assert_eq!(after.height, 2 * MIN_PAGE_HEIGHT);
        assert_eq!(
            &before.pixels[..],
            &held[..],
            "the held snapshot did not change"
        );
        assert!(
            second.rect.y >= MIN_PAGE_HEIGHT,
            "the second image needed new rows"
        );
        assert_eq!(
            &after.pixels[..held.len()],
            &held[..],
            "the old rows are kept"
        );
        assert_eq!(atlas.copy_out(second).unwrap(), [2; 12_000]);
        // Below the second image's cell and its gutter, the new rows are zero.
        let row = after.width as usize;
        let below = (second.rect.y + second.rect.height + 1) as usize * row;
        assert!(after.pixels[below..].iter().all(|&texel| texel == 0));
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
        // Each wide image takes a 64-row shelf of its own, below the first
        // one's 8 rows: the second image's cell ends at row 70, the third's at
        // row 134.
        atlas.insert(200, 60, &[1; 12_000]).unwrap();
        assert_eq!(atlas.page_texture(0).unwrap().height, 128);
        atlas.insert(200, 60, &[2; 12_000]).unwrap();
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
