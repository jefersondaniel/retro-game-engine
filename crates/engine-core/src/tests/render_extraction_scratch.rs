//! Focused tests for host-owned render primitive scratch reuse.
//!
//! These checks exercise the doc-hidden host extraction seam directly so host
//! render loops can reuse outer primitive storage without teaching game-facing
//! renderer APIs about backend scratch ownership.

use super::*;
use crate::allocation_counter::count_allocations;
use crate::host::{extract_render_primitives_into, RenderPrimitiveScratch, RendererOutputContext};

fn output_context(renderer: &Renderer) -> RendererOutputContext {
    RendererOutputContext::from_projection_fit(
        renderer
            .viewport()
            .fit_to_physical_output(renderer.viewport().size),
    )
}

fn tiny_bitmap_font() -> BitmapFontData {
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
fn scratch_reuses_capacity_and_clear_drops_contents() -> Result<()> {
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(2, 2, vec![255; 16])?)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    for _ in 0..8 {
        renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?;
    }

    let mut scratch = RenderPrimitiveScratch::default();
    let context = output_context(&renderer);
    extract_render_primitives_into(&mut renderer, context, &mut scratch);
    assert_eq!(scratch.len(), 8);
    assert!(!scratch.is_empty());
    let capacity = scratch.capacity();

    let mut empty_renderer = Renderer::new(RendererConfig::default())?;
    let empty_context = output_context(&empty_renderer);
    extract_render_primitives_into(&mut empty_renderer, empty_context, &mut scratch);
    assert!(scratch.as_slice().is_empty());
    assert_eq!(scratch.capacity(), capacity);

    extract_render_primitives_into(&mut renderer, context, &mut scratch);
    assert_eq!(scratch.len(), 8);
    scratch.clear();
    assert!(scratch.is_empty());
    assert_eq!(scratch.capacity(), capacity);
    Ok(())
}

#[test]
fn warmed_sprite_extraction_allocates_zero_after_capacity_is_reused() -> Result<()> {
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(2, 2, vec![255; 16])?)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    for _ in 0..1_024 {
        renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?;
    }

    let mut scratch = RenderPrimitiveScratch::new();
    let context = output_context(&renderer);
    extract_render_primitives_into(&mut renderer, context, &mut scratch);
    scratch.clear();

    let allocations = count_allocations(|| {
        extract_render_primitives_into(&mut renderer, context, &mut scratch);
    });
    assert_eq!(allocations, 0);
    assert_eq!(scratch.len(), 1_024);
    Ok(())
}

#[test]
fn warmed_ttf_text_extraction_allocates_zero_after_glyphs_are_resident() -> Result<()> {
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let font = renderer.create_ttf_font(super::kenney_ttf())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_text(
        TextInit::new(font, layer)
            .text("Score 123")
            .font_size_px(24),
    )?;

    let mut scratch = RenderPrimitiveScratch::new();
    let context = output_context(&renderer);
    extract_render_primitives_into(&mut renderer, context, &mut scratch);
    scratch.clear();

    let allocations = count_allocations(|| {
        extract_render_primitives_into(&mut renderer, context, &mut scratch);
    });
    assert_eq!(allocations, 0);
    assert!(!scratch.is_empty());
    Ok(())
}

#[test]
fn warmed_bitmap_text_extraction_allocates_zero_after_pages_are_resident() -> Result<()> {
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let font = renderer.create_bitmap_font(tiny_bitmap_font())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_text(TextInit::new(font, layer).text("A B").font_size_px(4))?;

    let mut scratch = RenderPrimitiveScratch::new();
    let context = output_context(&renderer);
    extract_render_primitives_into(&mut renderer, context, &mut scratch);
    scratch.clear();

    let allocations = count_allocations(|| {
        extract_render_primitives_into(&mut renderer, context, &mut scratch);
    });
    assert_eq!(allocations, 0);
    assert!(!scratch.is_empty());
    Ok(())
}

#[test]
fn mesh_extraction_residual_allocation_is_labeled() -> Result<()> {
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(2, 2, vec![255; 16])?)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_mesh(MeshInit::new(
        layer,
        MeshSource::Image(image),
        super::unit_quad_geometry()?,
    ))?;

    let mut scratch = RenderPrimitiveScratch::new();
    let context = output_context(&renderer);
    extract_render_primitives_into(&mut renderer, context, &mut scratch);
    scratch.clear();

    let allocations = count_allocations(|| {
        extract_render_primitives_into(&mut renderer, context, &mut scratch);
    });

    assert!(
        allocations > 0,
        "RenderMesh still owns extracted vertex/index Vecs; this expected residual is tracked in spec/backlog.md"
    );
    assert_eq!(scratch.len(), 1);
    Ok(())
}
