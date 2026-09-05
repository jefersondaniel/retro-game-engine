//! Lower-cap graphics resets preserve handles while hiding unsupported textures.
//!
//! Exercise the public host reset seam without a GPU, including atlas readiness,
//! palette aliases, mutation rejection, and completions installed after reset.

use super::*;

fn shrink_caps(renderer: &mut Renderer) -> Result<()> {
    host::refresh_renderer_backend_caps_for_reset(
        renderer,
        RendererBackendCaps {
            max_texture_size: uvec2(2, 2),
            ..RendererBackendCaps::default()
        },
    )
}

fn palette() -> Palette {
    Palette::from_colors(vec![Color::WHITE]).unwrap()
}

#[test]
fn lower_caps_hide_oversized_images_and_variants_without_destroying_items() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let big_image = renderer.create_image(ImageData::rgba8(4, 4, vec![255; 64])?)?;
    let small_image = renderer.create_image(ImageData::rgba8(2, 2, vec![255; 16])?)?;
    let atlas = renderer.create_atlas(big_image)?;
    let region = renderer.atlas_region(&atlas, AtlasRegionRect::new(0, 0, 1, 1)?)?;
    let big_indexed = renderer.create_indexed_image(IndexedImageData::new(4, 4, vec![0; 16])?)?;
    let small_indexed = renderer.create_indexed_image(IndexedImageData::new(2, 2, vec![0; 4])?)?;
    let big_variant = renderer.palette_variant(big_indexed, palette(), MaskPolicy::Opaque)?;
    let alias = renderer.palette_variant(big_indexed, palette(), MaskPolicy::Opaque)?;
    assert_eq!(alias, big_variant);
    let small_variant = renderer.palette_variant(small_indexed, palette(), MaskPolicy::Opaque)?;
    let big_sprite =
        renderer.create_sprite(SpriteSource::Image(big_image), SpriteInit::new(layer))?;
    let atlas_sprite =
        renderer.create_sprite(SpriteSource::AtlasRegion(region), SpriteInit::new(layer))?;
    let variant_sprite = renderer.create_sprite(
        SpriteSource::PaletteVariant(big_variant),
        SpriteInit::new(layer),
    )?;
    let small_sprite =
        renderer.create_sprite(SpriteSource::Image(small_image), SpriteInit::new(layer))?;
    let small_variant_sprite = renderer.create_sprite(
        SpriteSource::PaletteVariant(small_variant),
        SpriteInit::new(layer),
    )?;
    assert_eq!(renderer.render_quads().len(), 5);

    shrink_caps(&mut renderer)?;

    assert_eq!(renderer.image_status(big_image)?, ResourceStatus::Failed);
    assert!(renderer
        .image_error(big_image)?
        .unwrap()
        .contains("after graphics reset"));
    assert_eq!(
        renderer.atlas_region_status(region)?,
        ResourceStatus::Failed
    );
    assert!(renderer
        .atlas_region_error(region)?
        .unwrap()
        .contains("after graphics reset"));
    assert_eq!(renderer.image_status(small_image)?, ResourceStatus::Ready);
    let visible = renderer.render_quads();
    assert_eq!(visible.len(), 2);
    assert!(visible
        .iter()
        .all(|quad| [small_sprite, small_variant_sprite].contains(&quad.item)));
    for item in [big_sprite, atlas_sprite, variant_sprite] {
        renderer.update_sprite(item, SpriteMutation::new().z(1))?;
    }
    let error = renderer
        .update_palette_variant(alias, palette())
        .unwrap_err();
    assert!(error.to_string().contains("after graphics reset"));
    // Cached and previously unseen palette requests both honor the refreshed caps.
    assert!(renderer
        .palette_variant(big_indexed, palette(), MaskPolicy::Opaque)
        .is_err());
    assert!(renderer
        .palette_variant(big_indexed, palette(), MaskPolicy::Index0Transparent)
        .is_err());
    renderer.update_palette_variant(small_variant, Palette::from_colors(vec![Color::BLACK])?)?;
    assert_eq!(renderer.render_quads().len(), 2);

    // A later larger cap does not silently revive failed aliases. Explicit
    // destruction and creation can use the still-valid indexed CPU source.
    host::refresh_renderer_backend_caps_for_reset(&mut renderer, RendererBackendCaps::default())?;
    assert!(renderer.update_palette_variant(alias, palette()).is_err());
    assert_eq!(renderer.image_status(big_image)?, ResourceStatus::Failed);
    assert_eq!(renderer.render_quads().len(), 2);
    renderer.destroy_palette_variant(big_variant)?;
    renderer.destroy_palette_variant(alias)?;
    assert!(renderer
        .update_palette_variant(alias, palette())
        .unwrap_err()
        .is::<StaleHandle>());
    let recreated = renderer.palette_variant(big_indexed, palette(), MaskPolicy::Opaque)?;
    assert_ne!(recreated, alias);
    renderer.create_sprite(
        SpriteSource::PaletteVariant(recreated),
        SpriteInit::new(layer),
    )?;
    assert_eq!(renderer.render_quads().len(), 3);
    renderer.unload_image(big_image)?;
    assert!(renderer
        .image_status(big_image)
        .unwrap_err()
        .is::<StaleHandle>());
    assert!(renderer
        .atlas_region_status(region)
        .unwrap_err()
        .is::<StaleHandle>());
    Ok(())
}

#[test]
fn reset_caps_fail_pending_atlases_before_or_after_completion_settles() -> Result<()> {
    for settle_before_reset in [false, true] {
        let mut builder = host::RuntimeBuilder::new()?;
        let mut assets = builder.take_assets()?;
        let mut renderer = builder.take_renderer(RendererConfig::default())?;
        let channels = assets.load_channels().unwrap();
        let image = assets.load_image("oversized.png");
        let request = channels.requests.recv().unwrap();
        let atlas = renderer.create_atlas(image)?;
        let region = renderer.atlas_region(&atlas, AtlasRegionRect::new(0, 0, 1, 1)?)?;
        channels.completions.send(CompletedLoad {
            id: request.id,
            result: Ok(LoadedAsset::Image(ImageData::rgba8(4, 4, vec![255; 64])?)),
        })?;
        if settle_before_reset {
            assets.prepare()?;
        }
        shrink_caps(&mut renderer)?;
        assets.prepare()?;
        assets.prepare_renderer(&mut renderer)?;
        assert_eq!(renderer.image_status(image)?, ResourceStatus::Failed);
        assert_eq!(
            renderer.atlas_region_status(region)?,
            ResourceStatus::Failed
        );
        assert!(renderer
            .atlas_region_error(region)?
            .unwrap()
            .contains("exceed backend max"));
        assert_eq!(renderer.image_install_stats().installed_images, 0);
    }
    Ok(())
}
