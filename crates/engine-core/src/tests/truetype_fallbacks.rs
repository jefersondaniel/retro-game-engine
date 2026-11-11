//! Characters a TrueType font lacks draw from its fallbacks (ADR 0073).

use super::*;

const KENNEY_FUTURE: &[u8] =
    include_bytes!("../../../../examples/assets/kenney-fonts/Fonts/Kenney Future.ttf");
const KENNEY_PIXEL: &[u8] =
    include_bytes!("../../../../examples/assets/kenney-fonts/Fonts/Kenney Pixel.ttf");

/// A primary font, a fallback, a character only the fallback has and one both have.
fn fonts() -> Result<(TtfFontData, TtfFontData, char, char)> {
    let mut pairs = Vec::new();
    for (primary, fallback) in [(KENNEY_FUTURE, KENNEY_PIXEL), (KENNEY_PIXEL, KENNEY_FUTURE)] {
        pairs.push((
            TtfFontData::from_static(primary)?,
            TtfFontData::from_static(fallback)?,
        ));
    }
    for (primary, fallback) in pairs {
        let candidates = (0x21..0x2000).filter_map(char::from_u32);
        let only_fallback = candidates
            .clone()
            .find(|&ch| !primary.has_glyph(ch) && fallback.has_glyph(ch));
        let both = candidates
            .filter(|ch| ch.is_ascii_alphabetic())
            .find(|&ch| {
                primary.has_glyph(ch)
                    && fallback.has_glyph(ch)
                    && primary.advance_width(ch, 20.0) != fallback.advance_width(ch, 20.0)
            });
        if let (Some(only_fallback), Some(both)) = (only_fallback, both) {
            return Ok((primary, fallback, only_fallback, both));
        }
    }
    anyhow::bail!("the test fonts should differ in coverage")
}

#[test]
fn a_character_the_font_lacks_draws_from_its_fallback() -> Result<()> {
    let (primary, fallback, only_fallback, _) = fonts()?;
    assert!(!primary.has_glyph(only_fallback));
    let font = primary.with_fallback(&fallback);
    assert!(font.has_glyph(only_fallback));
    assert_eq!(
        font.advance_width(only_fallback, 24.0),
        fallback.advance_width(only_fallback, 24.0)
    );
    assert_eq!(
        font.rasterize(only_fallback, 24.0),
        fallback.rasterize(only_fallback, 24.0)
    );
    Ok(())
}

#[test]
fn the_font_keeps_its_own_letters_and_lines() -> Result<()> {
    let (primary, fallback, _, both) = fonts()?;
    let font = primary.clone().with_fallback(&fallback);
    assert_eq!(font.rasterize(both, 24.0), primary.rasterize(both, 24.0));
    assert_eq!(font.line_metrics(24.0), primary.line_metrics(24.0));
    Ok(())
}

#[test]
fn letters_of_different_faces_are_not_kerned() -> Result<()> {
    let (primary, fallback, only_fallback, both) = fonts()?;
    let font = primary.with_fallback(&fallback);
    assert_eq!(font.horizontal_kern(both, only_fallback, 24.0), None);
    assert_eq!(font.horizontal_kern(only_fallback, both, 24.0), None);
    Ok(())
}

#[test]
fn a_character_no_face_has_draws_the_fonts_missing_glyph() -> Result<()> {
    let (primary, fallback, _, _) = fonts()?;
    let font = primary.clone().with_fallback(&fallback);
    let nowhere = '\u{10FFFD}';
    assert!(!font.has_glyph(nowhere));
    assert_eq!(font.metrics(nowhere, 24.0), primary.metrics(nowhere, 24.0));
    Ok(())
}

#[test]
fn fallbacks_chain_in_order_and_each_face_comes_once() -> Result<()> {
    let (primary, fallback, only_fallback, _) = fonts()?;
    let third = TtfFontData::from_static(KENNEY_FUTURE)?;
    let chained = fallback.clone().with_fallback(&third);
    let font = primary
        .clone()
        .with_fallback(&chained)
        .with_fallback(&chained)
        .with_fallback(&primary);
    assert_eq!(
        format!("{font:?}").matches("fallbacks: 2").count(),
        1,
        "{font:?}"
    );
    assert_eq!(
        font.rasterize(only_fallback, 24.0),
        fallback.rasterize(only_fallback, 24.0),
        "the first fallback that has it draws it"
    );
    Ok(())
}

#[test]
fn text_measures_letters_from_the_face_that_draws_them() -> Result<()> {
    let (primary, fallback, only_fallback, both) = fonts()?;
    let font_data = primary.with_fallback(&fallback);
    let expected =
        font_data.advance_width(both, 24.0) + font_data.advance_width(only_fallback, 24.0);
    let mut renderer = test_renderer(RendererConfig::default())?;
    let font = renderer.create_ttf_font(font_data)?;
    let text: String = [both, only_fallback].iter().collect();
    let size = renderer.measure_text(font, 24, &text)?.expect("measured");
    assert!((size.x - expected).abs() < 1e-3, "{} != {expected}", size.x);
    Ok(())
}
