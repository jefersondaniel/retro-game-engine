//! Character maps and kerning tables read as before ADR 0072: a font is
//! rebuilt here with one table replaced, so each format is tested alone.

use skrifa::MetadataProvider;

use super::*;

const KENNEY_FUTURE: &[u8] =
    include_bytes!("../../../../examples/assets/kenney-fonts/Fonts/Kenney Future.ttf");

/// The printable ASCII characters, which a format-6 map lists in a row.
const FIRST_PRINTABLE: u16 = 0x20;
const PRINTABLE_COUNT: u16 = 95;

/// The font's tables, by tag, as stored.
fn tables(font: &[u8]) -> Vec<([u8; 4], Vec<u8>)> {
    let read_u16 = |at: usize| u16::from_be_bytes([font[at], font[at + 1]]);
    let read_u32 = |at: usize| u32::from_be_bytes(font[at..at + 4].try_into().unwrap());
    let count = usize::from(read_u16(4));
    (0..count)
        .map(|index| {
            let record = 12 + index * 16;
            let tag: [u8; 4] = font[record..record + 4].try_into().unwrap();
            let offset = read_u32(record + 8) as usize;
            let length = read_u32(record + 12) as usize;
            (tag, font[offset..offset + length].to_vec())
        })
        .collect()
}

/// A font file holding `tables`, in tag order, each at a 4-byte boundary.
/// Checksums are left at zero: the reader doesn't check them.
fn font_file(mut tables: Vec<([u8; 4], Vec<u8>)>) -> Vec<u8> {
    tables.sort_by_key(|(tag, _)| *tag);
    let count = tables.len() as u16;
    let mut file = Vec::new();
    file.extend_from_slice(&0x0001_0000_u32.to_be_bytes());
    file.extend_from_slice(&count.to_be_bytes());
    file.extend_from_slice(&[0; 6]);
    let mut offset = 12 + tables.len() * 16;
    let mut data = Vec::new();
    for (tag, table) in &tables {
        file.extend_from_slice(tag);
        file.extend_from_slice(&0_u32.to_be_bytes());
        file.extend_from_slice(&(offset as u32).to_be_bytes());
        file.extend_from_slice(&(table.len() as u32).to_be_bytes());
        data.extend_from_slice(table);
        let padding = (4 - table.len() % 4) % 4;
        data.extend(std::iter::repeat_n(0, padding));
        offset += table.len() + padding;
    }
    file.extend_from_slice(&data);
    file
}

/// The font with `tag` replaced by `table`, or added.
fn with_table(tag: &[u8; 4], table: Vec<u8>) -> Vec<u8> {
    let mut tables: Vec<_> = tables(KENNEY_FUTURE)
        .into_iter()
        .filter(|(existing, _)| existing != tag)
        .collect();
    tables.push((*tag, table));
    font_file(tables)
}

/// The glyph the original font draws `ch` with.
fn glyph(ch: char) -> u16 {
    let font = skrifa::FontRef::new(KENNEY_FUTURE).unwrap();
    font.charmap().map(ch).unwrap().to_u32() as u16
}

fn be16(values: &[u16]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| value.to_be_bytes())
        .collect()
}

#[test]
fn a_trimmed_character_map_format_6_maps_its_characters() -> Result<()> {
    let glyphs: Vec<u16> = (FIRST_PRINTABLE..FIRST_PRINTABLE + PRINTABLE_COUNT)
        .map(|code| glyph(char::from_u32(u32::from(code)).unwrap()))
        .collect();
    let mut subtable = be16(&[
        6,
        10 + 2 * PRINTABLE_COUNT,
        0,
        FIRST_PRINTABLE,
        PRINTABLE_COUNT,
    ]);
    subtable.extend(be16(&glyphs));
    // One encoding record, Windows Unicode BMP (3, 1), right after the header.
    let mut cmap = be16(&[0, 1, 3, 1]);
    cmap.extend_from_slice(&12_u32.to_be_bytes());
    cmap.extend(subtable);

    let original = TtfFontData::from_bytes(KENNEY_FUTURE)?;
    let trimmed = TtfFontData::from_bytes(with_table(b"cmap", cmap))?;
    for ch in ['A', 'z', '~', ' '] {
        assert!(trimmed.face().has_glyph(ch), "{ch:?}");
        assert_eq!(
            trimmed.face().advance_width(ch, 24.0),
            original.face().advance_width(ch, 24.0)
        );
    }
    assert!(!trimmed.face().has_glyph('é'), "outside the map");
    Ok(())
}

#[test]
fn kerning_by_glyph_class_format_3_kerns() -> Result<()> {
    const ADJUSTMENT: i16 = -100;
    let (a, v) = (glyph('A'), glyph('V'));
    let glyph_count = a.max(v) + 1;
    let mut left_classes = vec![0_u8; usize::from(glyph_count)];
    let mut right_classes = vec![0_u8; usize::from(glyph_count)];
    left_classes[usize::from(a)] = 1;
    right_classes[usize::from(v)] = 1;
    // Two classes a side: only left class 1 before right class 1 kerns.
    let mut format3 = glyph_count.to_be_bytes().to_vec();
    format3.extend_from_slice(&[2, 2, 2, 0]);
    format3.extend_from_slice(&0_i16.to_be_bytes());
    format3.extend_from_slice(&ADJUSTMENT.to_be_bytes());
    format3.extend(left_classes);
    format3.extend(right_classes);
    format3.extend_from_slice(&[0, 0, 0, 1]);
    // An Apple `kern` table (version 1) with one horizontal subtable.
    let mut kern = 0x0001_0000_u32.to_be_bytes().to_vec();
    kern.extend_from_slice(&1_u32.to_be_bytes());
    kern.extend_from_slice(&((8 + format3.len()) as u32).to_be_bytes());
    kern.extend_from_slice(&[0, 3, 0, 0]);
    kern.extend(format3);

    let font = TtfFontData::from_bytes(with_table(b"kern", kern))?;
    let units_per_em = f32::from(
        skrifa::raw::TableProvider::head(&skrifa::FontRef::new(KENNEY_FUTURE).unwrap())
            .unwrap()
            .units_per_em(),
    );
    let expected = f32::from(ADJUSTMENT) * 24.0 / units_per_em;
    assert_eq!(font.face().horizontal_kern('A', 'V', 24.0), Some(expected));
    assert_eq!(
        font.face().horizontal_kern('V', 'A', 24.0),
        Some(0.0),
        "class 0 pairs"
    );
    Ok(())
}
