//! Renderer-owned palette pages for GPU palette lookup (ADR 0030).
//!
//! Each page is a 256 x 256 RGBA8 texture whose rows are palettes with their
//! `MaskPolicy` applied. Rows are deduplicated by `(Palette, MaskPolicy)` and
//! reference-counted by palette variants, so every sprite drawn with one
//! palette shares one row, and draws with different palettes on the same page
//! still batch (each vertex carries its row). A row's texels change only while
//! no variant uses it: `update_palette_variant` moves the variant to another
//! row instead of rewriting a shared one. Writing a row bumps the page
//! revision and logs the row, so hosts upload only that row in the next
//! frame (ADR 0045).
//!
//! Pages stay allocated once created (256 KiB each); freed rows are reused.
//! A row goes on a page the GPU isn't reading where it can (ADR 0071), as
//! writing into a page a submitted frame samples makes tile-based GPUs copy
//! it. When only busy pages have free rows, a new page opens unless
//! `MOST_BUSY_PAGES_WITH_FREE_ROWS` of them already do: then the row goes on
//! one of those, and the copy is counted. So there are at most that many
//! pages more than the rows in use need.
//! A row's key is the only place the renderer keeps a palette, so each
//! distinct palette and policy is stored once however many variants use it.

use std::collections::HashMap;
use std::sync::Arc;

use crate::Result;

use super::gpu_uses::GpuUses;
use super::indexed::{palette_row_texels, MaskPolicy, Palette, PaletteRow};
use super::primitives::{PalettePageTexture, SolidPaletteRows, PALETTE_PAGE_SIZE};
use super::texture_id::allocate_texture_id;
use super::{SpriteRegionRect, TextureChanges};

const ROW_BYTES: usize = PALETTE_PAGE_SIZE as usize * 4;

/// Busy pages with free rows before a new row goes on one of them instead
/// of a new page.
const MOST_BUSY_PAGES_WITH_FREE_ROWS: usize = 2;

type RowKey = (Palette, MaskPolicy);

/// What the renderer's palette pages take: every palette variant's palette is
/// a row of one, shared by every variant with the same palette and mask.
/// Pages stay once made, so `page_bytes` is the most rows ever used at once,
/// rounded up to whole pages (ADR 0070).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PaletteMemory {
    /// Bytes of the palette pages.
    pub page_bytes: u64,
    /// Rows some palette variant uses now.
    pub rows_in_use: u32,
}

#[derive(Debug, Default)]
pub(crate) struct PaletteRows {
    pages: Vec<PalettePage>,
    rows: HashMap<RowKey, PaletteRow>,
}

#[derive(Debug)]
struct PalettePage {
    texture_id: u64,
    revision: u64,
    pixels: Arc<[u8]>,
    /// Palette variants using each row; 0 means the row is free.
    users: Vec<u32>,
    keys: Vec<Option<RowKey>>,
    /// Rows written by revision, so hosts upload only those (ADR 0045).
    changes: TextureChanges,
    solid_rows: SolidPaletteRows,
}

impl PaletteRows {
    /// The row already holding `palette` under `policy`, if a variant uses one.
    pub(crate) fn find(&self, palette: &Palette, policy: MaskPolicy) -> Option<PaletteRow> {
        self.rows.get(&(palette.clone(), policy)).copied()
    }

    /// The row holding `palette` under `policy`, writing a free row if no
    /// variant uses that palette yet.
    pub(crate) fn acquire(
        &mut self,
        palette: &Palette,
        policy: MaskPolicy,
        uses: &GpuUses,
    ) -> Result<PaletteRow> {
        match self.find(palette, policy) {
            Some(row) => {
                self.retain(row);
                Ok(row)
            }
            None => self.write(palette, policy, uses),
        }
    }

    /// Add a use of a row `find` returned.
    pub(crate) fn retain(&mut self, row: PaletteRow) {
        self.pages[row.page as usize].users[row.row as usize] += 1;
    }

    /// Take a free row for a palette that has none, with one user.
    pub(crate) fn write(
        &mut self,
        palette: &Palette,
        policy: MaskPolicy,
        uses: &GpuUses,
    ) -> Result<PaletteRow> {
        let key = (palette.clone(), policy);
        uses.count_placement();
        let row = match self.free_row(uses) {
            Some(row) => row,
            None => {
                self.pages.push(PalettePage::new()?);
                PaletteRow {
                    page: (self.pages.len() - 1) as u32,
                    row: 0,
                }
            }
        };
        let page = &mut self.pages[row.page as usize];
        page.write_row(row.row, &palette_row_texels(palette, policy));
        page.users[row.row as usize] = 1;
        page.keys[row.row as usize] = Some(key.clone());
        self.rows.insert(key, row);
        Ok(row)
    }

    /// Drop one use of `row`; an unused row becomes free for another palette.
    pub(crate) fn release(&mut self, row: PaletteRow) {
        let Some(page) = self.pages.get_mut(row.page as usize) else {
            return;
        };
        let users = &mut page.users[row.row as usize];
        *users = users.saturating_sub(1);
        if *users == 0 {
            if let Some(key) = page.keys[row.row as usize].take() {
                self.rows.remove(&key);
            }
        }
    }

    /// The page texture a draw with `row` samples.
    /// The id and revision `page_texture` would give, without cloning its
    /// pixels.
    pub(crate) fn page_identity(&self, row: PaletteRow) -> Option<(u64, u64)> {
        self.pages
            .get(row.page as usize)
            .map(|page| (page.texture_id, page.revision))
    }

    pub(crate) fn page_texture(&self, row: PaletteRow) -> Option<PalettePageTexture> {
        self.pages
            .get(row.page as usize)
            .map(|page| PalettePageTexture {
                changes: page.changes.clone(),
                id: page.texture_id,
                revision: page.revision,
                pixels: page.pixels.clone(),
                solid_rows: page.solid_rows,
            })
    }

    #[cfg(test)]
    pub(crate) fn page_count(&self) -> usize {
        self.pages.len()
    }

    pub(crate) fn memory(&self) -> PaletteMemory {
        PaletteMemory {
            page_bytes: self.pages.iter().map(|page| page.pixels.len() as u64).sum(),
            rows_in_use: self.rows.len() as u32,
        }
    }

    /// A free row on a page the GPU isn't reading, else on a busy page when
    /// `MOST_BUSY_PAGES_WITH_FREE_ROWS` busy pages have one, else `None`.
    fn free_row(&self, uses: &GpuUses) -> Option<PaletteRow> {
        let free_in = |page: usize, state: &PalettePage| {
            state
                .users
                .iter()
                .position(|&users| users == 0)
                .map(|row| PaletteRow {
                    page: page as u32,
                    row: row as u32,
                })
        };
        let mut busy_with_free_rows = 0;
        let mut first_busy = None;
        for (page, state) in self.pages.iter().enumerate() {
            let Some(row) = free_in(page, state) else {
                continue;
            };
            if !uses.is_busy(state.texture_id) {
                return Some(row);
            }
            busy_with_free_rows += 1;
            first_busy.get_or_insert(row);
        }
        if busy_with_free_rows < MOST_BUSY_PAGES_WITH_FREE_ROWS {
            return None;
        }
        uses.count_busy_write();
        first_busy
    }
}

impl PalettePage {
    fn new() -> Result<Self> {
        let rows = PALETTE_PAGE_SIZE as usize;
        Ok(Self {
            texture_id: allocate_texture_id()?,
            revision: 0,
            pixels: Arc::from(vec![0u8; ROW_BYTES * rows].into_boxed_slice()),
            users: vec![0; rows],
            keys: vec![None; rows],
            changes: TextureChanges::none(),
            solid_rows: SolidPaletteRows::default(),
        })
    }

    fn write_row(&mut self, row: u32, texels: &[u8; ROW_BYTES]) {
        let range = row as usize * ROW_BYTES..(row as usize + 1) * ROW_BYTES;
        // A host may still hold last frame's snapshot; copy only then.
        match Arc::get_mut(&mut self.pixels) {
            Some(pixels) => pixels[range].copy_from_slice(texels),
            None => {
                let mut pixels = self.pixels.to_vec();
                pixels[range].copy_from_slice(texels);
                self.pixels = Arc::from(pixels.into_boxed_slice());
            }
        }
        self.solid_rows.set(row, is_solid(texels));
        self.revision += 1;
        self.changes.record(
            self.revision,
            SpriteRegionRect {
                x: 0,
                y: row,
                width: PALETTE_PAGE_SIZE,
                height: 1,
            },
        );
    }
}

/// Whether every color of a row is opaque or zero in every channel.
fn is_solid(texels: &[u8; ROW_BYTES]) -> bool {
    texels
        .chunks_exact(4)
        .all(|color| color[3] == u8::MAX || color == [0; 4])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Color;

    fn palette(r: f32) -> Palette {
        Palette::from_colors(vec![Color::BLACK, Color::rgb(r, 0.0, 0.0)]).unwrap()
    }

    #[test]
    fn rows_go_on_a_new_page_rather_than_one_the_gpu_reads_within_a_bound() {
        let mut rows = PaletteRows::default();
        let mut uses = GpuUses::default();
        let mut sampled = Vec::new();
        for page in 0..MOST_BUSY_PAGES_WITH_FREE_ROWS {
            let row = rows
                .acquire(&palette(page as f32 / 8.0), MaskPolicy::Opaque, &uses)
                .unwrap();
            assert_eq!(row.page as usize, page, "the pages before are busy");
            sampled.push(rows.page_texture(row).unwrap().id);
            uses.record_submission(&crate::renderer::GpuSubmission {
                context: 1,
                serial: page as u64 + 1,
                textures: &sampled,
            });
        }
        let row = rows
            .acquire(&palette(0.9), MaskPolicy::Opaque, &uses)
            .unwrap();
        assert_eq!(rows.page_count(), MOST_BUSY_PAGES_WITH_FREE_ROWS);
        assert_eq!(row.page, 0);
        assert_eq!(uses.busy_writes(), 1);
    }

    #[test]
    fn writing_a_row_counts_as_a_placement_and_sharing_one_does_not() {
        let mut rows = PaletteRows::default();
        let uses = GpuUses::default();
        rows.acquire(&palette(1.0), MaskPolicy::Opaque, &uses)
            .unwrap();
        rows.acquire(&palette(1.0), MaskPolicy::Opaque, &uses)
            .unwrap();
        assert_eq!(uses.placements(), 1);
        rows.acquire(&palette(0.5), MaskPolicy::Opaque, &uses)
            .unwrap();
        assert_eq!(uses.placements(), 2);
    }

    #[test]
    fn equal_palettes_share_a_row_and_masks_do_not() {
        let mut rows = PaletteRows::default();
        let a = rows
            .acquire(&palette(1.0), MaskPolicy::Opaque, &GpuUses::default())
            .unwrap();
        let b = rows
            .acquire(&palette(1.0), MaskPolicy::Opaque, &GpuUses::default())
            .unwrap();
        let c = rows
            .acquire(
                &palette(1.0),
                MaskPolicy::Index0Transparent,
                &GpuUses::default(),
            )
            .unwrap();
        assert_eq!(a, b);
        assert_ne!(a, c);
        let texels = rows.page_texture(c).unwrap().pixels;
        let row = c.row as usize * ROW_BYTES;
        assert_eq!(&texels[row..row + 8], &[0, 0, 0, 0, 255, 0, 0, 255]);
        let row = a.row as usize * ROW_BYTES;
        assert_eq!(&texels[row..row + 4], &[0, 0, 0, 255]);
    }

    #[test]
    fn palettes_with_one_hash_and_different_colors_get_their_own_rows() {
        let colors = |r| vec![Color::BLACK, Color::rgb(r, 0.0, 0.0)];
        let mut rows = PaletteRows::default();
        let a = Palette::with_hash(colors(1.0), 7);
        let b = Palette::with_hash(colors(0.5), 7);
        let again = Palette::with_hash(colors(1.0), 7);
        let a_row = rows
            .acquire(&a, MaskPolicy::Opaque, &GpuUses::default())
            .unwrap();
        let b_row = rows
            .acquire(&b, MaskPolicy::Opaque, &GpuUses::default())
            .unwrap();
        assert_ne!(a_row, b_row);
        assert_eq!(
            rows.acquire(&again, MaskPolicy::Opaque, &GpuUses::default())
                .unwrap(),
            a_row
        );
    }

    #[test]
    fn palettes_differing_in_one_channel_differ_and_equal_ones_match() {
        let colors = palette(1.0).colors().to_vec();
        let mut changed = colors.clone();
        changed[1].a = 0.5;
        let built = Palette::from_colors(colors).unwrap();
        assert_eq!(built, palette(1.0), "equal however they were built");
        assert_ne!(built, Palette::from_colors(changed).unwrap());
        assert_ne!(palette(0.0), palette(-0.0), "equality compares bits");
    }

    #[test]
    fn rows_are_reused_only_after_their_last_user_releases_them() {
        let mut rows = PaletteRows::default();
        let first = rows
            .acquire(&palette(1.0), MaskPolicy::Opaque, &GpuUses::default())
            .unwrap();
        rows.acquire(&palette(1.0), MaskPolicy::Opaque, &GpuUses::default())
            .unwrap();
        rows.release(first);
        let other = rows
            .acquire(&palette(0.5), MaskPolicy::Opaque, &GpuUses::default())
            .unwrap();
        assert_ne!(other, first, "the first row still has a user");
        rows.release(first);
        let revision = rows.page_texture(first).unwrap().revision;
        let reused = rows
            .acquire(&palette(0.25), MaskPolicy::Opaque, &GpuUses::default())
            .unwrap();
        assert_eq!(reused, first);
        assert_eq!(rows.page_texture(first).unwrap().revision, revision + 1);
    }

    #[test]
    fn memory_counts_whole_pages_and_the_rows_in_use() {
        let mut rows = PaletteRows::default();
        assert_eq!(rows.memory(), PaletteMemory::default());
        let red = rows
            .acquire(&palette(1.0), MaskPolicy::Opaque, &GpuUses::default())
            .unwrap();
        let shared = rows
            .acquire(&palette(1.0), MaskPolicy::Opaque, &GpuUses::default())
            .unwrap();
        rows.acquire(&palette(0.5), MaskPolicy::Opaque, &GpuUses::default())
            .unwrap();
        let page = (PALETTE_PAGE_SIZE as usize * ROW_BYTES) as u64;
        assert_eq!(
            rows.memory(),
            PaletteMemory {
                page_bytes: page,
                rows_in_use: 2
            }
        );
        rows.release(red);
        rows.release(shared);
        assert_eq!(rows.memory().rows_in_use, 1);
        assert_eq!(rows.memory().page_bytes, page, "pages stay");
    }

    #[test]
    fn a_full_page_opens_another() {
        let mut rows = PaletteRows::default();
        for index in 0..=PALETTE_PAGE_SIZE {
            rows.acquire(
                &palette(index as f32 / 512.0),
                MaskPolicy::Opaque,
                &GpuUses::default(),
            )
            .unwrap();
        }
        assert_eq!(rows.page_count(), 2);
    }

    #[test]
    fn row_writes_are_logged_and_neighbouring_rows_merge() {
        let mut rows = PaletteRows::default();
        let first = rows
            .acquire(&palette(1.0), MaskPolicy::Opaque, &GpuUses::default())
            .unwrap();
        let start = rows.page_texture(first).unwrap().revision;
        let second = rows
            .acquire(&palette(0.5), MaskPolicy::Opaque, &GpuUses::default())
            .unwrap();
        assert_eq!(second.row, first.row + 1);
        let page = rows.page_texture(second).unwrap();
        let regions: Vec<_> = page.changes.since(start - 1).unwrap().collect();
        assert_eq!(
            regions,
            [SpriteRegionRect {
                x: 0,
                y: u32::from(first.row),
                width: PALETTE_PAGE_SIZE,
                height: 2,
            }]
        );
    }

    #[test]
    fn a_held_snapshot_is_not_mutated() {
        let mut rows = PaletteRows::default();
        let row = rows
            .acquire(&palette(1.0), MaskPolicy::Opaque, &GpuUses::default())
            .unwrap();
        let held = rows.page_texture(row).unwrap();
        let other = rows
            .acquire(&palette(0.5), MaskPolicy::Opaque, &GpuUses::default())
            .unwrap();
        let other_bytes = other.row as usize * ROW_BYTES;
        assert!(held.pixels[other_bytes..other_bytes + 4]
            .iter()
            .all(|&b| b == 0));
        assert_ne!(
            rows.page_texture(row).unwrap().pixels[other_bytes..other_bytes + 4],
            [0, 0, 0, 0]
        );
    }
}

impl super::Renderer {
    /// What the palette pages of every palette variant take now (ADR 0070).
    /// They belong to the renderer, not to an atlas: every atlas's indexed
    /// images draw through them.
    pub fn palette_memory(&self) -> PaletteMemory {
        self.palette_rows.memory()
    }
}
