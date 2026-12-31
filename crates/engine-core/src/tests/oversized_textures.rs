//! Images larger than the maximum texture size draw as tiles (ADR 0030).
//!
//! Exercise extraction without a GPU: sprites over oversized images, sprite
//! regions, and indexed variants split into one quad per covered tile, a reset
//! to different caps re-tiles instead of failing resources, and meshes skip
//! sources they cannot draw.

use super::*;

fn capped_renderer(max: u32) -> Result<Renderer> {
    test_renderer(RendererConfig {
        backend_caps: RendererBackendCaps {
            max_texture_size: uvec2(max, max),
            ..RendererBackendCaps::default()
        },
        ..RendererConfig::default()
    })
}

fn reset_caps(renderer: &mut Renderer, max: u32) -> Result<()> {
    host::refresh_renderer_backend_caps_for_reset(
        renderer,
        RendererBackendCaps {
            max_texture_size: uvec2(max, max),
            ..RendererBackendCaps::default()
        },
    )
}

/// RGBA texels whose red channel is `x + 10 * y`, to check copied tiles.
fn numbered_image(width: u32, height: u32) -> Result<ImageData> {
    let pixels = (0..height)
        .flat_map(|y| (0..width).flat_map(move |x| [(x + 10 * y) as u8, 0, 0, 255]))
        .collect();
    ImageData::rgba8(width, height, pixels)
}

fn image_snapshot(quad: &RenderQuad) -> &ImageSnapshot {
    let RenderTexture::Image { snapshot, .. } = &quad.texture else {
        panic!("expected an image texture");
    };
    snapshot
}

#[test]
fn tiles_left_after_culling_stay_in_order() -> Result<()> {
    let mut renderer = capped_renderer(4)?;
    let image = renderer.create_image(numbered_image(12, 4)?)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    // The first of three tiles is wholly off the left edge.
    renderer.create_sprite(
        SpriteSource::Image(image),
        SpriteInit::new(layer).position(vec2(-5.0, 0.0)),
    )?;

    let lefts: Vec<f32> = renderer
        .render_quads()
        .iter()
        .map(|quad| quad.positions[0].x.round())
        .collect();

    assert_eq!(lefts, [-1.0, 3.0]);
    Ok(())
}

#[test]
fn oversized_image_sprite_draws_one_quad_per_tile() -> Result<()> {
    let mut renderer = capped_renderer(4)?;
    let image = renderer.create_image(numbered_image(10, 6)?)?;
    assert_eq!(renderer.image_status(image)?, ResourceStatus::Ready);
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?;

    let quads = renderer.render_quads();

    // Columns 0..4, 4..8, 8..10 by rows 0..4, 4..6.
    assert_eq!(quads.len(), 6);
    for quad in &quads {
        let snapshot = image_snapshot(quad);
        assert!(snapshot.width <= 4 && snapshot.height <= 4);
        assert_eq!(
            (quad.source_rect.width, quad.source_rect.height),
            (snapshot.width, snapshot.height)
        );
        assert_eq!((quad.source_rect.x, quad.source_rect.y), (0, 0));
    }
    let last = &quads[5];
    assert_eq!(last.positions[0], vec2(8.0, 4.0));
    assert_eq!(last.positions[3], vec2(10.0, 6.0));
    // Tile (4..8, 0..4) starts at texel (4, 0) and wraps at its own width.
    let second = image_snapshot(&quads[1]);
    assert_eq!(second.pixels.read()[0], 4);
    assert_eq!(second.pixels.read()[4 * 4], 14);
    // Tiles keep their texture ids from frame to frame.
    let ids = quads
        .iter()
        .map(|quad| image_snapshot(quad).id)
        .collect::<Vec<_>>();
    let again = renderer.render_quads();
    assert!(again
        .iter()
        .zip(&ids)
        .all(|(quad, id)| image_snapshot(quad).id == *id));
    Ok(())
}

#[test]
fn sprite_region_draws_only_the_tiles_it_covers() -> Result<()> {
    let mut renderer = capped_renderer(4)?;
    let image = renderer.create_image(numbered_image(10, 6)?)?;
    let sheet = renderer.create_sprite_sheet(image)?;
    let region = renderer.sprite_region(&sheet, SpriteRegionRect::new(3, 1, 2, 2)?)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_sprite(
        SpriteSource::SpriteRegion(region),
        SpriteInit::new(layer).position(vec2(100.0, 0.0)),
    )?;

    let quads = renderer.render_quads();

    assert_eq!(quads.len(), 2);
    assert_eq!(quads[0].source_rect, SpriteRegionRect::new(3, 1, 1, 2)?);
    assert_eq!(quads[1].source_rect, SpriteRegionRect::new(0, 1, 1, 2)?);
    assert_eq!(quads[0].positions[0], vec2(100.0, 0.0));
    assert_eq!(quads[0].positions[1], quads[1].positions[0]);
    assert_eq!(quads[1].positions[3], vec2(102.0, 2.0));
    Ok(())
}

#[test]
fn oversized_indexed_variants_tile_indices_and_keep_their_palette_row() -> Result<()> {
    let mut renderer = capped_renderer(2)?;
    let indexed = renderer.create_indexed_image(IndexedImageData::new(3, 1, vec![1, 2, 3])?)?;
    let palette = Palette::from_colors(vec![Color::WHITE; 4])?;
    let variant = renderer.palette_variant(indexed, palette, MaskPolicy::Opaque)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_sprite(
        SpriteSource::PaletteVariant(variant),
        SpriteInit::new(layer),
    )?;

    let quads = renderer.render_quads();

    assert_eq!(quads.len(), 2);
    let tiles = quads
        .iter()
        .map(|quad| match &quad.texture {
            RenderTexture::Indexed {
                indices,
                palette_row,
                ..
            } => (indices.indices.read().to_vec(), *palette_row),
            _ => panic!("expected an indexed texture"),
        })
        .collect::<Vec<_>>();
    assert_eq!(tiles, [(vec![1, 2], tiles[0].1), (vec![3], tiles[0].1)]);
    Ok(())
}

#[test]
fn reset_to_other_caps_retiles_instead_of_failing_resources() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = renderer.create_image(numbered_image(600, 2)?)?;
    let indexed = renderer.create_indexed_image(IndexedImageData::new(600, 1, vec![0; 600])?)?;
    let variant = renderer.palette_variant(
        indexed,
        Palette::from_colors(vec![Color::WHITE])?,
        MaskPolicy::Opaque,
    )?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?;
    renderer.create_sprite(
        SpriteSource::PaletteVariant(variant),
        SpriteInit::new(layer),
    )?;
    let whole = image_snapshot(&renderer.render_quads()[0]).id;

    reset_caps(&mut renderer, 300)?;
    assert_eq!(renderer.image_status(image)?, ResourceStatus::Ready);
    assert_eq!(renderer.render_quads().len(), 4);
    renderer.update_palette_variant(variant, Palette::from_colors(vec![Color::BLACK])?)?;

    reset_caps(&mut renderer, 8192)?;
    let quads = renderer.render_quads();
    assert_eq!(quads.len(), 2);
    assert_eq!(image_snapshot(&quads[0]).id, whole);
    Ok(())
}

#[test]
fn oversized_loads_install_and_their_regions_become_ready() -> Result<()> {
    let mut builder = host::RuntimeBuilder::new()?;
    let mut assets = builder.take_assets()?;
    let mut renderer = builder.take_renderer(RendererConfig::default())?;
    let channels = assets.load_channels().unwrap();
    let image = assets.load_image("oversized.png");
    let request = channels.requests.recv().unwrap();
    let sheet = renderer.create_sprite_sheet(image)?;
    let region = renderer.sprite_region(&sheet, SpriteRegionRect::new(0, 0, 1, 1)?)?;
    reset_caps(&mut renderer, 2)?;
    channels.completions.send(CompletedLoad {
        id: request.id,
        result: Ok(LoadedAsset::Image(numbered_image(4, 4)?)),
    })?;
    assets.prepare()?;
    assets.prepare_renderer(&mut renderer)?;
    renderer.prepare()?;

    assert_eq!(renderer.image_status(image)?, ResourceStatus::Ready);
    assert_eq!(
        renderer.sprite_region_status(region)?,
        ResourceStatus::Ready
    );
    assert_eq!(renderer.image_install_stats().installed_images, 1);
    Ok(())
}

#[test]
fn meshes_draw_nothing_from_oversized_sources_and_warn_once() -> Result<()> {
    let mut renderer = capped_renderer(2)?;
    let big = renderer.create_image(numbered_image(4, 4)?)?;
    let small = renderer.create_image(numbered_image(2, 2)?)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let big_mesh = renderer.create_mesh(MeshInit::new(
        layer,
        MeshSource::Image(big),
        unit_quad_geometry()?,
    ))?;
    let small_mesh = renderer.create_mesh(MeshInit::new(
        layer,
        MeshSource::Image(small),
        unit_quad_geometry()?,
    ))?;

    assert_eq!(renderer.render_primitives().len(), 1);
    assert!(renderer.mesh_warned_oversized(big_mesh));
    assert!(!renderer.mesh_warned_oversized(small_mesh));

    // A source that fits clears the warning and draws again.
    renderer.update_mesh(
        big_mesh,
        MeshMutation::new().source(MeshSource::Image(small)),
    )?;
    assert!(!renderer.mesh_warned_oversized(big_mesh));
    assert_eq!(renderer.render_primitives().len(), 2);
    Ok(())
}

#[test]
fn a_shrunk_image_fits_and_draws_on_a_mesh() -> Result<()> {
    let mut renderer = capped_renderer(2)?;
    let max_side = renderer.max_texture_size();
    let fitted = numbered_image(4, 4)?.shrunk_to_fit(max_side, ShrinkFilter::Nearest)?;
    assert_eq!(fitted.dimensions(), (2, 2));
    let image = renderer.create_image(fitted)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let mesh = renderer.create_mesh(MeshInit::new(
        layer,
        MeshSource::Image(image),
        unit_quad_geometry()?,
    ))?;

    assert_eq!(renderer.render_primitives().len(), 1);
    assert!(!renderer.mesh_warned_oversized(mesh));
    Ok(())
}

#[test]
fn unloading_an_oversized_image_removes_its_tiled_sprites() -> Result<()> {
    let mut renderer = capped_renderer(2)?;
    let image = renderer.create_image(numbered_image(4, 4)?)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?;
    assert_eq!(renderer.render_quads().len(), 4);

    renderer.unload_image(image)?;

    assert!(renderer.render_quads().is_empty());
    Ok(())
}
