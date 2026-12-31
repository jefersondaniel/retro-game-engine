//! Output-scale text rendering and physical snapping checks.

use crate::host::{
    refresh_renderer_backend_caps_for_reset, render_primitives_for_host, RendererOutputContext,
};
use crate::{uvec2, vec2, RenderPrimitive, RenderTexture, TextSnap};

use super::*;

fn first_text_quad(renderer: &mut Renderer, physical: UVec2) -> RenderQuad {
    let fit = renderer.viewport().fit_to_physical_output(physical);
    render_primitives_for_host(renderer, RendererOutputContext::from_projection_fit(fit))
        .into_iter()
        .find_map(|primitive| match primitive {
            RenderPrimitive::Quad(quad) => Some(quad),
            RenderPrimitive::Mesh(_) => None,
        })
        .expect("text should produce a quad")
}

fn text_quads(renderer: &mut Renderer, physical: UVec2) -> Vec<RenderQuad> {
    let fit = renderer.viewport().fit_to_physical_output(physical);
    render_primitives_for_host(renderer, RendererOutputContext::from_projection_fit(fit))
        .into_iter()
        .filter_map(|primitive| match primitive {
            RenderPrimitive::Quad(quad) => Some(quad),
            RenderPrimitive::Mesh(_) => None,
        })
        .collect()
}

#[test]
fn output_scale_rerasterizes_ttf_without_changing_logical_size() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let font = renderer.create_ttf_font(kenney_ttf())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_text(
        TextInit::new(font, layer)
            .text("A")
            .font_size_px(24)
            .options(TextOptions::default().snap(TextSnap::Never)),
    )?;

    let logical_size = renderer.viewport().size;
    let one_x = first_text_quad(&mut renderer, logical_size);
    let two_x = first_text_quad(&mut renderer, logical_size * 2);

    assert!(two_x.source_rect.width > one_x.source_rect.width);
    assert!(two_x.source_rect.height > one_x.source_rect.height);
    let one_x_width = one_x.positions[1].x - one_x.positions[0].x;
    let two_x_width = two_x.positions[1].x - two_x.positions[0].x;
    assert!((one_x_width - two_x_width).abs() < 1.0);
    Ok(())
}

#[test]
fn physical_snap_uses_output_scale_instead_of_logical_flooring() -> Result<()> {
    fn snapped_position(snap: TextSnap) -> Result<Vec2> {
        let mut renderer = test_renderer(RendererConfig::default())?;
        let font = renderer.create_ttf_font(kenney_ttf())?;
        let layer = renderer.create_layer(LayerConfig::default())?;
        renderer.create_text(
            TextInit::new(font, layer)
                .text("A")
                .font_size_px(24)
                .position(vec2(12.25, 19.25))
                .options(TextOptions::default().snap(snap)),
        )?;
        let logical_size = renderer.viewport().size;
        Ok(first_text_quad(&mut renderer, logical_size * 2).positions[0])
    }

    let never = snapped_position(TextSnap::Never)?;
    let always = snapped_position(TextSnap::Always)?;
    let auto = snapped_position(TextSnap::Auto)?;

    assert_eq!((always * 2.0).fract(), Vec2::ZERO);
    assert_eq!(auto, always);
    assert_ne!(never, always);
    Ok(())
}

/// Where the first glyph of an "A" at a fractional position lands on an
/// output of `physical` pixels, with `snap`, in a renderer whose viewport
/// is `viewport`.
fn glyph_origin_on(viewport: ViewportConfig, snap: TextSnap, physical: UVec2) -> Result<Vec2> {
    let mut renderer = test_renderer(RendererConfig {
        viewport,
        ..RendererConfig::default()
    })?;
    let font = renderer.create_ttf_font(kenney_ttf())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_text(
        TextInit::new(font, layer)
            .text("A")
            .font_size_px(24)
            .position(vec2(12.3, 19.7))
            .options(TextOptions::default().snap(snap)),
    )?;
    Ok(first_text_quad(&mut renderer, physical).positions[0])
}

#[test]
fn text_that_snaps_when_minified_keeps_its_exact_place_at_the_logical_size_and_above() -> Result<()>
{
    let viewport = ViewportConfig::default();
    for physical in [viewport.size, viewport.size * 2, viewport.size * 3 / 2] {
        let never = glyph_origin_on(viewport, TextSnap::Never, physical)?;
        let minified = glyph_origin_on(viewport, TextSnap::WhenMinified, physical)?;
        assert_eq!(minified, never, "at {physical}");
    }
    Ok(())
}

#[test]
fn text_that_snaps_when_minified_snaps_as_always_does_on_a_smaller_scene() -> Result<()> {
    let viewport = ViewportConfig::default();
    // 0.5625 of the logical size, as a 1.5 times supersampled 480x270
    // frame of a 1280x720 game, and an exact half.
    for (physical, scale) in [(viewport.size * 9 / 16, 0.5625), (viewport.size / 2, 0.5)] {
        let always = glyph_origin_on(viewport, TextSnap::Always, physical)?;
        let minified = glyph_origin_on(viewport, TextSnap::WhenMinified, physical)?;
        let never = glyph_origin_on(viewport, TextSnap::Never, physical)?;
        assert_eq!(minified, always, "at {physical}");
        assert_ne!(minified, never, "at {physical}");
        let on_the_grid = minified * scale;
        assert!(
            (on_the_grid - on_the_grid.round()).abs().max_element() < 1e-3,
            "{on_the_grid} is not on the scene's pixels"
        );
    }
    Ok(())
}

#[test]
fn text_that_snaps_when_minified_snaps_when_only_one_axis_is_smaller() -> Result<()> {
    let viewport = ViewportConfig::stretch(uvec2(640, 480));
    let physical = uvec2(640, 240);
    let always = glyph_origin_on(viewport, TextSnap::Always, physical)?;
    let minified = glyph_origin_on(viewport, TextSnap::WhenMinified, physical)?;
    assert_eq!(minified, always);
    assert_ne!(
        minified,
        glyph_origin_on(viewport, TextSnap::Never, physical)?
    );
    Ok(())
}

#[test]
fn bitmap_font_page_identity_does_not_depend_on_output_scale() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let font = renderer.create_bitmap_font(simple_bitmap_font()?)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_text(TextInit::new(font, layer).text("A").font_size_px(8))?;

    let logical_size = renderer.viewport().size;
    let one_x = first_text_quad(&mut renderer, logical_size);
    let two_x = first_text_quad(&mut renderer, logical_size * 2);
    let RenderTexture::BitmapFontPage { page: one_page, .. } = one_x.texture else {
        panic!("expected bitmap font page");
    };
    let RenderTexture::BitmapFontPage { page: two_page, .. } = two_x.texture else {
        panic!("expected bitmap font page");
    };

    assert_eq!(one_page.font_id, two_page.font_id);
    assert_eq!(one_page.page_id, two_page.page_id);
    assert_eq!(one_page.revision, two_page.revision);
    Ok(())
}

#[test]
fn reduced_texture_caps_prune_ttf_atlases_and_skip_text() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let font = renderer.create_ttf_font(kenney_ttf())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_text(TextInit::new(font, layer).text("A").font_size_px(24))?;
    let logical_size = renderer.viewport().size;

    assert!(!text_quads(&mut renderer, logical_size).is_empty());
    refresh_renderer_backend_caps_for_reset(
        &mut renderer,
        RendererBackendCaps {
            max_texture_size: uvec2(256, 256),
            max_logical_viewport_size: uvec2(16_384, 16_384),
            uploads_textures: false,
            grey_textures: false,
        },
    )?;

    assert!(text_quads(&mut renderer, logical_size).is_empty());
    Ok(())
}

fn simple_bitmap_font() -> Result<BitmapFontData> {
    let page =
        BitmapFontPageData::rgba(BitmapFontPageId::new(0), uvec2(8, 8), vec![255; 8 * 8 * 4])?;
    BitmapFontData::builder(BitmapFontMetrics::native_glyph_height_px(8))
        .default_advance_px(4.0)
        .space_advance_px(4.0)
        .page(page)
        .glyph(
            BitmapGlyph::new('A')
                .page(BitmapFontPageId::new(0))
                .source_rect(BitmapGlyphRect::xywh(0, 0, 4, 6)?)
                .advance_px(4.0),
        )
        .build()
}
