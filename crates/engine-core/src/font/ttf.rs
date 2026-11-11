//! Parsed TrueType font payloads.
//!
//! This module is the TTF-specific half of the public font facade. It keeps
//! the font reader out of the bitmap font data model while preserving the
//! existing `TtfFontData::from_bytes` constructor and renderer call sites.
//! TrueType collections (`.ttc`) hold several faces; `from_collection` picks
//! one, and the built-in loader takes the first.
//!
//! Opening a font reads only what laying out text needs on every frame: which
//! glyph draws each character, how far each glyph moves the pen, kerning
//! pairs and line metrics. A glyph's outline is read from the file when the
//! glyph is first drawn at a size, so a font of tens of thousands of glyphs,
//! such as a Japanese one, costs about its file size, however many glyphs it
//! has (`crates/engine-core/src/font/ttf/outline.rs`).

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use skrifa::instance::{LocationRef, Size};
use skrifa::raw::TableProvider;
use skrifa::{FontRef, GlyphId, MetadataProvider};

use crate::Result;

mod outline;
mod tables;

use tables::{character_map, Kerning};

/// How a TrueType font's letter edges are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FontSmoothing {
    /// Edge pixels are partly transparent, by how much of each the letter's
    /// outline covers.
    #[default]
    AntiAliased,
    /// Every pixel is either fully drawn or not drawn: hard edges, as old
    /// games and pixel-art text draw them.
    None,
}

#[derive(Clone)]
pub struct TtfFontData {
    face: Arc<TrueTypeFace>,
    /// Faces that draw the characters `face` lacks, searched in order.
    fallbacks: Arc<[Arc<TrueTypeFace>]>,
    smoothing: FontSmoothing,
}

impl TtfFontData {
    /// Parse a TrueType font, or the first face of a TrueType collection.
    pub fn from_bytes(bytes: impl AsRef<[u8]>) -> Result<Self> {
        Self::from_collection(bytes, 0)
    }

    /// Parse face `face_index` (from 0) of a TrueType collection (`.ttc`).
    /// A plain `.ttf` file has only face 0.
    pub fn from_collection(bytes: impl AsRef<[u8]>, face_index: u32) -> Result<Self> {
        Self::from_file(FontFile::Owned(Arc::from(bytes.as_ref())), face_index)
    }

    /// Parse a font compiled into the program, such as one included with
    /// `include_bytes!`, without copying it: its glyphs are read from the
    /// program's own data.
    pub fn from_static(bytes: &'static [u8]) -> Result<Self> {
        Self::from_file(FontFile::Static(bytes), 0)
    }

    fn from_file(file: FontFile, face_index: u32) -> Result<Self> {
        let face = TrueTypeFace::new(file, face_index).map_err(|error| {
            anyhow::anyhow!("failed to parse TrueType font face {face_index}: {error}")
        })?;
        Ok(Self {
            face: Arc::new(face),
            fallbacks: Arc::from([]),
            smoothing: FontSmoothing::default(),
        })
    }

    /// Draw the characters this font has no glyph for with `fallback`, at
    /// the same size and on the same baseline, after any fallbacks added
    /// before. `fallback`'s own fallbacks follow it. Lines keep this font's
    /// height, ascent and smoothing, kerning applies only between two
    /// letters of one face, and a character no face has draws this font's
    /// missing glyph. Faces are shared, not copied: one parsed fallback can
    /// serve many fonts.
    pub fn with_fallback(mut self, fallback: &TtfFontData) -> Self {
        let mut faces: Vec<Arc<TrueTypeFace>> = self.fallbacks.to_vec();
        for face in std::iter::once(&fallback.face).chain(fallback.fallbacks.iter()) {
            let known =
                Arc::ptr_eq(face, &self.face) || faces.iter().any(|known| Arc::ptr_eq(known, face));
            if !known {
                faces.push(face.clone());
            }
        }
        self.fallbacks = Arc::from(faces);
        self
    }

    /// Draw the font's letters with `smoothing`. A font keeps it for life:
    /// to draw the same file both ways, create two fonts.
    pub fn smoothing(mut self, smoothing: FontSmoothing) -> Self {
        self.smoothing = smoothing;
        self
    }

    pub fn font_smoothing(&self) -> FontSmoothing {
        self.smoothing
    }

    /// The face that draws `ch` and its glyph there: this font's when it
    /// has one, else the first fallback's that does, else this font's missing
    /// glyph. One map lookup when this font has the character, as it mostly
    /// does: text is measured and drawn every frame.
    fn resolve(&self, ch: char) -> (&TrueTypeFace, MappedGlyph) {
        if let Some(glyph) = self.face.lookup(ch) {
            return (&self.face, glyph);
        }
        self.fallbacks
            .iter()
            .find_map(|face| face.lookup(ch).map(|glyph| (face.as_ref(), glyph)))
            .unwrap_or((&self.face, self.face.missing))
    }

    /// Whether this font or one of its fallbacks has a glyph for `ch`: one
    /// map lookup per face. A game can ask it once of the text it will
    /// write, to tell whether a fallback is needed before loading one.
    pub fn has_glyph(&self, ch: char) -> bool {
        self.face.lookup(ch).is_some()
            || self.fallbacks.iter().any(|face| face.lookup(ch).is_some())
    }

    /// How far `ch` moves the pen at `font_size`.
    pub(crate) fn advance_width(&self, ch: char, font_size: f32) -> f32 {
        let (face, glyph) = self.resolve(ch);
        glyph.advance * face.scale(font_size)
    }

    /// How much closer, or further when positive, `right` stands to `left`
    /// at `font_size`: only when one face draws both and kerns that pair.
    pub(crate) fn horizontal_kern(&self, left: char, right: char, font_size: f32) -> Option<f32> {
        let (face, left) = self.resolve(left);
        let (right_face, right) = self.resolve(right);
        if !std::ptr::eq(face, right_face) {
            return None;
        }
        face.horizontal_kern(left, right, font_size)
    }

    /// This font's line metrics: fallbacks never change a line's height.
    pub(crate) fn line_metrics(&self, font_size: f32) -> FaceLineMetrics {
        self.face.line_metrics(font_size)
    }

    /// Where `ch`'s pixels lie at `font_size`, without drawing them.
    pub(crate) fn metrics(&self, ch: char, font_size: f32) -> GlyphMetrics {
        let (face, glyph) = self.resolve(ch);
        face.metrics(glyph, font_size)
    }

    /// `ch` drawn at `font_size`: its metrics, and how much of each of its
    /// pixels it covers, from 0 to 255, row by row from the top.
    pub(crate) fn rasterize(&self, ch: char, font_size: f32) -> (GlyphMetrics, Vec<u8>) {
        let (face, glyph) = self.resolve(ch);
        face.rasterize(glyph, font_size)
    }
}

impl fmt::Debug for TtfFontData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TtfFontData")
            .field("fallbacks", &self.fallbacks.len())
            .field("smoothing", &self.smoothing)
            .finish_non_exhaustive()
    }
}

/// A font file's bytes: copied from what the game gave, or the program's own.
enum FontFile {
    Owned(Arc<[u8]>),
    Static(&'static [u8]),
}

impl FontFile {
    fn bytes(&self) -> &[u8] {
        match self {
            Self::Owned(bytes) => bytes,
            Self::Static(bytes) => bytes,
        }
    }
}

/// The glyph a character draws with, and how far it moves the pen, in font
/// units.
#[derive(Clone, Copy)]
struct MappedGlyph {
    id: GlyphId,
    advance: f32,
}

/// Distances of a font's lines, in pixels at a size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FaceLineMetrics {
    /// From the baseline up to the top of the tallest letters.
    pub(crate) ascent: f32,
    /// From the baseline down to the bottom of the lowest letters: negative.
    pub(crate) descent: f32,
    /// From one line's baseline to the next: ascent less descent, plus the
    /// font's line gap.
    pub(crate) new_line_size: f32,
}

/// Where a glyph's pixels lie and how far it moves the pen, at a size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct GlyphMetrics {
    /// The left of its pixels, from the pen, rounded down to a whole pixel.
    pub(crate) xmin: i32,
    /// The bottom of its pixels, from the baseline upwards, rounded down.
    pub(crate) ymin: i32,
    /// Its pixels' columns and rows: none for a glyph without an outline,
    /// such as a space.
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) advance_width: f32,
}

/// One face of a TrueType or OpenType file, ready to lay out text.
pub(crate) struct TrueTypeFace {
    file: FontFile,
    face_index: u32,
    units_per_em: f32,
    /// Ascent, descent and line gap in font units, chosen as FreeType chooses
    /// them.
    ascent: f32,
    descent: f32,
    line_gap: f32,
    /// Every character the face maps, read once: text is laid out every
    /// frame, and a lookup here is cheaper than one in the file.
    glyphs: HashMap<char, MappedGlyph>,
    /// The glyph drawn for a character the face lacks.
    missing: MappedGlyph,
    kerning: Kerning,
}

impl TrueTypeFace {
    fn new(file: FontFile, face_index: u32) -> std::result::Result<Self, String> {
        let font =
            FontRef::from_index(file.bytes(), face_index).map_err(|error| error.to_string())?;
        let units_per_em = font
            .head()
            .map_err(|error| error.to_string())?
            .units_per_em();
        if units_per_em == 0 {
            return Err("the font has no units per em".to_string());
        }
        let metrics = font.metrics(Size::unscaled(), LocationRef::default());
        let glyph_metrics = font.glyph_metrics(Size::unscaled(), LocationRef::default());
        let mapped = |id: GlyphId| MappedGlyph {
            id,
            advance: glyph_metrics.advance_width(id).unwrap_or(0.0),
        };
        let glyphs = character_map(&font)
            .into_iter()
            .map(|(ch, id)| (ch, mapped(id)))
            .collect();
        Ok(Self {
            missing: mapped(GlyphId::NOTDEF),
            kerning: Kerning::read(&font),
            glyphs,
            units_per_em: f32::from(units_per_em),
            ascent: metrics.ascent,
            descent: metrics.descent,
            line_gap: metrics.leading,
            face_index,
            file,
        })
    }

    /// The face read again from its file, to draw an outline.
    fn font(&self) -> Option<FontRef<'_>> {
        FontRef::from_index(self.file.bytes(), self.face_index).ok()
    }

    /// Font units to pixels at `font_size`, the size of an em in pixels.
    fn scale(&self, font_size: f32) -> f32 {
        font_size / self.units_per_em
    }

    /// The glyph the face has of its own for `ch`.
    fn lookup(&self, ch: char) -> Option<MappedGlyph> {
        self.glyphs.get(&ch).copied()
    }

    /// The kerning of a pair of the face's glyphs at `font_size`, if any.
    fn horizontal_kern(
        &self,
        left: MappedGlyph,
        right: MappedGlyph,
        font_size: f32,
    ) -> Option<f32> {
        self.kerning
            .get(left.id, right.id)
            .map(|value| f32::from(value) * self.scale(font_size))
    }

    fn line_metrics(&self, font_size: f32) -> FaceLineMetrics {
        let scale = self.scale(font_size);
        FaceLineMetrics {
            ascent: self.ascent * scale,
            descent: self.descent * scale,
            new_line_size: (self.ascent - self.descent + self.line_gap) * scale,
        }
    }

    /// Where `glyph`'s pixels lie at `font_size`, without drawing them.
    fn metrics(&self, glyph: MappedGlyph, font_size: f32) -> GlyphMetrics {
        let advance_width = glyph.advance * self.scale(font_size);
        self.font()
            .and_then(|font| outline::pixel_box(&font, glyph.id, self.scale(font_size)))
            .map(|pixels| pixels.metrics(advance_width))
            .unwrap_or(GlyphMetrics {
                xmin: 0,
                ymin: 0,
                width: 0,
                height: 0,
                advance_width,
            })
    }

    /// `glyph` drawn at `font_size`, as [`TtfFontData::rasterize`] says.
    fn rasterize(&self, glyph: MappedGlyph, font_size: f32) -> (GlyphMetrics, Vec<u8>) {
        let scale = self.scale(font_size);
        let advance_width = glyph.advance * scale;
        match self
            .font()
            .and_then(|font| outline::rasterize(&font, glyph.id, scale))
        {
            Some((pixels, coverage)) => (pixels.metrics(advance_width), coverage),
            None => (
                GlyphMetrics {
                    xmin: 0,
                    ymin: 0,
                    width: 0,
                    height: 0,
                    advance_width,
                },
                Vec::new(),
            ),
        }
    }
}
