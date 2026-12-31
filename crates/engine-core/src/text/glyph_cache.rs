//! TTF glyph cache, scaled atlas pages, and transition budgets.
//!
//! This module owns raster-affecting text cache state for retained TTF text.
//! Layout stays in logical renderer units; cached glyph bitmaps are rasterized at
//! the host-derived quantized output scale and converted back to logical metrics
//! before extraction emits backend-neutral quads.
//!
//! Each page is one copy-on-write pixel buffer shared with hosts. Glyphs are
//! written while text is prepared, each logged in the page's
//! `TextureChanges` under the version `finish_frame` publishes, so hosts
//! upload only new glyphs (ADR 0045).
//!
//! A glyph goes on a page the GPU isn't reading where it can (ADR 0071), as
//! writing into a page a submitted frame samples makes tile-based GPUs copy
//! it: on an idle page with room, else on a new page while the page limits
//! allow one and fewer than `MOST_BUSY_PAGES_WITH_ROOM` busy pages have room,
//! else on a busy page. Text so never loses a letter to this, and busy pages
//! leave at most that many pages' room unused.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

use crate::renderer::gpu_uses::GpuUses;
use crate::renderer::output_scale::QuantizedOutputScale;
use crate::renderer::texture_id::allocate_texture_id;
use crate::renderer::{GlyphAtlasTexture, SpriteRegionRect, TextureChanges};
use crate::{FontSmoothing, TtfFontData};

use super::{GlyphLine, GLYPH_ATLAS_SIZE, GLYPH_PADDING};

const MAX_PAGES_PER_SCALE: usize = 8;
/// Busy pages with room for a glyph before it goes on one of them instead of
/// a new page.
const MOST_BUSY_PAGES_WITH_ROOM: usize = 2;
/// The least coverage a pixel of an unsmoothed letter needs to be drawn:
/// half of full coverage (255), so a pixel is drawn when the outline covers
/// more of it than it leaves out.
const HARD_EDGE_COVERAGE: u8 = 128;
const MAX_TOTAL_PAGES: usize = 16;
const MAX_GLYPH_RASTERS_PER_FRAME: u16 = 128;
const MAX_DIRTY_PAGES_PER_FRAME: u16 = 2;

pub(crate) struct TtfGlyphCache {
    entries: HashMap<GlyphKey, CachedGlyph>,
    pages: HashMap<QuantizedOutputScale, Vec<GlyphAtlasPage>>,
    current_scale: QuantizedOutputScale,
    previous_scale: Option<QuantizedOutputScale>,
    atlas_supported: bool,
    budget: GlyphBuildBudget,
    diagnostics: TtfGlyphCacheDiagnostics,
    /// Texture ids of pages dropped since `take_dropped_pages`: text drawn
    /// from them must be extracted again (`layer_runs.rs`). Pages that only
    /// gain letters keep every glyph where it was, so they are not listed.
    dropped_pages: Vec<u64>,
    /// Glyphs written so far into a page the GPU was reading (ADR 0071).
    busy_page_writes: u64,
    /// Glyphs placed on a page so far, busy or not (ADR 0088).
    placements: u64,
    /// How often every glyph was dropped at once with a font: each layer's text
    /// then prepares its glyphs again (`layer_runs.rs`).
    flushes: u64,
}

impl fmt::Debug for TtfGlyphCache {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TtfGlyphCache")
            .field("entries", &self.entries.len())
            .field("scale_pages", &self.pages.len())
            .field("current_scale", &self.current_scale)
            .field("previous_scale", &self.previous_scale)
            .field("atlas_supported", &self.atlas_supported)
            .field("diagnostics", &self.diagnostics)
            .finish_non_exhaustive()
    }
}

impl TtfGlyphCache {
    pub(crate) fn new() -> Self {
        Self {
            entries: HashMap::new(),
            pages: HashMap::new(),
            current_scale: QuantizedOutputScale::ONE,
            previous_scale: None,
            atlas_supported: true,
            budget: GlyphBuildBudget::default(),
            diagnostics: TtfGlyphCacheDiagnostics::default(),
            dropped_pages: Vec::new(),
            busy_page_writes: 0,
            placements: 0,
            flushes: 0,
        }
    }

    /// Move the texture ids of pages dropped since the last call into
    /// `into`.
    pub(crate) fn take_dropped_pages(&mut self, into: &mut Vec<u64>) {
        into.append(&mut self.dropped_pages);
    }

    fn drop_all_pages(&mut self) {
        let dropped = &mut self.dropped_pages;
        dropped.extend(self.pages.values().flatten().map(|page| page.id));
        self.pages.clear();
    }

    /// Texts drawn at a fallback scale or skipped this frame because their
    /// glyphs were not ready.
    pub(crate) fn incomplete_items(&self) -> u32 {
        self.diagnostics.fallback_items + self.diagnostics.skipped_items
    }

    /// Drops all rasterized TTF storage after a cached font is removed.
    ///
    /// Atlas pages are shared across fonts, so removing one cached font flushes
    /// every entry and page. Uncached fonts leave the cache untouched. Current
    /// scale, frame budget counters, and atlas capability remain valid, while page
    /// identity stays monotonic through the process-wide texture ID allocator.
    pub(crate) fn invalidate_font(&mut self, font_id: u64) {
        if !self.entries.keys().any(|key| key.font_id == font_id) {
            return;
        }
        self.drop_all_pages();
        self.entries = HashMap::new();
        self.pages = HashMap::new();
        self.previous_scale = None;
        self.budget.dirty_pages = HashSet::new();
        self.flushes += 1;
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) struct TtfGlyphCacheDiagnostics {
    pub glyph_rasterizations: u32,
    pub budget_exhaustions: u32,
    pub fallback_items: u32,
    pub skipped_items: u32,
    pub dirty_pages: u32,
    pub pruned_pages: u32,
}

#[derive(Debug)]
struct GlyphBuildBudget {
    remaining_rasters: u16,
    remaining_dirty_pages: u16,
    dirty_pages: HashSet<u64>,
}

impl Default for GlyphBuildBudget {
    fn default() -> Self {
        Self {
            remaining_rasters: MAX_GLYPH_RASTERS_PER_FRAME,
            remaining_dirty_pages: MAX_DIRTY_PAGES_PER_FRAME,
            dirty_pages: HashSet::new(),
        }
    }
}

impl TtfGlyphCache {
    pub(crate) fn begin_frame(&mut self, scale: QuantizedOutputScale, max_texture_size: u32) {
        self.budget = GlyphBuildBudget::default();
        self.diagnostics = TtfGlyphCacheDiagnostics::default();
        if max_texture_size < GLYPH_ATLAS_SIZE {
            let pruned = self.total_page_count();
            self.drop_all_pages();
            self.entries.clear();
            self.previous_scale = None;
            self.current_scale = scale;
            self.atlas_supported = false;
            self.diagnostics.pruned_pages = pruned as u32;
            return;
        }
        self.atlas_supported = true;

        if scale != self.current_scale {
            self.previous_scale = Some(self.current_scale);
            self.current_scale = scale;
            self.prune_inactive_scales();
        }
    }

    /// Note which pages a submission that may still run samples, before
    /// this frame's glyphs are placed.
    pub(crate) fn mark_busy_pages(&mut self, uses: &GpuUses) {
        for page in self.pages.values_mut().flatten() {
            page.busy = uses.is_busy(page.id);
        }
    }

    /// Glyphs written so far into a page the GPU was reading.
    pub(crate) fn busy_page_writes(&self) -> u64 {
        self.busy_page_writes
    }

    /// Glyphs placed on a page so far, busy or not.
    pub(crate) fn placements(&self) -> u64 {
        self.placements
    }

    /// How often every glyph was dropped at once with a font.
    pub(crate) fn flushes(&self) -> u64 {
        self.flushes
    }

    pub(crate) fn current_scale(&self) -> QuantizedOutputScale {
        self.current_scale
    }

    #[allow(dead_code)]
    pub(crate) fn diagnostics(&self) -> TtfGlyphCacheDiagnostics {
        self.diagnostics
    }

    pub(crate) fn prepare_text(
        &mut self,
        font_data: &TtfFontData,
        font_id: u64,
        font_size: u32,
        lines: &[GlyphLine],
    ) {
        if !self.atlas_supported {
            return;
        }
        let scale = self.current_scale;
        for line in lines {
            for ch in line.text.chars() {
                self.ensure_glyph(font_data, font_id, font_size, scale, ch);
                if self.budget_exhausted() {
                    return;
                }
            }
        }
    }

    pub(crate) fn scale_for_text(
        &mut self,
        font_id: u64,
        font_size: u32,
        lines: &[GlyphLine],
    ) -> Option<QuantizedOutputScale> {
        if !self.atlas_supported {
            self.diagnostics.skipped_items += 1;
            return None;
        }
        if self.has_complete_text(font_id, font_size, self.current_scale, lines) {
            return Some(self.current_scale);
        }
        if let Some(previous) = self.previous_scale {
            if self.has_complete_text(font_id, font_size, previous, lines) {
                self.diagnostics.fallback_items += 1;
                return Some(previous);
            }
        }
        self.diagnostics.skipped_items += 1;
        None
    }

    pub(crate) fn glyph(
        &self,
        font_id: u64,
        font_size: u32,
        scale: QuantizedOutputScale,
        ch: char,
    ) -> Option<&CachedGlyph> {
        self.entries.get(&GlyphKey {
            font_id,
            font_size,
            scale,
            ch,
        })
    }

    pub(crate) fn page_texture(
        &self,
        scale: QuantizedOutputScale,
        page_index: usize,
    ) -> Option<GlyphAtlasTexture> {
        self.pages
            .get(&scale)
            .and_then(|pages| pages.get(page_index))
            .map(GlyphAtlasPage::texture)
    }

    pub(crate) fn finish_frame(&mut self) {
        for pages in self.pages.values_mut() {
            for page in pages {
                page.finish_snapshot();
            }
        }
    }

    fn ensure_glyph(
        &mut self,
        font_data: &TtfFontData,
        font_id: u64,
        font_size: u32,
        scale: QuantizedOutputScale,
        ch: char,
    ) -> bool {
        let key = GlyphKey {
            font_id,
            font_size,
            scale,
            ch,
        };
        if self.entries.contains_key(&key) {
            return true;
        }

        let raster_size = font_size as f32 * scale.as_f32();
        let metrics = font_data.metrics(ch, raster_size);
        let scale_f = scale.as_f32();
        let mut glyph = CachedGlyph {
            advance_width: metrics.advance_width / scale_f,
            xmin: metrics.xmin as f32 / scale_f,
            ymin: metrics.ymin as f32 / scale_f,
            width: metrics.width as u32,
            height: metrics.height as u32,
            width_logical: metrics.width as f32 / scale_f,
            height_logical: metrics.height as f32 / scale_f,
            page_index: 0,
            rect: None,
        };

        if metrics.width == 0 || metrics.height == 0 || !glyph_fits_atlas(glyph.width, glyph.height)
        {
            self.entries.insert(key, glyph);
            return true;
        }

        if self.budget.remaining_rasters == 0 {
            self.diagnostics.budget_exhaustions += 1;
            return false;
        }

        let Some((page_index, rect)) = self.reserve_glyph_rect(scale, glyph.width, glyph.height)
        else {
            self.diagnostics.budget_exhaustions += 1;
            return false;
        };

        let (_metrics, mut bitmap) = font_data.rasterize(ch, raster_size);
        if font_data.font_smoothing() == FontSmoothing::None {
            harden_edges(&mut bitmap);
        }
        self.budget.remaining_rasters -= 1;
        self.diagnostics.glyph_rasterizations += 1;
        if bitmap.is_empty() {
            self.entries.insert(key, glyph);
            return true;
        }

        if let Some(page) = self
            .pages
            .get_mut(&scale)
            .and_then(|pages| pages.get_mut(page_index))
        {
            page.write_alpha_rect(rect, &bitmap);
        }
        glyph.page_index = page_index;
        glyph.rect = Some(rect);
        self.entries.insert(key, glyph);
        true
    }

    fn reserve_glyph_rect(
        &mut self,
        scale: QuantizedOutputScale,
        width: u32,
        height: u32,
    ) -> Option<(usize, SpriteRegionRect)> {
        self.placements += 1;
        let mut selected = None;
        let mut busy = None;
        let mut busy_with_room = 0;
        if let Some(pages) = self.pages.get(&scale) {
            for (index, page) in pages.iter().enumerate() {
                if let Some(rect) = page.next_allocation(width, height) {
                    let needs_dirty_budget =
                        !page.dirty && !self.budget.dirty_pages.contains(&page.id);
                    if needs_dirty_budget && self.budget.remaining_dirty_pages == 0 {
                        continue;
                    }
                    if page.busy {
                        busy.get_or_insert((index, rect, needs_dirty_budget));
                        busy_with_room += 1;
                        continue;
                    }
                    selected = Some((index, rect, needs_dirty_budget));
                    break;
                }
            }
        }

        // No idle page has room: a busy one when enough busy pages have room
        // or no new page may open.
        let no_new_page = self.pages.get(&scale).map(Vec::len).unwrap_or_default()
            >= MAX_PAGES_PER_SCALE
            || self.total_page_count() >= MAX_TOTAL_PAGES
            || self.budget.remaining_dirty_pages == 0;
        if selected.is_none() && (busy_with_room >= MOST_BUSY_PAGES_WITH_ROOM || no_new_page) {
            selected = busy;
            if selected.is_some() {
                self.busy_page_writes += 1;
            }
        }

        if selected.is_none() {
            if no_new_page {
                return None;
            }
            let page = GlyphAtlasPage::new(
                allocate_texture_id().ok()?,
                GLYPH_ATLAS_SIZE,
                GLYPH_ATLAS_SIZE,
            );
            let rect = page.next_allocation(width, height)?;
            let pages = self.pages.entry(scale).or_default();
            pages.push(page);
            let index = pages.len() - 1;
            selected = Some((index, rect, true));
        }

        let (index, rect, needs_dirty_budget) = selected?;
        let pages = self.pages.get_mut(&scale)?;
        let allocated = pages[index].allocate(width, height)?;
        debug_assert_eq!(rect, allocated);
        if needs_dirty_budget {
            self.budget.remaining_dirty_pages -= 1;
            self.budget.dirty_pages.insert(pages[index].id);
            self.diagnostics.dirty_pages += 1;
        }
        Some((index, rect))
    }

    fn has_complete_text(
        &self,
        font_id: u64,
        font_size: u32,
        scale: QuantizedOutputScale,
        lines: &[GlyphLine],
    ) -> bool {
        lines.iter().all(|line| {
            line.text.chars().all(|ch| {
                self.entries.contains_key(&GlyphKey {
                    font_id,
                    font_size,
                    scale,
                    ch,
                })
            })
        })
    }

    fn prune_inactive_scales(&mut self) {
        let current = self.current_scale;
        let previous = self.previous_scale;
        let before = self.total_page_count();
        let dropped = &mut self.dropped_pages;
        self.pages.retain(|scale, pages| {
            let keep = *scale == current || Some(*scale) == previous;
            if !keep {
                dropped.extend(pages.iter().map(|page| page.id));
            }
            keep
        });
        self.entries
            .retain(|key, _| key.scale == current || Some(key.scale) == previous);
        let after = self.total_page_count();
        self.diagnostics.pruned_pages += (before - after) as u32;
    }

    fn total_page_count(&self) -> usize {
        self.pages.values().map(Vec::len).sum()
    }

    pub(crate) fn budget_exhausted(&self) -> bool {
        self.budget.remaining_rasters == 0 || self.budget.remaining_dirty_pages == 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct GlyphKey {
    font_id: u64,
    font_size: u32,
    scale: QuantizedOutputScale,
    ch: char,
}

/// Make every pixel of a rasterized letter fully drawn or not drawn
/// (`FontSmoothing::None`). The glyph cache keys letters by font, and a
/// font's smoothing never changes, so the two kinds never mix in it.
fn harden_edges(coverage: &mut [u8]) {
    for pixel in coverage {
        *pixel = if *pixel >= HARD_EDGE_COVERAGE {
            u8::MAX
        } else {
            0
        };
    }
}

#[derive(Debug, Clone)]
pub(crate) struct CachedGlyph {
    pub(crate) advance_width: f32,
    pub(crate) xmin: f32,
    pub(crate) ymin: f32,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) width_logical: f32,
    pub(crate) height_logical: f32,
    pub(crate) page_index: usize,
    pub(crate) rect: Option<SpriteRegionRect>,
}

#[derive(Debug, Clone)]
pub(crate) struct GlyphAtlasPage {
    id: u64,
    width: u32,
    height: u32,
    cursor_x: u32,
    cursor_y: u32,
    row_height: u32,
    version: u64,
    dirty: bool,
    /// Whether a submission that may still run samples the page
    /// (`mark_busy_pages`).
    busy: bool,
    /// Shared with hosts as the page texture. Glyphs are written only while
    /// text is prepared, before extraction hands snapshots out, and hosts
    /// drop snapshots after each render, so writes normally happen in place;
    /// a still-shared page is copied first.
    pixels: Arc<[u8]>,
    /// Glyph rectangles by the version that publishes them, so hosts
    /// upload only new glyphs.
    changes: TextureChanges,
}

impl GlyphAtlasPage {
    fn new(id: u64, width: u32, height: u32) -> Self {
        let mut pixels = vec![0; width as usize * height as usize * 4];
        for pixel in pixels.chunks_exact_mut(4) {
            pixel[0] = 255;
            pixel[1] = 255;
            pixel[2] = 255;
        }
        Self {
            id,
            width,
            height,
            cursor_x: GLYPH_PADDING,
            cursor_y: GLYPH_PADDING,
            row_height: 0,
            version: 0,
            dirty: false,
            busy: false,
            pixels: Arc::from(pixels.into_boxed_slice()),
            changes: TextureChanges::none(),
        }
    }

    fn next_allocation(&self, width: u32, height: u32) -> Option<SpriteRegionRect> {
        let padded_width = width.checked_add(GLYPH_PADDING * 2)?;
        let padded_height = height.checked_add(GLYPH_PADDING * 2)?;
        if !glyph_fits_page(width, height, self.width, self.height) {
            return None;
        }

        let mut cursor_x = self.cursor_x;
        let mut cursor_y = self.cursor_y;
        if cursor_x + padded_width > self.width {
            cursor_x = GLYPH_PADDING;
            cursor_y += self.row_height + GLYPH_PADDING;
        }
        if cursor_y + padded_height > self.height {
            return None;
        }

        Some(SpriteRegionRect {
            x: cursor_x,
            y: cursor_y,
            width,
            height,
        })
    }

    fn allocate(&mut self, width: u32, height: u32) -> Option<SpriteRegionRect> {
        let padded_width = width.checked_add(GLYPH_PADDING * 2)?;
        let padded_height = height.checked_add(GLYPH_PADDING * 2)?;
        let rect = self.next_allocation(width, height)?;
        if self.cursor_x + padded_width > self.width {
            self.cursor_x = GLYPH_PADDING;
            self.cursor_y += self.row_height + GLYPH_PADDING;
            self.row_height = 0;
        }
        self.cursor_x += padded_width;
        self.row_height = self.row_height.max(padded_height);
        Some(rect)
    }

    fn write_alpha_rect(&mut self, rect: SpriteRegionRect, alpha: &[u8]) {
        // Published by the next `finish_snapshot`.
        self.changes.record(self.version + 1, rect);
        if Arc::get_mut(&mut self.pixels).is_none() {
            self.pixels = Arc::from(self.pixels.to_vec().into_boxed_slice());
        }
        let pixels = Arc::get_mut(&mut self.pixels).expect("pixels were just made unique");
        for row in 0..rect.height as usize {
            for col in 0..rect.width as usize {
                let src = row * rect.width as usize + col;
                let dst =
                    ((rect.y as usize + row) * self.width as usize + rect.x as usize + col) * 4;
                let coverage = alpha[src];
                pixels[dst] = 255;
                pixels[dst + 1] = 255;
                pixels[dst + 2] = 255;
                pixels[dst + 3] = coverage;
            }
        }
        self.dirty = true;
    }

    /// Publish the page's new pixels; returns whether there were any.
    fn finish_snapshot(&mut self) -> bool {
        if !self.dirty {
            return false;
        }
        self.version += 1;
        self.dirty = false;
        true
    }

    fn texture(&self) -> GlyphAtlasTexture {
        GlyphAtlasTexture {
            changes: self.changes.clone(),
            id: self.id,
            version: self.version,
            width: self.width,
            height: self.height,
            pixels: Arc::clone(&self.pixels),
        }
    }
}

fn glyph_fits_atlas(width: u32, height: u32) -> bool {
    glyph_fits_page(width, height, GLYPH_ATLAS_SIZE, GLYPH_ATLAS_SIZE)
}

fn glyph_fits_page(width: u32, height: u32, page_width: u32, page_height: u32) -> bool {
    // Cursors start at the leading padding; allocation also reserves padding
    // around each glyph. Include both in the empty-page preflight.
    width
        .checked_add(GLYPH_PADDING * 3)
        .is_some_and(|extent| extent <= page_width)
        && height
            .checked_add(GLYPH_PADDING * 3)
            .is_some_and(|extent| extent <= page_height)
}

#[cfg(test)]
mod tests;
