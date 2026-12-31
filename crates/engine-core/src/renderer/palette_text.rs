//! Bitmap fonts drawn by palette lookup, and the palettes text items choose.
//!
//! A page built with `BitmapFontColorMode::PaletteLookup` keeps its palette
//! indices. `create_bitmap_font` gives each such page an index texture and a
//! row of the renderer's palette pages (`palette_rows.rs`) for the page's own
//! palette, and text extraction emits `RenderTexture::Indexed` quads, the
//! same kind palette variants draw (ADR 0030). Hosts need nothing new, and
//! letters of one font in different palettes still batch, since each vertex
//! carries its row.
//!
//! A font can hold RGBA pages beside its palette-lookup ones. They have no
//! entry here: their letters are drawn from the page's own pixels, in the
//! same text and in the text's order (`text/render.rs`), and ignore the text
//! item's palette, as fonts without palette-lookup pages do.
//!
//! A text item that chooses a palette (`TextInit::palette`) holds one use of
//! that palette's row for as long as it keeps it; the renderer releases it
//! when the item changes palette or font, is destroyed, or goes with its
//! layer or font.

use std::collections::HashMap;

use crate::{BitmapFontData, Font, MaskPolicy, Palette, Result};

use super::gpu_uses::GpuUses;
use super::indexed::PaletteRow;
use super::palette_rows::PaletteRows;
use super::primitives::{IndexTextureSnapshot, RenderTexture};
use super::texture_changes::TextureChanges;
use super::texture_id::allocate_texture_id;

/// The palette-lookup bitmap fonts a renderer created.
#[derive(Debug, Default)]
pub(crate) struct PaletteFonts {
    fonts: HashMap<Font, PaletteFont>,
}

/// A font with palette-lookup pages: their index textures and default rows.
#[derive(Debug)]
pub(crate) struct PaletteFont {
    mask: MaskPolicy,
    /// The highest index any palette-lookup page draws, so a text item's
    /// palette can be checked to cover it, as `palette_variant` checks a
    /// variant's.
    max_index: u8,
    pages: HashMap<u32, PaletteFontPage>,
}

#[derive(Debug)]
struct PaletteFontPage {
    indices: IndexTextureSnapshot,
    /// The row of the page's own palette, used by text without one.
    row: PaletteRow,
}

impl PaletteFonts {
    /// Give `font`'s palette-lookup pages index textures and rows, when
    /// `data` has some. Nothing is kept when this fails.
    pub(crate) fn add(
        &mut self,
        font: Font,
        data: &BitmapFontData,
        rows: &mut PaletteRows,
        uses: &GpuUses,
    ) -> Result<()> {
        let Some(mask) = data.palette_lookup_mask() else {
            return Ok(());
        };
        let mut state = PaletteFont {
            mask,
            max_index: 0,
            pages: HashMap::new(),
        };
        let lookup_pages = data
            .pages()
            .iter()
            .filter_map(|page| page.palette_lookup().map(|lookup| (page, lookup)));
        for (page, lookup) in lookup_pages {
            let made = allocate_texture_id().and_then(|id| {
                let row = rows.acquire(&lookup.palette, mask, uses)?;
                Ok((id, row))
            });
            let (id, row) = match made {
                Ok(made) => made,
                Err(error) => {
                    state.release(rows, &mut Vec::new());
                    return Err(error);
                }
            };
            let drawn_max = lookup
                .indices
                .iter()
                .copied()
                .filter(|index| !(mask == MaskPolicy::Index0Transparent && *index == 0))
                .max()
                .unwrap_or(0);
            state.max_index = state.max_index.max(drawn_max);
            let dimensions = page.dimensions();
            state.pages.insert(
                page.id().raw(),
                PaletteFontPage {
                    indices: IndexTextureSnapshot {
                        id,
                        // The page never changes.
                        revision: 0,
                        width: dimensions.x,
                        height: dimensions.y,
                        indices: lookup.indices.clone().into(),
                        changes: TextureChanges::none(),
                    },
                    row,
                },
            );
        }
        self.fonts.insert(font, state);
        Ok(())
    }

    /// Release `font`'s rows and list its index textures in `released`.
    pub(crate) fn remove(&mut self, font: Font, rows: &mut PaletteRows, released: &mut Vec<u64>) {
        if let Some(state) = self.fonts.remove(&font) {
            state.release(rows, released);
        }
    }

    pub(crate) fn get(&self, font: Font) -> Option<&PaletteFont> {
        self.fonts.get(&font)
    }

    /// The row a text item drawing `font` with `palette` holds: `None` when
    /// it has no palette or the font isn't drawn by palette lookup.
    pub(crate) fn acquire_text_row(
        &self,
        font: Font,
        palette: Option<&Palette>,
        rows: &mut PaletteRows,
        uses: &GpuUses,
    ) -> Result<Option<PaletteRow>> {
        let (Some(palette), Some(state)) = (palette, self.fonts.get(&font)) else {
            return Ok(None);
        };
        if usize::from(state.max_index) >= palette.len() {
            anyhow::bail!(
                "text palette has {} colors, but its font draws palette index {}",
                palette.len(),
                state.max_index
            );
        }
        rows.acquire(palette, state.mask, uses).map(Some)
    }
}

impl PaletteFont {
    fn release(self, rows: &mut PaletteRows, released: &mut Vec<u64>) {
        for page in self.pages.into_values() {
            rows.release(page.row);
            released.push(page.indices.id);
        }
    }

    /// What a letter on page `page_id` is drawn from, with `text_row` when
    /// the text item chose a palette.
    pub(crate) fn texture(
        &self,
        page_id: u32,
        text_row: Option<PaletteRow>,
        rows: &PaletteRows,
    ) -> Option<RenderTexture> {
        let page = self.pages.get(&page_id)?;
        let row = text_row.unwrap_or(page.row);
        Some(RenderTexture::Indexed {
            indices: page.indices.clone(),
            palette: rows.page_texture(row)?,
            palette_row: row.row,
        })
    }
}

/// What text extraction needs to draw a palette-lookup font's letters.
#[derive(Clone, Copy)]
pub(crate) struct PaletteTextSource<'a> {
    pub(crate) font: &'a PaletteFont,
    pub(crate) rows: &'a PaletteRows,
    /// The row of the text item's own palette, if it chose one.
    pub(crate) text_row: Option<PaletteRow>,
}

impl PaletteTextSource<'_> {
    pub(crate) fn texture(&self, page_id: u32) -> Option<RenderTexture> {
        self.font.texture(page_id, self.text_row, self.rows)
    }
}

#[cfg(test)]
impl super::Renderer {
    /// Whether some font or text item holds the row of `palette` under
    /// `mask`.
    pub(crate) fn palette_row_in_use(&self, palette: &Palette, mask: MaskPolicy) -> bool {
        self.palette_rows.find(palette, mask).is_some()
    }
}
