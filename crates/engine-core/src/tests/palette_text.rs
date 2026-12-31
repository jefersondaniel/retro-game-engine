//! Palette-lookup bitmap fonts, unsmoothed TrueType fonts and font metrics.
//!
//! The palette fixture has one 4 x 2 page whose glyphs use indices 1 and 2,
//! with index 0 transparent: `A` is the top-left pair, `B` the bottom pair.

use super::bitmap_font_rendering::tiny_bitmap_font;
use super::*;

const KENNEY_FUTURE: &[u8] =
    include_bytes!("../../../../examples/assets/kenney-fonts/Fonts/Kenney Future.ttf");

fn page_palette() -> Palette {
    Palette::from_colors([
        Color::rgba(0.0, 0.0, 0.0, 1.0),
        Color::rgb(1.0, 0.0, 0.0),
        Color::rgb(0.0, 1.0, 0.0),
    ])
    .unwrap()
}

fn other_palette() -> Palette {
    Palette::from_colors([
        Color::rgba(0.0, 0.0, 0.0, 1.0),
        Color::rgb(0.0, 0.0, 1.0),
        Color::rgb(1.0, 1.0, 0.0),
    ])
    .unwrap()
}

fn palette_font_data() -> BitmapFontData {
    let page = BitmapFontPageData::indexed(
        BitmapFontPageId::new(0),
        uvec2(4, 2),
        vec![1, 1, 0, 0, 0, 2, 2, 0],
        page_palette(),
        BitmapFontColorMode::palette_lookup(MaskPolicy::Index0Transparent),
    )
    .unwrap();
    BitmapFontData::builder(BitmapFontMetrics::native_glyph_height_px(2))
        .default_advance_px(3.0)
        .page(page)
        .glyph(
            BitmapGlyph::new('A')
                .page(BitmapFontPageId::new(0))
                .source_rect(BitmapGlyphRect::xywh(0, 0, 2, 1).unwrap())
                .advance_px(3.0),
        )
        .glyph(
            BitmapGlyph::new('B')
                .page(BitmapFontPageId::new(0))
                .source_rect(BitmapGlyphRect::xywh(1, 1, 2, 1).unwrap())
                .advance_px(4.0),
        )
        .build()
        .unwrap()
}

/// The index texture, palette page and row of an indexed quad.
fn indexed(quad: &RenderQuad) -> (&IndexTextureSnapshot, u64, u32) {
    let RenderTexture::Indexed {
        indices,
        palette,
        palette_row,
    } = &quad.texture
    else {
        panic!("palette-lookup text should draw indexed quads");
    };
    (indices, palette.id, *palette_row)
}

#[test]
fn palette_lookup_pages_keep_indices_and_no_rgba() {
    let data = palette_font_data();
    let page = &data.pages()[0];
    assert_eq!(page.indices(), Some(&[1, 1, 0, 0, 0, 2, 2, 0][..]));
    assert!(page.rgba_pixels().is_empty());
    assert_eq!(tiny_bitmap_font().pages()[0].indices(), None);
}

fn one_pixel_lookup_page(id: u32, mask: MaskPolicy) -> BitmapFontPageData {
    BitmapFontPageData::indexed(
        BitmapFontPageId::new(id),
        uvec2(1, 1),
        vec![1],
        page_palette(),
        BitmapFontColorMode::palette_lookup(mask),
    )
    .unwrap()
}

#[test]
fn palette_lookup_pages_of_one_font_share_one_mask() {
    let font = |second_mask| {
        BitmapFontData::builder(BitmapFontMetrics::native_glyph_height_px(1))
            .default_advance_px(1.0)
            .page(one_pixel_lookup_page(0, MaskPolicy::Opaque))
            .page(one_pixel_lookup_page(1, second_mask))
            .build()
    };
    assert!(font(MaskPolicy::Opaque).is_ok());
    assert!(font(MaskPolicy::Index0Transparent).is_err());
}

/// A 2 x 1 font: `A` is an opaque premultiplied RGBA page's half-alpha
/// red, `B` palette index 1 of a palette-lookup page. Each is 2 wide and
/// moves the pen 1, so each letter overlaps the next.
fn mixed_font_data() -> BitmapFontData {
    let half_red = vec![128, 0, 0, 128, 128, 0, 0, 128];
    let rgba =
        BitmapFontPageData::premultiplied_rgba(BitmapFontPageId::new(1), uvec2(2, 1), half_red)
            .unwrap();
    let lookup = BitmapFontPageData::indexed(
        BitmapFontPageId::new(0),
        uvec2(2, 1),
        vec![1, 1],
        page_palette(),
        BitmapFontColorMode::palette_lookup(MaskPolicy::Index0Transparent),
    )
    .unwrap();
    let glyph = |ch, page| {
        BitmapGlyph::new(ch)
            .page(BitmapFontPageId::new(page))
            .source_rect(BitmapGlyphRect::xywh(0, 0, 2, 1).unwrap())
            .advance_px(1.0)
    };
    BitmapFontData::builder(BitmapFontMetrics::native_glyph_height_px(1))
        .default_advance_px(1.0)
        .page(lookup)
        .page(rgba)
        .glyph(glyph('A', 1))
        .glyph(glyph('B', 0))
        .build()
        .unwrap()
}

#[test]
fn a_font_of_both_page_kinds_draws_every_letter_in_order_from_its_own_page() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let font = renderer.create_bitmap_font(mixed_font_data())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_text(
        TextInit::new(font, layer)
            .text("ABAB")
            .font_size_px(1)
            .position(vec2(10.0, 5.0))
            .options(
                TextOptions::default()
                    .snap(TextSnap::Never)
                    .filter(TextureFilter::Linear),
            )
            .palette(other_palette()),
    )?;

    let quads = renderer.render_quads();
    let lefts: Vec<f32> = quads.iter().map(|quad| quad.positions[0].x).collect();
    assert_eq!(
        lefts,
        [10.0, 11.0, 12.0, 13.0],
        "in the text's order, so each letter is over the one before it"
    );
    for quad in [&quads[0], &quads[2]] {
        assert!(
            matches!(
                &quad.texture,
                RenderTexture::BitmapFontPage {
                    page,
                    filter: TextureFilter::Linear,
                    alpha: AlphaMode::Premultiplied,
                } if page.page_id == 1 && page.pixels[..4] == [128, 0, 0, 128]
            ),
            "an RGBA page's letter keeps its pixels and ignores the palette: {quad:?}"
        );
    }
    let (_, _, first_row) = indexed(&quads[1]);
    let (_, _, second_row) = indexed(&quads[3]);
    assert_eq!(first_row, second_row);
    assert!(renderer.palette_row_in_use(&other_palette(), MaskPolicy::Index0Transparent));
    Ok(())
}

#[test]
fn a_palette_lookup_offset_moves_only_palette_lookup_letters_whatever_the_scale() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let font = renderer.create_bitmap_font(mixed_font_data())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let offset = vec2(0.375, 0.375);
    let options = TextOptions::default().snap(TextSnap::Never);
    let text = renderer.create_text(
        TextInit::new(font, layer)
            .text("AB")
            .font_size_px(1)
            .position(vec2(10.0, 5.0))
            .scale(vec2(3.0, 2.0))
            .options(options.palette_lookup_offset(offset)),
    )?;
    let corners = |renderer: &mut Renderer| -> Vec<Vec2> {
        renderer
            .render_quads()
            .iter()
            .map(|quad| quad.positions[0])
            .collect()
    };

    let moved = corners(&mut renderer);
    assert_approx_eq(moved[0].x, 10.0);
    assert_approx_eq(moved[0].y, 5.0);
    assert_approx_eq(moved[1].x, 13.0 + offset.x);
    assert_approx_eq(moved[1].y, 5.0 + offset.y);

    renderer.update_text(text, TextMutation::new().options(options))?;
    let unmoved = corners(&mut renderer);
    assert_approx_eq(unmoved[1].x, 13.0);
    assert_approx_eq(unmoved[1].y, 5.0);
    Ok(())
}

#[test]
fn text_draws_a_palette_lookup_font_with_its_own_or_its_chosen_palette() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let font = renderer.create_bitmap_font(palette_font_data())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let options = TextOptions::default().snap(TextSnap::Never);
    renderer.create_text(
        TextInit::new(font, layer)
            .text("AB")
            .font_size_px(2)
            .options(options),
    )?;
    renderer.create_text(
        TextInit::new(font, layer)
            .text("A")
            .font_size_px(2)
            .position(vec2(0.0, 10.0))
            .options(options)
            .palette(other_palette()),
    )?;

    let quads = renderer.render_quads();
    assert_eq!(quads.len(), 3);
    let (own_indices, own_page, own_row) = indexed(&quads[0]);
    let (_, _, second_row) = indexed(&quads[1]);
    let (chosen_indices, chosen_page, chosen_row) = indexed(&quads[2]);
    assert_eq!((own_indices.width, own_indices.height), (4, 2));
    assert_eq!(&own_indices.indices.read()[..], &[1, 1, 0, 0, 0, 2, 2, 0]);
    assert_eq!(own_indices.revision, 0, "a font page never changes");
    assert_eq!(
        own_row, second_row,
        "letters without a palette share the font's row"
    );
    assert_eq!(
        own_indices.id, chosen_indices.id,
        "every palette reads one index texture"
    );
    assert_eq!(
        own_page, chosen_page,
        "both rows are on one palette page, so they batch"
    );
    assert_ne!(own_row, chosen_row);
    assert!(renderer.palette_row_in_use(&page_palette(), MaskPolicy::Index0Transparent));
    assert!(renderer.palette_row_in_use(&other_palette(), MaskPolicy::Index0Transparent));
    Ok(())
}

#[test]
fn bitmap_text_that_does_not_snap_keeps_fractional_positions() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let font = renderer.create_bitmap_font(palette_font_data())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_text(
        TextInit::new(font, layer)
            .text("A")
            .font_size_px(2)
            .position(vec2(10.25, 3.5))
            .scale(vec2(1.5, 1.5))
            .options(TextOptions::default().snap(TextSnap::Never)),
    )?;

    let quads = renderer.render_quads();
    assert_approx_eq(quads[0].positions[0].x, 10.25);
    assert_approx_eq(quads[0].positions[0].y, 3.5);
    assert_approx_eq(quads[0].positions[1].x, 10.25 + 2.0 * 1.5);
    Ok(())
}

#[test]
fn text_palette_rows_follow_the_item() -> Result<()> {
    let mask = MaskPolicy::Index0Transparent;
    let mut renderer = test_renderer(RendererConfig::default())?;
    let font = renderer.create_bitmap_font(palette_font_data())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let text = renderer.create_text(TextInit::new(font, layer).text("A").font_size_px(2))?;
    assert!(!renderer.palette_row_in_use(&other_palette(), mask));

    renderer.update_text(text, TextMutation::new().palette(other_palette()))?;
    assert!(renderer.palette_row_in_use(&other_palette(), mask));
    let (_, _, chosen_row) = indexed(&renderer.render_quads()[0]);

    renderer.update_text(text, TextMutation::new().clear_palette())?;
    assert!(!renderer.palette_row_in_use(&other_palette(), mask));
    let (_, _, row) = indexed(&renderer.render_quads()[0]);
    assert_ne!(row, chosen_row, "the font's own palette again");

    renderer.update_text(text, TextMutation::new().palette(other_palette()))?;
    renderer.destroy_item(text)?;
    assert!(!renderer.palette_row_in_use(&other_palette(), mask));

    // A text that goes with its layer, and one that goes with its font.
    renderer.create_text(TextInit::new(font, layer).palette(other_palette()))?;
    renderer.destroy_layer(layer)?;
    assert!(!renderer.palette_row_in_use(&other_palette(), mask));
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_text(TextInit::new(font, layer).palette(other_palette()))?;
    renderer.unload_font(font)?;
    assert!(!renderer.palette_row_in_use(&other_palette(), mask));
    assert!(
        !renderer.palette_row_in_use(&page_palette(), mask),
        "the font's own row goes with it"
    );
    Ok(())
}

#[test]
fn a_text_palette_must_cover_the_font_and_other_fonts_ignore_it() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let font = renderer.create_bitmap_font(palette_font_data())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let short = Palette::from_colors([Color::BLACK, Color::WHITE])?;
    assert!(renderer
        .create_text(TextInit::new(font, layer).palette(short))
        .is_err());

    let rgba_font = renderer.create_bitmap_font(tiny_bitmap_font())?;
    renderer.create_text(
        TextInit::new(rgba_font, layer)
            .text("A")
            .font_size_px(2)
            .palette(other_palette()),
    )?;
    let quads = renderer.render_quads();
    assert!(matches!(
        quads[0].texture,
        RenderTexture::BitmapFontPage { .. }
    ));
    assert!(!renderer.palette_row_in_use(&other_palette(), MaskPolicy::Index0Transparent));
    Ok(())
}

/// The alpha of every texel the quads' glyph atlas pages hold.
fn glyph_alphas(quads: &[RenderQuad]) -> Vec<u8> {
    let RenderTexture::GlyphAtlas { page, .. } = &quads[0].texture else {
        panic!("TrueType text draws from the glyph atlas");
    };
    page.pixels.chunks_exact(4).map(|texel| texel[3]).collect()
}

#[test]
fn unsmoothed_truetype_letters_have_hard_edges() -> Result<()> {
    let draw = |smoothing: FontSmoothing| -> Result<Vec<u8>> {
        let mut renderer = test_renderer(RendererConfig::default())?;
        let data = TtfFontData::from_bytes(KENNEY_FUTURE)?.smoothing(smoothing);
        assert_eq!(data.font_smoothing(), smoothing);
        let font = renderer.create_ttf_font(data)?;
        let layer = renderer.create_layer(LayerConfig::default())?;
        renderer.create_text(TextInit::new(font, layer).text("Ag").font_size_px(31))?;
        Ok(glyph_alphas(&renderer.render_quads()))
    };
    let partial = |alphas: &[u8]| alphas.iter().any(|alpha| *alpha != 0 && *alpha != 255);

    assert_eq!(FontSmoothing::default(), FontSmoothing::AntiAliased);
    let smooth = draw(FontSmoothing::AntiAliased)?;
    assert!(partial(&smooth), "smoothed edges are partly transparent");
    let hard = draw(FontSmoothing::None)?;
    assert!(!partial(&hard), "unsmoothed letters are drawn or not");
    assert!(hard.contains(&255));
    Ok(())
}

#[test]
fn font_metrics_place_the_baseline() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let ttf = renderer.create_ttf_font(TtfFontData::from_bytes(KENNEY_FUTURE)?)?;
    let metrics = renderer.font_metrics(ttf, 32)?.expect("font is ready");
    assert!(metrics.ascent > 0.0 && metrics.ascent <= 32.0 * 1.5);
    assert!(metrics.descent <= 0.0, "descent is below the baseline");
    let one_line = renderer.measure_text(ttf, 32, "A")?.expect("font is ready");
    assert_approx_eq(metrics.line_height, one_line.y);
    assert!(renderer.font_metrics(ttf, 0).is_err());

    let bitmap = renderer.create_bitmap_font(tiny_bitmap_font())?;
    let metrics = renderer.font_metrics(bitmap, 4)?.expect("font is ready");
    // Native height 2 and a 1 px line gap, at twice the size.
    assert_eq!(
        metrics,
        FontMetrics {
            ascent: 4.0,
            descent: 0.0,
            line_height: 6.0,
        }
    );
    Ok(())
}
