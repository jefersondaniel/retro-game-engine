//! Text measurement, non-uniform text scale, and TrueType collection tests.
//!
//! The bitmap fixture gives exact numbers: native height 2 px with a 1 px
//! line gap, `A` advances 3 px, `B` 4 px, and a space 2 px.

use super::bitmap_font_rendering::tiny_bitmap_font;
use super::*;

const KENNEY_FUTURE: &[u8] =
    include_bytes!("../../../../examples/assets/kenney-fonts/Fonts/Kenney Future.ttf");
const KENNEY_PIXEL: &[u8] =
    include_bytes!("../../../../examples/assets/kenney-fonts/Fonts/Kenney Pixel.ttf");

#[test]
fn measure_text_is_widest_line_by_line_count() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let font = renderer.create_bitmap_font(tiny_bitmap_font())?;

    let size = renderer.measure_text(font, 4, "AB\nA")?;
    assert_eq!(size, Some(vec2((3.0 + 4.0) * 2.0, 2.0 * 3.0 * 2.0)));
    assert_eq!(renderer.measure_text(font, 2, "")?, Some(vec2(0.0, 3.0)));
    assert!(renderer.measure_text(font, 0, "A").is_err());
    Ok(())
}

#[test]
fn measure_text_matches_drawn_ttf_advance() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let font = renderer.create_ttf_font(kenney_ttf())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let item = renderer.create_text(TextInit::new(font, layer).text("AAAA").font_size_px(24))?;

    let measured = renderer
        .measure_text(font, 24, "AAAA")?
        .expect("font is ready");
    assert!(measured.x > 0.0 && measured.y > 0.0);
    assert_eq!(renderer.text_size(item)?, Some(measured));
    Ok(())
}

#[test]
fn text_size_follows_wrapping_and_scale() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let font = renderer.create_bitmap_font(tiny_bitmap_font())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let item = renderer.create_text(
        TextInit::new(font, layer)
            .text("A A")
            .font_size_px(2)
            .options(TextOptions::default().max_width(1.0)),
    )?;
    assert_eq!(renderer.text_size(item)?, Some(vec2(3.0, 6.0)));

    renderer.update_text(item, TextMutation::new().scale(vec2(2.0, -0.5)))?;
    assert_eq!(renderer.text_size(item)?, Some(vec2(6.0, 3.0)));
    Ok(())
}

#[test]
fn text_scale_stretches_glyphs_around_the_position() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let font = renderer.create_bitmap_font(tiny_bitmap_font())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_text(
        TextInit::new(font, layer)
            .text("AB")
            .font_size_px(2)
            .position(vec2(10.0, 5.0))
            .scale(vec2(2.0, 3.0))
            .options(TextOptions::default().snap(TextSnap::Never)),
    )?;

    let quads = renderer.render_quads();
    assert_eq!(quads.len(), 2);
    // `A` is 2x1 source pixels at native size; the stretch makes it 4x3.
    assert_eq!(quads[0].positions[0], vec2(10.0, 5.0));
    assert_eq!(quads[0].positions[3], vec2(14.0, 8.0));
    // `B` starts one scaled advance of `A` later.
    assert_eq!(quads[1].positions[0], vec2(10.0 + 3.0 * 2.0, 5.0));
    Ok(())
}

#[test]
fn ttc_faces_load_by_index() -> Result<()> {
    let collection = collection_of(&[KENNEY_FUTURE, KENNEY_PIXEL]);
    let future = TtfFontData::from_bytes(KENNEY_FUTURE)?;
    let pixel = TtfFontData::from_bytes(KENNEY_PIXEL)?;
    let advance = |data: &TtfFontData| data.font().metrics('A', 24.0).advance_width;
    assert_ne!(advance(&future), advance(&pixel));

    assert_eq!(
        advance(&TtfFontData::from_bytes(&collection)?),
        advance(&future)
    );
    assert_eq!(
        advance(&TtfFontData::from_collection(&collection, 1)?),
        advance(&pixel)
    );
    assert!(TtfFontData::from_collection(&collection, 2).is_err());
    Ok(())
}

#[test]
fn built_in_font_decoder_accepts_ttc() -> Result<()> {
    let collection = collection_of(&[KENNEY_PIXEL, KENNEY_FUTURE]);
    let data = decode_font_data("fonts/pair.TTC", collection)?;
    let pixel = TtfFontData::from_bytes(KENNEY_PIXEL)?;
    assert_eq!(
        data.font().metrics('A', 24.0).advance_width,
        pixel.font().metrics('A', 24.0).advance_width
    );
    Ok(())
}

/// Wrap whole TrueType files in a `ttcf` 1.0 header. Each font's table
/// offsets are absolute in the file, so they shift by where the font lands.
fn collection_of(fonts: &[&[u8]]) -> Vec<u8> {
    let header_len = 12 + 4 * fonts.len();
    let mut out = Vec::new();
    out.extend_from_slice(b"ttcf");
    out.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    out.extend_from_slice(&(fonts.len() as u32).to_be_bytes());
    let mut base = header_len;
    let mut bases = Vec::new();
    for font in fonts {
        bases.push(base);
        out.extend_from_slice(&(base as u32).to_be_bytes());
        base += font.len().next_multiple_of(4);
    }
    for (font, base) in fonts.iter().zip(bases) {
        let mut font = font.to_vec();
        let tables = u16::from_be_bytes([font[4], font[5]]) as usize;
        for table in 0..tables {
            let at = 12 + table * 16 + 8;
            let offset = u32::from_be_bytes(font[at..at + 4].try_into().unwrap());
            font[at..at + 4].copy_from_slice(&(offset + base as u32).to_be_bytes());
        }
        font.resize(font.len().next_multiple_of(4), 0);
        out.extend_from_slice(&font);
    }
    out
}
