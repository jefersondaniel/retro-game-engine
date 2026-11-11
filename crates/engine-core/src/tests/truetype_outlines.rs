//! TrueType faces read their outlines when a glyph is drawn (ADR 0072).

use super::*;

const KENNEY_FUTURE: &[u8] =
    include_bytes!("../../../../examples/assets/kenney-fonts/Fonts/Kenney Future.ttf");

#[test]
fn a_font_compiled_in_reads_as_a_copied_one() -> Result<()> {
    let copied = TtfFontData::from_bytes(KENNEY_FUTURE)?;
    let compiled_in = TtfFontData::from_static(KENNEY_FUTURE)?;
    for ch in "Ag.,!".chars() {
        assert_eq!(
            copied.face().rasterize(ch, 24.0),
            compiled_in.face().rasterize(ch, 24.0),
            "{ch:?}"
        );
    }
    assert_eq!(
        copied.face().line_metrics(24.0),
        compiled_in.face().line_metrics(24.0)
    );
    Ok(())
}

#[test]
fn a_glyph_covers_pixels_inside_its_box_and_a_space_none() -> Result<()> {
    let face = TtfFontData::from_bytes(KENNEY_FUTURE)?;
    let (metrics, coverage) = face.face().rasterize('A', 32.0);
    assert!(metrics.width > 0 && metrics.height > 0);
    assert_eq!(coverage.len(), metrics.width * metrics.height);
    assert!(coverage.contains(&u8::MAX), "fully covered pixels");
    assert!(coverage.contains(&0), "uncovered pixels around the letter");
    assert_eq!(face.face().metrics('A', 32.0), metrics, "measured as drawn");

    let (space, coverage) = face.face().rasterize(' ', 32.0);
    assert_eq!((space.width, space.height), (0, 0));
    assert!(coverage.is_empty());
    assert!(space.advance_width > 0.0, "a space still moves the pen");
    Ok(())
}

#[test]
fn sizes_scale_advances_and_lines_linearly() -> Result<()> {
    let face = TtfFontData::from_bytes(KENNEY_FUTURE)?;
    let face = face.face();
    let small = face.advance_width('W', 10.0);
    assert!((face.advance_width('W', 30.0) - small * 3.0).abs() < 1e-3);
    let lines = face.line_metrics(20.0);
    assert!(lines.ascent > 0.0 && lines.descent <= 0.0);
    assert!(lines.new_line_size >= lines.ascent - lines.descent);
    assert!((face.line_metrics(40.0).new_line_size - lines.new_line_size * 2.0).abs() < 1e-3);
    Ok(())
}

#[test]
fn a_character_the_face_lacks_draws_its_missing_glyph() -> Result<()> {
    let face = TtfFontData::from_bytes(KENNEY_FUTURE)?;
    let face = face.face();
    assert!(face.has_glyph('A'));
    assert!(!face.has_glyph('あ'));
    let missing = face.metrics('あ', 24.0);
    assert_eq!(missing, face.metrics('\u{E000}', 24.0), "both draw glyph 0");
    Ok(())
}

#[test]
fn bytes_that_arent_a_font_are_refused() {
    let error = TtfFontData::from_bytes(b"not a font").unwrap_err();
    assert!(error.to_string().contains("face 0"), "{error}");
    assert!(TtfFontData::from_collection(KENNEY_FUTURE, 1).is_err());
}
