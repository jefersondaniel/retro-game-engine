//! `Renderer::prewarm` requests textures without drawing (ADR 0020).
//!
//! Exercise extraction without a GPU: requests become zero-area quads after
//! every real primitive, one per distinct upload, tiles included, and last a
//! single render.

use super::*;

fn variant_of(
    renderer: &mut Renderer,
    image: IndexedImage,
    color: Color,
) -> Result<PaletteVariant> {
    renderer.palette_variant(
        image,
        Palette::from_colors(vec![color; 4])?,
        MaskPolicy::Opaque,
    )
}

fn is_prewarm(quad: &RenderQuad) -> bool {
    quad.positions
        .iter()
        .all(|position| *position == Vec2::ZERO)
}

#[test]
fn prewarm_appends_one_zero_area_quad_per_distinct_upload_after_real_draws() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let a = renderer.create_indexed_image(IndexedImageData::new(2, 2, vec![1; 4])?)?;
    let b = renderer.create_indexed_image(IndexedImageData::new(3, 1, vec![2; 3])?)?;
    // Two palettes of `a` and one of `b`: one index atlas page, one palette
    // page, so a single upload set.
    let a1 = variant_of(&mut renderer, a, Color::WHITE)?;
    let a2 = variant_of(&mut renderer, a, Color::BLACK)?;
    let b1 = variant_of(&mut renderer, b, Color::WHITE)?;
    let image = renderer.create_image(ImageData::rgba8(1, 1, vec![255; 4])?)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_sprite(
        SpriteSource::Image(image),
        SpriteInit::new(layer).position(vec2(5.0, 5.0)),
    )?;
    for source in [a1, a2, b1].map(SpriteSource::PaletteVariant) {
        renderer.prewarm(&source);
    }
    renderer.prewarm(&SpriteSource::Image(image));

    let quads = renderer.render_quads();
    assert_eq!(quads.len(), 3, "the sprite, the atlas page, and the image");
    assert!(!is_prewarm(&quads[0]), "real draws come first");
    assert!(quads[1..].iter().all(is_prewarm));
    assert!(matches!(quads[1].texture, RenderTexture::Indexed { .. }));
    assert!(matches!(quads[2].texture, RenderTexture::Image { .. }));

    // Requests last one render.
    assert_eq!(renderer.render_quads().len(), 1);
    Ok(())
}

#[test]
fn prewarm_of_an_oversized_image_requests_every_tile() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig {
        backend_caps: RendererBackendCaps {
            max_texture_size: uvec2(4, 4),
            ..RendererBackendCaps::default()
        },
        ..RendererConfig::default()
    })?;
    assert_eq!(renderer.max_texture_size(), 4);
    let image = renderer.create_image(ImageData::rgba8(10, 6, vec![255; 10 * 6 * 4])?)?;
    renderer.prewarm(&SpriteSource::Image(image));

    let quads = renderer.render_quads();
    // Columns 0..4, 4..8, 8..10 by rows 0..4, 4..6.
    assert_eq!(quads.len(), 6);
    for quad in &quads {
        assert!(is_prewarm(quad));
        let RenderTexture::Image { snapshot, .. } = &quad.texture else {
            panic!("expected an image tile");
        };
        assert!(snapshot.width <= 4 && snapshot.height <= 4);
        assert_eq!((quad.source_rect.x, quad.source_rect.y), (0, 0));
    }
    Ok(())
}
