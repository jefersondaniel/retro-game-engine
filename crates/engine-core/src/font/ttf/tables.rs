//! The tables text is laid out with every frame, read once when a face is
//! opened: which glyph draws each character, and kerning pairs.

use std::collections::HashMap;

use skrifa::raw::tables::cmap::PlatformId;
use skrifa::raw::tables::kern::{Subtable3, SubtableKind};
use skrifa::raw::TableProvider;
use skrifa::{FontRef, GlyphId};

/// The Windows platform's encodings whose codes are Unicode or, for symbol
/// fonts, private-use codes: 0 symbol, 1 Unicode BMP, 10 full Unicode.
const WINDOWS_UNICODE_ENCODINGS: [u16; 3] = [0, 1, 10];

/// Every character the face's Unicode and Windows character maps give a
/// glyph, in formats 4, 6, 10, 12 and 13. Where two maps disagree, the later
/// one in the font wins. Macintosh maps are left out: their codes are
/// Mac Roman bytes, not characters.
pub(super) fn character_map(font: &FontRef<'_>) -> HashMap<char, GlyphId> {
    let mut characters = HashMap::new();
    let Ok(cmap) = font.cmap() else {
        return characters;
    };
    for record in cmap.encoding_records() {
        let unicode = match record.platform_id() {
            PlatformId::Unicode => true,
            PlatformId::Windows => WINDOWS_UNICODE_ENCODINGS.contains(&record.encoding_id()),
            _ => false,
        };
        let Ok(subtable) = record.subtable(cmap.offset_data()) else {
            continue;
        };
        if !unicode {
            continue;
        }
        for (codepoint, glyph) in subtable.iter() {
            if glyph == GlyphId::NOTDEF {
                continue;
            }
            if let Some(ch) = char::from_u32(codepoint) {
                characters.insert(ch, glyph);
            }
        }
    }
    characters
}

/// The face's horizontal kerning: the first horizontal subtable of its
/// `kern` table that lists pairs (format 0) or kerns by glyph class
/// (format 3). Fonts that kern only through `GPOS` have none here: text isn't
/// shaped, so it isn't kerned through `GPOS` either.
pub(super) enum Kerning {
    None,
    /// Adjustments in font units, keyed by left glyph in the high half and
    /// right glyph in the low one.
    Pairs(HashMap<u32, i16>),
    Classes(ClassKerning),
}

/// Format 3: each glyph has a left and a right class, and a table indexed by
/// both picks an adjustment.
pub(super) struct ClassKerning {
    left_classes: Vec<u8>,
    right_classes: Vec<u8>,
    left_class_count: u8,
    right_class_count: u8,
    indices: Vec<u8>,
    values: Vec<i16>,
}

impl Kerning {
    pub(super) fn read(font: &FontRef<'_>) -> Self {
        let Ok(kern) = font.kern() else {
            return Self::None;
        };
        for subtable in kern.subtables().flatten() {
            if !subtable.is_horizontal() {
                continue;
            }
            match subtable.kind() {
                Ok(SubtableKind::Format0(list)) => {
                    let pairs = list
                        .pairs()
                        .iter()
                        .map(|pair| {
                            let key = (u32::from(pair.left().to_u16()) << 16)
                                | u32::from(pair.right().to_u16());
                            (key, pair.value())
                        })
                        .collect();
                    return Self::Pairs(pairs);
                }
                Ok(SubtableKind::Format3(classes)) => {
                    return Self::Classes(ClassKerning::read(&classes));
                }
                _ => {}
            }
        }
        Self::None
    }

    /// The adjustment between `left` and `right`, in font units.
    pub(super) fn get(&self, left: GlyphId, right: GlyphId) -> Option<i16> {
        match self {
            Self::None => None,
            Self::Pairs(pairs) => {
                let key = (left.to_u32() << 16) | (right.to_u32() & 0xFFFF);
                pairs.get(&key).copied()
            }
            Self::Classes(classes) => classes.get(left, right),
        }
    }
}

impl ClassKerning {
    fn read(table: &Subtable3<'_>) -> Self {
        Self {
            left_classes: table.left_class().to_vec(),
            right_classes: table.right_class().to_vec(),
            left_class_count: table.left_class_count(),
            right_class_count: table.right_class_count(),
            indices: table.kern_index().to_vec(),
            values: table.kern_value().iter().map(|value| value.get()).collect(),
        }
    }

    fn get(&self, left: GlyphId, right: GlyphId) -> Option<i16> {
        let left_class = *self.left_classes.get(left.to_u32() as usize)?;
        let right_class = *self.right_classes.get(right.to_u32() as usize)?;
        if left_class > self.left_class_count || right_class > self.right_class_count {
            return None;
        }
        let index = usize::from(left_class) * usize::from(self.right_class_count)
            + usize::from(right_class);
        let value = *self.indices.get(index)?;
        self.values.get(usize::from(value)).copied()
    }
}
