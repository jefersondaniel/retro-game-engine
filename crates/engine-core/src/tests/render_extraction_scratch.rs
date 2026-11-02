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
    let mut renderer = test_renderer(RendererConfig::default())?;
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

    let mut empty_renderer = test_renderer(RendererConfig::default())?;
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
    let mut renderer = test_renderer(RendererConfig::default())?;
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
    let mut renderer = test_renderer(RendererConfig::default())?;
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
    let mut renderer = test_renderer(RendererConfig::default())?;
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
fn warmed_mesh_extraction_does_not_allocate() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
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

    // Extracted meshes share the item's geometry (an `Arc` clone).
    assert_eq!(allocations, 0);
    assert_eq!(scratch.len(), 1);
    Ok(())
}

#[test]
fn resending_depths_each_frame_allocates_zero() -> Result<()> {
    // Games that redescribe every item each frame send `z` even when it did
    // not change; that must not rebuild and re-sort the draw order.
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(2, 2, vec![255; 16])?)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let mut items = Vec::new();
    for index in 0..1_024 {
        items.push(renderer.create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(layer).z(index % 7),
        )?);
    }

    let mut scratch = RenderPrimitiveScratch::new();
    let context = output_context(&renderer);
    extract_render_primitives_into(&mut renderer, context, &mut scratch);
    scratch.clear();

    let allocations = count_allocations(|| {
        for (index, item) in items.iter().enumerate() {
            let mutation = SpriteMutation::new()
                .z(index as i32 % 7)
                .position(vec2((index % 512) as f32, 0.0));
            renderer.update_sprite(*item, mutation).unwrap();
        }
        extract_render_primitives_into(&mut renderer, context, &mut scratch);
    });
    assert_eq!(allocations, 0);
    assert_eq!(scratch.len(), 1_024);
    Ok(())
}

#[test]
fn a_changed_depth_still_reorders_without_allocating() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(2, 2, vec![255; 16])?)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let mut items = Vec::new();
    for index in 0..1_024 {
        items.push(
            renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer).z(index))?,
        );
    }

    let mut scratch = RenderPrimitiveScratch::new();
    let context = output_context(&renderer);
    extract_render_primitives_into(&mut renderer, context, &mut scratch);
    scratch.clear();

    // Reverse the order: the last item now draws first.
    let allocations = count_allocations(|| {
        for (index, item) in items.iter().enumerate() {
            renderer
                .update_sprite(*item, SpriteMutation::new().z(-(index as i32)))
                .unwrap();
        }
        extract_render_primitives_into(&mut renderer, context, &mut scratch);
    });
    assert_eq!(allocations, 0);
    renderer.update_sprite(items[0], SpriteMutation::new().position(vec2(5.0, 0.0)))?;
    renderer.update_sprite(items[1_023], SpriteMutation::new().position(vec2(9.0, 0.0)))?;
    scratch.clear();
    extract_render_primitives_into(&mut renderer, context, &mut scratch);
    let first = format!("{:?}", scratch.as_slice()[0]);
    let last = format!("{:?}", scratch.as_slice()[1_023]);
    assert!(first.contains("9.0"), "{first}");
    assert!(last.contains("5.0"), "{last}");
    Ok(())
}

#[test]
fn toggling_visibility_each_frame_allocates_zero() -> Result<()> {
    // A pool whose visible count changes every frame hides and shows items
    // instead of destroying and creating them.
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(2, 2, vec![255; 16])?)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let mut items = Vec::new();
    for _ in 0..1_024 {
        items.push(renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?);
    }

    let mut scratch = RenderPrimitiveScratch::new();
    let context = output_context(&renderer);
    extract_render_primitives_into(&mut renderer, context, &mut scratch);
    scratch.clear();

    let allocations = count_allocations(|| {
        for (index, item) in items.iter().enumerate() {
            renderer
                .update_sprite(*item, SpriteMutation::new().visible(index < 300))
                .unwrap();
        }
        extract_render_primitives_into(&mut renderer, context, &mut scratch);
    });
    assert_eq!(allocations, 0);
    assert_eq!(scratch.len(), 300);
    Ok(())
}

#[test]
fn warmed_extraction_that_culls_allocates_zero() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(2, 2, vec![255; 16])?)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    for index in 0..512 {
        // Every other sprite lies beyond the right edge of the 640-wide view.
        let x = if index % 2 == 0 { 10.0 } else { 2_000.0 };
        renderer.create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(layer).position(vec2(x, index as f32)),
        )?;
    }
    let mut scratch = RenderPrimitiveScratch::new();
    let context = output_context(&renderer);
    extract_render_primitives_into(&mut renderer, context, &mut scratch);
    scratch.clear();

    let allocations = count_allocations(|| {
        extract_render_primitives_into(&mut renderer, context, &mut scratch);
    });
    assert_eq!(allocations, 0);
    assert_eq!((scratch.len(), scratch.culled_items()), (240, 272));
    Ok(())
}
