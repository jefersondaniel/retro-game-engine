//! Public bitmap font construction data and validation.
//!
//! Bitmap fonts are pure CPU data: immutable RGBA pages plus named glyph
//! metrics that retained `Text` can lay out without rasterization. File-format
//! parsing (FNT/BMFont/etc.) belongs in helpers or examples that build this
//! generic data and then call `Renderer::create_bitmap_font`.

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use glam::{UVec2, Vec2};

use crate::{AlphaMode, MaskPolicy, Palette, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BitmapFontPageId(u32);

impl BitmapFontPageId {
    pub const fn new(id: u32) -> Self {
        Self(id)
    }

    pub const fn raw(self) -> u32 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BitmapGlyphRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl BitmapGlyphRect {
    pub fn xywh(x: u32, y: u32, width: u32, height: u32) -> Result<Self> {
        if width == 0 || height == 0 {
            anyhow::bail!("bitmap glyph rect width and height must be non-zero");
        }
        Ok(Self {
            x,
            y,
            width,
            height,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BitmapFontMetrics {
    native_glyph_height_px: u32,
    line_gap_px: f32,
}

impl BitmapFontMetrics {
    pub fn native_glyph_height_px(native_glyph_height_px: u32) -> Self {
        Self {
            native_glyph_height_px,
            line_gap_px: 0.0,
        }
    }

    pub fn line_gap_px(mut self, line_gap_px: f32) -> Self {
        self.line_gap_px = line_gap_px;
        self
    }

    pub fn native_height_px(self) -> u32 {
        self.native_glyph_height_px
    }

    pub fn line_gap(self) -> f32 {
        self.line_gap_px
    }

    fn validate(self) -> Result<()> {
        if self.native_glyph_height_px == 0 {
            anyhow::bail!("bitmap font native glyph height must be non-zero");
        }
        if !self.line_gap_px.is_finite() {
            anyhow::bail!("bitmap font line gap must be finite");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteTextModulation {
    MultiplyTextColor,
}

/// How an indexed bitmap font page (`BitmapFontPageData::indexed`) turns its
/// palette indices into colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BitmapFontColorMode {
    /// Converted to RGBA once, with the page's palette, when the page is
    /// built. Text draws the artist's colors, multiplied by the text color.
    PreservePalette {
        mask: MaskPolicy,
        modulation: PaletteTextModulation,
    },
    /// Kept as indices and drawn through a palette on the GPU, like a
    /// `PaletteVariant`. The page's palette is the default; a text item can
    /// draw with another (`TextInit::palette`), so one font serves every
    /// color set its letters come in without a copy of its pages for each.
    /// The text color still multiplies the result.
    PaletteLookup { mask: MaskPolicy },
}

impl BitmapFontColorMode {
    pub fn preserve_palette(mask: MaskPolicy) -> Self {
        Self::PreservePalette {
            mask,
            modulation: PaletteTextModulation::MultiplyTextColor,
        }
    }

    /// Keep the page's indices and draw them through a palette on the GPU.
    /// `mask` applies to every palette the font is drawn with, its own and
    /// any a text item chooses.
    pub fn palette_lookup(mask: MaskPolicy) -> Self {
        Self::PaletteLookup { mask }
    }

    fn mask(self) -> MaskPolicy {
        match self {
            Self::PreservePalette { mask, .. } | Self::PaletteLookup { mask } => mask,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuplicateGlyphPolicy {
    Reject,
    KeepFirst,
    Replace,
}

#[derive(Debug, Clone)]
pub struct BitmapGlyph {
    ch: char,
    page: Option<BitmapFontPageId>,
    source_rect: Option<BitmapGlyphRect>,
    offset_px: Vec2,
    advance_px: Option<f32>,
}

impl BitmapGlyph {
    pub fn new(ch: char) -> Self {
        Self {
            ch,
            page: None,
            source_rect: None,
            offset_px: Vec2::ZERO,
            advance_px: None,
        }
    }

    pub fn page(mut self, page: BitmapFontPageId) -> Self {
        self.page = Some(page);
        self
    }

    pub fn source_rect(mut self, source_rect: BitmapGlyphRect) -> Self {
        self.source_rect = Some(source_rect);
        self
    }

    pub fn offset_px(mut self, offset_px: Vec2) -> Self {
        self.offset_px = offset_px;
        self
    }

    pub fn advance_px(mut self, advance_px: f32) -> Self {
        self.advance_px = Some(advance_px);
        self
    }

    pub fn ch(&self) -> char {
        self.ch
    }

    pub(crate) fn page_id(&self) -> BitmapFontPageId {
        self.page.expect("validated bitmap glyph has page")
    }

    pub(crate) fn rect(&self) -> BitmapGlyphRect {
        self.source_rect
            .expect("validated bitmap glyph has source rect")
    }

    pub(crate) fn offset(&self) -> Vec2 {
        self.offset_px
    }

    pub(crate) fn advance(&self) -> f32 {
        self.advance_px.expect("validated bitmap glyph has advance")
    }

    fn validate(&self, pages: &HashMap<BitmapFontPageId, BitmapFontPageData>) -> Result<()> {
        if !self.offset_px.x.is_finite() || !self.offset_px.y.is_finite() {
            anyhow::bail!("bitmap glyph '{}' offset must be finite", self.ch);
        }
        let Some(advance) = self.advance_px else {
            anyhow::bail!("bitmap glyph '{}' advance is missing", self.ch);
        };
        if !advance.is_finite() {
            anyhow::bail!("bitmap glyph '{}' advance must be finite", self.ch);
        }
        let Some(page_id) = self.page else {
            anyhow::bail!("bitmap glyph '{}' page is missing", self.ch);
        };
        let Some(page) = pages.get(&page_id) else {
            anyhow::bail!(
                "bitmap glyph '{}' references missing page {}",
                self.ch,
                page_id.raw()
            );
        };
        let Some(rect) = self.source_rect else {
            anyhow::bail!("bitmap glyph '{}' source rect is missing", self.ch);
        };
        let right = rect.x.checked_add(rect.width).ok_or_else(|| {
            anyhow::anyhow!("bitmap glyph '{}' rect x + width overflows", self.ch)
        })?;
        let bottom = rect.y.checked_add(rect.height).ok_or_else(|| {
            anyhow::anyhow!("bitmap glyph '{}' rect y + height overflows", self.ch)
        })?;
        if right > page.dimensions.x || bottom > page.dimensions.y {
            anyhow::bail!(
                "bitmap glyph '{}' rect exceeds page {} bounds {}x{}",
                self.ch,
                page_id.raw(),
                page.dimensions.x,
                page.dimensions.y
            );
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct BitmapFontPageData {
    id: BitmapFontPageId,
    dimensions: UVec2,
    /// Empty for a page drawn by palette lookup, which keeps `lookup`.
    rgba: Arc<[u8]>,
    /// Whether `rgba` is straight or premultiplied (ADR 0062).
    alpha: AlphaMode,
    lookup: Option<PaletteLookupPage>,
    revision: u64,
}

/// What a `BitmapFontColorMode::PaletteLookup` page keeps instead of RGBA.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct PaletteLookupPage {
    pub(crate) indices: Arc<[u8]>,
    pub(crate) palette: Palette,
    pub(crate) mask: MaskPolicy,
}

impl BitmapFontPageData {
    pub fn indexed(
        id: BitmapFontPageId,
        dimensions: UVec2,
        indices: Vec<u8>,
        palette: Palette,
        color_mode: BitmapFontColorMode,
    ) -> Result<Self> {
        validate_dimensions(dimensions, "bitmap font page")?;
        let expected = checked_pixel_len(dimensions)?;
        if indices.len() != expected {
            anyhow::bail!(
                "bitmap font page {} index buffer has {} bytes, expected {expected} for {}x{}",
                id.raw(),
                indices.len(),
                dimensions.x,
                dimensions.y
            );
        }
        if let Some(index) = indices
            .iter()
            .copied()
            .find(|index| *index as usize >= palette.len())
        {
            anyhow::bail!(
                "bitmap font page {} references palette index {index}, but palette has {} colors",
                id.raw(),
                palette.len()
            );
        }
        if let BitmapFontColorMode::PaletteLookup { mask } = color_mode {
            return Ok(Self {
                id,
                dimensions,
                rgba: Arc::from(Vec::new().into_boxed_slice()),
                alpha: AlphaMode::Straight,
                lookup: Some(PaletteLookupPage {
                    indices: Arc::from(indices.into_boxed_slice()),
                    palette,
                    mask,
                }),
                revision: 1,
            });
        }
        let rgba_len = expected
            .checked_mul(4)
            .ok_or_else(|| anyhow::anyhow!("bitmap font page RGBA byte length overflows"))?;
        let mut rgba = vec![0; rgba_len];
        for (offset, index) in indices.into_iter().enumerate() {
            let base = offset * 4;
            if color_mode.mask() == MaskPolicy::Index0Transparent && index == 0 {
                continue;
            }
            let color = palette.colors()[index as usize];
            rgba[base] = color_channel_to_u8(color.r);
            rgba[base + 1] = color_channel_to_u8(color.g);
            rgba[base + 2] = color_channel_to_u8(color.b);
            rgba[base + 3] = color_channel_to_u8(color.a);
        }
        Ok(Self::from_rgba_unchecked(
            id,
            dimensions,
            rgba,
            AlphaMode::Straight,
        ))
    }

    /// A page of straight-alpha RGBA8 pixels.
    pub fn rgba(id: BitmapFontPageId, dimensions: UVec2, rgba: Vec<u8>) -> Result<Self> {
        Self::rgba_with_alpha(id, dimensions, rgba, AlphaMode::Straight)
    }

    /// A page of RGBA8 pixels whose colors are already multiplied by their
    /// alpha (`AlphaMode::Premultiplied`). Sampled linearly, a glyph's
    /// transparent texels then add nothing to the colors beside them.
    pub fn premultiplied_rgba(
        id: BitmapFontPageId,
        dimensions: UVec2,
        rgba: Vec<u8>,
    ) -> Result<Self> {
        Self::rgba_with_alpha(id, dimensions, rgba, AlphaMode::Premultiplied)
    }

    fn rgba_with_alpha(
        id: BitmapFontPageId,
        dimensions: UVec2,
        rgba: Vec<u8>,
        alpha: AlphaMode,
    ) -> Result<Self> {
        validate_dimensions(dimensions, "bitmap font page")?;
        let expected = checked_pixel_len(dimensions)?
            .checked_mul(4)
            .ok_or_else(|| anyhow::anyhow!("bitmap font page RGBA byte length overflows"))?;
        if rgba.len() != expected {
            anyhow::bail!(
                "bitmap font page {} RGBA buffer has {} bytes, expected {expected} for {}x{}",
                id.raw(),
                rgba.len(),
                dimensions.x,
                dimensions.y
            );
        }
        Ok(Self::from_rgba_unchecked(id, dimensions, rgba, alpha))
    }

    fn from_rgba_unchecked(
        id: BitmapFontPageId,
        dimensions: UVec2,
        rgba: Vec<u8>,
        alpha: AlphaMode,
    ) -> Self {
        Self {
            id,
            dimensions,
            rgba: Arc::from(rgba.into_boxed_slice()),
            alpha,
            lookup: None,
            revision: 1,
        }
    }

    pub fn id(&self) -> BitmapFontPageId {
        self.id
    }

    pub fn dimensions(&self) -> UVec2 {
        self.dimensions
    }

    /// The page's RGBA pixels. Empty for a page drawn by palette lookup,
    /// whose pixels are `indices`.
    pub fn rgba_pixels(&self) -> &[u8] {
        &self.rgba
    }

    /// Whether the page's RGBA pixels are straight or premultiplied.
    pub fn alpha_mode(&self) -> AlphaMode {
        self.alpha
    }

    /// The page's palette indices, one byte per pixel, when it is drawn by
    /// palette lookup (`BitmapFontColorMode::palette_lookup`).
    pub fn indices(&self) -> Option<&[u8]> {
        self.lookup.as_ref().map(|lookup| &*lookup.indices)
    }

    pub(crate) fn palette_lookup(&self) -> Option<&PaletteLookupPage> {
        self.lookup.as_ref()
    }

    pub(crate) fn pixels_arc(&self) -> Arc<[u8]> {
        Arc::clone(&self.rgba)
    }

    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }
}

impl fmt::Debug for BitmapFontPageData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BitmapFontPageData")
            .field("id", &self.id)
            .field("dimensions", &self.dimensions)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone)]
pub struct BitmapFontData {
    metrics: BitmapFontMetrics,
    default_advance_px: f32,
    space_advance_px: f32,
    pages: Vec<BitmapFontPageData>,
    pages_by_id: HashMap<BitmapFontPageId, usize>,
    /// Glyphs of ASCII characters by code, which text mostly is: looked up
    /// for every letter drawn or measured, and hashing a character costs
    /// far more than indexing on 32-bit ARM.
    ascii_glyphs: Vec<Option<BitmapGlyph>>,
    /// Every other glyph.
    glyphs: HashMap<char, BitmapGlyph>,
    revision: u64,
}

/// Characters below this are ASCII.
const ASCII_CHARACTERS: usize = 128;

impl BitmapFontData {
    pub fn builder(metrics: BitmapFontMetrics) -> BitmapFontDataBuilder {
        BitmapFontDataBuilder {
            metrics,
            default_advance_px: None,
            space_advance_px: None,
            pages: Vec::new(),
            glyphs: Vec::new(),
            duplicate_policy: DuplicateGlyphPolicy::Reject,
        }
    }

    pub fn metrics(&self) -> BitmapFontMetrics {
        self.metrics
    }

    pub fn native_glyph_height_px(&self) -> u32 {
        self.metrics.native_height_px()
    }

    pub(crate) fn default_advance_px(&self) -> f32 {
        self.default_advance_px
    }

    pub(crate) fn space_advance_px(&self) -> f32 {
        self.space_advance_px
    }

    pub(crate) fn glyph(&self, ch: char) -> Option<&BitmapGlyph> {
        match self.ascii_glyphs.get(ch as usize) {
            Some(glyph) => glyph.as_ref(),
            None => self.glyphs.get(&ch),
        }
    }

    pub(crate) fn page(&self, id: BitmapFontPageId) -> Option<&BitmapFontPageData> {
        self.pages_by_id
            .get(&id)
            .and_then(|index| self.pages.get(*index))
    }

    pub(crate) fn pages(&self) -> &[BitmapFontPageData] {
        &self.pages
    }

    pub(crate) fn line_height_px(&self) -> f32 {
        self.metrics.native_height_px() as f32 + self.metrics.line_gap()
    }

    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }

    /// The mask every palette is drawn with, when some of the font's pages
    /// are drawn by palette lookup. `build` checks that those pages agree.
    pub(crate) fn palette_lookup_mask(&self) -> Option<MaskPolicy> {
        self.pages
            .iter()
            .find_map(|page| page.palette_lookup())
            .map(|lookup| lookup.mask)
    }
}

#[derive(Debug, Clone)]
pub struct BitmapFontDataBuilder {
    metrics: BitmapFontMetrics,
    default_advance_px: Option<f32>,
    space_advance_px: Option<f32>,
    pages: Vec<BitmapFontPageData>,
    glyphs: Vec<BitmapGlyph>,
    duplicate_policy: DuplicateGlyphPolicy,
}

impl BitmapFontDataBuilder {
    pub fn default_advance_px(mut self, advance: f32) -> Self {
        self.default_advance_px = Some(advance);
        self
    }

    pub fn space_advance_px(mut self, advance: f32) -> Self {
        self.space_advance_px = Some(advance);
        self
    }

    pub fn page(mut self, page: BitmapFontPageData) -> Self {
        self.pages.push(page);
        self
    }

    pub fn glyph(mut self, glyph: BitmapGlyph) -> Self {
        self.glyphs.push(glyph);
        self
    }

    pub fn duplicate_glyphs(mut self, policy: DuplicateGlyphPolicy) -> Self {
        self.duplicate_policy = policy;
        self
    }

    pub fn build(self) -> Result<BitmapFontData> {
        self.metrics.validate()?;
        let default_advance_px = self
            .default_advance_px
            .ok_or_else(|| anyhow::anyhow!("bitmap font default advance is missing"))?;
        if !default_advance_px.is_finite() {
            anyhow::bail!("bitmap font default advance must be finite");
        }
        let space_advance_px = self.space_advance_px.unwrap_or(default_advance_px);
        if !space_advance_px.is_finite() {
            anyhow::bail!("bitmap font space advance must be finite");
        }
        if self.pages.is_empty() {
            anyhow::bail!("bitmap font must contain at least one page");
        }
        // A text item chooses one palette for all its palette-lookup letters,
        // so those pages share one mask. The font's other pages are RGBA,
        // drawn from their own pixels in the same text.
        let mut lookup_masks = self
            .pages
            .iter()
            .filter_map(|page| page.palette_lookup().map(|lookup| lookup.mask));
        if let Some(first_mask) = lookup_masks.next() {
            if lookup_masks.any(|mask| mask != first_mask) {
                anyhow::bail!("bitmap font palette-lookup pages must all use the same mask");
            }
        }
        let mut pages_by_id = HashMap::new();
        let mut page_refs = HashMap::new();
        for (index, page) in self.pages.iter().enumerate() {
            if pages_by_id.insert(page.id, index).is_some() {
                anyhow::bail!("duplicate bitmap font page id {}", page.id.raw());
            }
            page_refs.insert(page.id, page.clone());
        }
        let mut glyphs = HashMap::new();
        for glyph in self.glyphs {
            glyph.validate(&page_refs)?;
            match (glyphs.contains_key(&glyph.ch), self.duplicate_policy) {
                (true, DuplicateGlyphPolicy::Reject) => {
                    anyhow::bail!("duplicate bitmap glyph '{}'", glyph.ch);
                }
                (true, DuplicateGlyphPolicy::KeepFirst) => {}
                (true, DuplicateGlyphPolicy::Replace) | (false, _) => {
                    glyphs.insert(glyph.ch, glyph);
                }
            }
        }
        let mut ascii_glyphs = vec![None; ASCII_CHARACTERS];
        glyphs.retain(|&ch, glyph| match ascii_glyphs.get_mut(ch as usize) {
            Some(slot) => {
                *slot = Some(glyph.clone());
                false
            }
            None => true,
        });
        Ok(BitmapFontData {
            metrics: self.metrics,
            default_advance_px,
            space_advance_px,
            pages: self.pages,
            pages_by_id,
            ascii_glyphs,
            glyphs,
            revision: 1,
        })
    }
}

fn validate_dimensions(dimensions: UVec2, label: &str) -> Result<()> {
    if dimensions.x == 0 || dimensions.y == 0 {
        anyhow::bail!("{label} width and height must be non-zero");
    }
    checked_pixel_len(dimensions)?;
    Ok(())
}

fn checked_pixel_len(dimensions: UVec2) -> Result<usize> {
    let pixels = dimensions
        .x
        .checked_mul(dimensions.y)
        .ok_or_else(|| anyhow::anyhow!("bitmap font page pixel count overflows"))?;
    usize::try_from(pixels).map_err(|_| anyhow::anyhow!("bitmap font page is too large"))
}

fn color_channel_to_u8(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{uvec2, vec2, Color};

    fn palette() -> Palette {
        Palette::from_colors([Color::rgba(0.0, 0.0, 0.0, 1.0), Color::rgb(1.0, 0.0, 0.0)]).unwrap()
    }

    fn page() -> BitmapFontPageData {
        BitmapFontPageData::indexed(
            BitmapFontPageId::new(7),
            uvec2(2, 2),
            vec![0, 1, 1, 0],
            palette(),
            BitmapFontColorMode::preserve_palette(MaskPolicy::Index0Transparent),
        )
        .unwrap()
    }

    #[test]
    fn indexed_pages_preserve_palette_and_mask_index_zero() {
        let page = page();
        assert_eq!(
            page.rgba_pixels(),
            &[0, 0, 0, 0, 255, 0, 0, 255, 255, 0, 0, 255, 0, 0, 0, 0]
        );
    }

    #[test]
    fn rejects_invalid_page_lengths_and_palette_indices() {
        assert!(BitmapFontPageData::indexed(
            BitmapFontPageId::new(0),
            uvec2(2, 2),
            vec![0, 1],
            palette(),
            BitmapFontColorMode::preserve_palette(MaskPolicy::Opaque),
        )
        .is_err());
        assert!(BitmapFontPageData::indexed(
            BitmapFontPageId::new(0),
            uvec2(1, 1),
            vec![3],
            palette(),
            BitmapFontColorMode::preserve_palette(MaskPolicy::Opaque),
        )
        .is_err());
    }

    #[test]
    fn validates_glyph_pages_rects_and_duplicate_policy() {
        let metrics = BitmapFontMetrics::native_glyph_height_px(8);
        let good = BitmapGlyph::new('A')
            .page(BitmapFontPageId::new(7))
            .source_rect(BitmapGlyphRect::xywh(0, 0, 1, 1).unwrap())
            .offset_px(vec2(0.0, 0.0))
            .advance_px(6.0);
        let data = BitmapFontData::builder(metrics)
            .default_advance_px(5.0)
            .space_advance_px(4.0)
            .page(page())
            .glyph(good.clone())
            .build()
            .unwrap();
        assert_eq!(data.native_glyph_height_px(), 8);
        assert_eq!(data.space_advance_px(), 4.0);

        assert!(BitmapFontData::builder(metrics)
            .default_advance_px(5.0)
            .page(page())
            .glyph(good.clone())
            .glyph(good)
            .duplicate_glyphs(DuplicateGlyphPolicy::Reject)
            .build()
            .is_err());
    }

    #[test]
    fn rejects_zero_metrics_and_out_of_bounds_rects() {
        assert!(
            BitmapFontData::builder(BitmapFontMetrics::native_glyph_height_px(0))
                .default_advance_px(5.0)
                .page(page())
                .build()
                .is_err()
        );
        assert!(
            BitmapFontData::builder(BitmapFontMetrics::native_glyph_height_px(8))
                .default_advance_px(5.0)
                .page(page())
                .glyph(
                    BitmapGlyph::new('A')
                        .page(BitmapFontPageId::new(7))
                        .source_rect(BitmapGlyphRect::xywh(1, 1, 2, 2).unwrap())
                        .advance_px(6.0),
                )
                .build()
                .is_err()
        );
    }
}
