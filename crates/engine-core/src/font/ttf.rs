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
use skrifa::raw::tables::kern::SubtableKind;
use skrifa::raw::TableProvider;
use skrifa::{FontRef, GlyphId, MetadataProvider};

use crate::Result;

mod outline;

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
            smoothing: FontSmoothing::default(),
        })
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

    pub(crate) fn face(&self) -> &TrueTypeFace {
        &self.face
    }
}

impl fmt::Debug for TtfFontData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TtfFontData")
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
    /// The pairs of the first horizontal kerning table of the `kern` table,
    /// keyed by left glyph in the high half and right glyph in the low one.
    kerning: HashMap<u32, i16>,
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
        let glyphs = font
            .charmap()
            .mappings()
            .filter_map(|(codepoint, id)| char::from_u32(codepoint).map(|ch| (ch, mapped(id))))
            .collect();
        Ok(Self {
            missing: mapped(GlyphId::NOTDEF),
            kerning: horizontal_kerning(&font),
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

    fn glyph(&self, ch: char) -> MappedGlyph {
        self.glyphs.get(&ch).copied().unwrap_or(self.missing)
    }

    /// Whether the face has a glyph of its own for `ch`.
    pub(crate) fn has_glyph(&self, ch: char) -> bool {
        self.glyphs.contains_key(&ch)
    }

    /// How far `ch` moves the pen at `font_size`.
    pub(crate) fn advance_width(&self, ch: char, font_size: f32) -> f32 {
        self.glyph(ch).advance * self.scale(font_size)
    }

    /// How much closer, or further when positive, `right` stands to `left`
    /// at `font_size`, if the font kerns that pair.
    pub(crate) fn horizontal_kern(&self, left: char, right: char, font_size: f32) -> Option<f32> {
        let key = (self.glyph(left).id.to_u32() << 16) | (self.glyph(right).id.to_u32() & 0xFFFF);
        self.kerning
            .get(&key)
            .map(|&value| f32::from(value) * self.scale(font_size))
    }

    pub(crate) fn line_metrics(&self, font_size: f32) -> FaceLineMetrics {
        let scale = self.scale(font_size);
        FaceLineMetrics {
            ascent: self.ascent * scale,
            descent: self.descent * scale,
            new_line_size: (self.ascent - self.descent + self.line_gap) * scale,
        }
    }

    /// Where `ch`'s pixels lie at `font_size`, without drawing them.
    pub(crate) fn metrics(&self, ch: char, font_size: f32) -> GlyphMetrics {
        let glyph = self.glyph(ch);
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

    /// `ch` drawn at `font_size`: its metrics, and how much of each of its
    /// pixels it covers, from 0 to 255, row by row from the top.
    pub(crate) fn rasterize(&self, ch: char, font_size: f32) -> (GlyphMetrics, Vec<u8>) {
        let glyph = self.glyph(ch);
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

/// The pairs of the first horizontal list of kerning pairs (format 0) in the
/// font's `kern` table. Fonts that kern only through `GPOS` have none here:
/// text isn't shaped, so it isn't kerned through `GPOS` either.
fn horizontal_kerning(font: &FontRef<'_>) -> HashMap<u32, i16> {
    let mut pairs = HashMap::new();
    let Ok(kern) = font.kern() else {
        return pairs;
    };
    for subtable in kern.subtables().flatten() {
        if !subtable.is_horizontal() {
            continue;
        }
        if let Ok(SubtableKind::Format0(list)) = subtable.kind() {
            for pair in list.pairs() {
                let key =
                    (u32::from(pair.left().to_u16()) << 16) | u32::from(pair.right().to_u16());
                pairs.insert(key, pair.value());
            }
            break;
        }
    }
    pairs
}
