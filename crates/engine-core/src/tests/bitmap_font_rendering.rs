//! Bitmap font retained-text rendering and reset behavior tests.
//!
//! These tests keep bitmap-specific fixtures out of the broad crate-level test
//! module while still exercising the public renderer/text API through the crate
//! root surface.

use std::sync::Arc;

use super::*;

pub(super) fn tiny_bitmap_font() -> BitmapFontData {
    let page = BitmapFontPageData::indexed(
        BitmapFontPageId::new(0),
        uvec2(4, 2),
        vec![1, 1, 0, 0, 0, 2, 2, 0],
        Palette::from_colors([
            Color::rgba(0.0, 0.0, 0.0, 1.0),
            Color::rgb(1.0, 0.0, 0.0),
            Color::rgb(0.0, 1.0, 0.0),
        ])
        .unwrap(),
        BitmapFontColorMode::preserve_palette(MaskPolicy::Index0Transparent),
    )
    .unwrap();
    BitmapFontData::builder(BitmapFontMetrics::native_glyph_height_px(2).line_gap_px(1.0))
        .default_advance_px(3.0)
        .space_advance_px(2.0)
        .page(page)
        .glyph(
            BitmapGlyph::new('A')
                .page(BitmapFontPageId::new(0))
                .source_rect(BitmapGlyphRect::xywh(0, 0, 2, 1).unwrap())
                .offset_px(vec2(0.0, 0.0))
                .advance_px(3.0),
        )
        .glyph(
            BitmapGlyph::new('B')
                .page(BitmapFontPageId::new(0))
                .source_rect(BitmapGlyphRect::xywh(1, 1, 2, 1).unwrap())
                .offset_px(vec2(0.0, 0.0))
                .advance_px(4.0),
        )
        .build()
        .unwrap()
}

#[test]
fn bitmap_text_uses_native_height_scale_pages_filter_and_missing_advance() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let font_data = tiny_bitmap_font();
    let native_height = font_data.native_glyph_height_px();
    let font = renderer.create_bitmap_font(font_data)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_text(
        TextInit::new(font, layer)
            .text("A B?")
            .font_size_px(native_height * 2)
            .position(vec2(10.0, 5.0))
            .color(Color::WHITE)
            .options(
                TextOptions::default()
                    .filter(TextureFilter::Linear)
                    .snap(TextSnap::Never),
            ),
    )?;

    let quads = renderer.render_quads();
    assert_eq!(quads.len(), 2, "missing glyphs and spaces do not draw");
    let RenderTexture::BitmapFontPage {
        page,
        filter,
        alpha,
    } = &quads[0].texture
    else {
        panic!("bitmap text should render from bitmap font page snapshots");
    };
    assert_eq!(*filter, TextureFilter::Linear);
    assert_eq!(*alpha, AlphaMode::Straight);
    assert_eq!(page.page_id, 0);
    assert_eq!((page.width, page.height), (4, 2));
    assert_eq!(&page.pixels[0..8], &[255, 0, 0, 255, 255, 0, 0, 255]);
    assert_eq!(quads[0].color_mod, Color::WHITE);
    assert_approx_eq(quads[0].positions[1].x - quads[0].positions[0].x, 4.0);
    assert_approx_eq(quads[1].positions[0].x, 10.0 + (3.0 + 2.0) * 2.0);
    Ok(())
}

#[test]
fn oversized_bitmap_font_page_rejects_against_backend_caps() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig {
        backend_caps: RendererBackendCaps {
            max_texture_size: uvec2(3, 3),
            ..RendererBackendCaps::default()
        },
        ..RendererConfig::default()
    })?;

    let error = renderer
        .create_bitmap_font(tiny_bitmap_font())
        .expect_err("page wider than backend cap should fail");

    assert!(error
        .to_string()
        .contains("exceed backend max texture size"));
    Ok(())
}

#[test]
fn bitmap_font_reset_to_lower_caps_marks_failed_and_skips_text() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let font = renderer.create_bitmap_font(tiny_bitmap_font())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_text(TextInit::new(font, layer).text("A").font_size_px(2))?;

    assert_eq!(renderer.render_quads().len(), 1);

    host::refresh_renderer_backend_caps_for_reset(
        &mut renderer,
        RendererBackendCaps {
            max_texture_size: uvec2(1, 1),
            ..RendererBackendCaps::default()
        },
    )?;

    assert_eq!(renderer.font_status(font)?, ResourceStatus::Failed);
    assert!(renderer
        .font_error(font)?
        .expect("font should carry reset failure")
        .contains("not drawable after graphics reset"));
    assert!(renderer.render_quads().is_empty());
    assert!(renderer.render_quads().is_empty());
    Ok(())
}

#[test]
fn bitmap_font_page_revision_is_stable_across_frames() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let font = renderer.create_bitmap_font(tiny_bitmap_font())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_text(TextInit::new(font, layer).text("A").font_size_px(2))?;

    let first = renderer.render_quads();
    let second = renderer.render_quads();
    let RenderTexture::BitmapFontPage {
        page: first_page, ..
    } = &first[0].texture
    else {
        panic!("expected bitmap page texture");
    };
    let RenderTexture::BitmapFontPage {
        page: second_page, ..
    } = &second[0].texture
    else {
        panic!("expected bitmap page texture");
    };

    assert_eq!(first_page.revision, second_page.revision);
    assert!(Arc::ptr_eq(&first_page.pixels, &second_page.pixels));
    Ok(())
}

#[test]
fn unloading_a_bitmap_font_has_hosts_delete_its_pages() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let font = renderer.create_bitmap_font(tiny_bitmap_font())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_text(TextInit::new(font, layer).text("A"))?;
    let quads = renderer.render_quads();
    let RenderTexture::BitmapFontPage { page, .. } = &quads[0].texture else {
        panic!("a bitmap font draws from its own pages");
    };
    let pages = page.font_id;

    renderer.unload_font(font)?;
    let mut released = Vec::new();
    crate::host::take_released_textures(&mut renderer, &mut released);
    assert!(released.contains(&pages));
    Ok(())
}

#[test]
fn bitmap_font_texture_ids_do_not_alias_across_renderers() -> Result<()> {
    fn page_id(renderer: &mut Renderer) -> Result<u64> {
        let font = renderer.create_bitmap_font(tiny_bitmap_font())?;
        let layer = renderer.create_layer(LayerConfig::default())?;
        renderer.create_text(TextInit::new(font, layer).text("A").font_size_px(2))?;
        let quads = renderer.render_quads();
        let RenderTexture::BitmapFontPage { page, .. } = &quads[0].texture else {
            panic!("expected bitmap page texture");
        };
        Ok(page.font_id)
    }

    let mut first = test_renderer(RendererConfig::default())?;
    let mut second = test_renderer(RendererConfig::default())?;
    assert_ne!(page_id(&mut first)?, page_id(&mut second)?);
    Ok(())
}

#[test]
fn missing_glyphs_are_reported_once_per_font_and_character() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let font = renderer.create_bitmap_font(tiny_bitmap_font())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let text = renderer.create_text(TextInit::new(font, layer).text("A B?"))?;

    renderer.render_quads();
    assert_eq!(renderer.text_warned_missing_glyphs(text), vec!['?']);

    // A changed text lays out again but repeats no warning for `?`.
    renderer.update_text(text, TextMutation::new().text("?? A Z"))?;
    renderer.render_quads();
    assert_eq!(renderer.text_warned_missing_glyphs(text), vec!['?', 'Z']);
    Ok(())
}

#[test]
fn setting_a_text_in_place_lays_it_out_again_and_allocates_nothing_once_warm() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let font = renderer.create_bitmap_font(tiny_bitmap_font())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let text = renderer.create_text(TextInit::new(font, layer).text("A").font_size_px(2))?;
    assert_eq!(renderer.render_quads().len(), 1);

    renderer.set_text(text, "AB")?;
    assert_eq!(renderer.render_quads().len(), 2, "laid out again");
    renderer.set_text(text, "B")?;
    renderer.render_quads();
    let allocations = crate::allocation_counter::count_allocations(|| {
        renderer.set_text(text, "AB").unwrap();
        renderer.set_text(text, "AB").unwrap();
        renderer.set_text(text, "BA").unwrap();
    });
    assert_eq!(allocations, 0, "the item's string had room for these texts");
    assert_eq!(renderer.render_quads().len(), 2);
    Ok(())
}
