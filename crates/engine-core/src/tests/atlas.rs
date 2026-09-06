//! Atlas resource behavior and batch-region API checks.

use super::*;

#[test]
fn atlas_region_rect_rejects_zero_dimensions() {
    assert!(AtlasRegionRect::new(0, 0, 0, 16).is_err());
    assert!(AtlasRegionRect::new(0, 0, 16, 0).is_err());
}

#[test]
fn ready_image_atlas_region_bounds_are_validated_synchronously() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(16, 16, vec![255; 16 * 16 * 4])?)?;
    let atlas = renderer.create_atlas(image)?;
    let error = renderer
        .atlas_region(&atlas, AtlasRegionRect::new(12, 0, 8, 8)?)
        .expect_err("out-of-bounds ready region should fail synchronously");
    assert!(error.to_string().contains("exceeds source image bounds"));
    Ok(())
}

#[test]
fn atlas_regions_batch_creates_ready_regions() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(32, 16, vec![255; 32 * 16 * 4])?)?;
    let atlas = renderer.create_atlas(image)?;
    let regions = renderer.atlas_regions(
        &atlas,
        [
            AtlasRegionRect::new(0, 0, 16, 16)?,
            AtlasRegionRect::new(16, 0, 16, 16)?,
        ],
    )?;

    assert_eq!(regions.len(), 2);
    assert!(regions
        .iter()
        .all(|region| renderer.atlas_region_status(*region).unwrap() == ResourceStatus::Ready));
    assert_eq!(
        renderer.atlas_region_rect(regions[1])?,
        AtlasRegionRect::new(16, 0, 16, 16)?
    );
    Ok(())
}

#[test]
fn atlas_regions_batch_rejects_invalid_ready_rect_without_partial_creation() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(16, 16, vec![255; 16 * 16 * 4])?)?;
    let atlas = renderer.create_atlas(image)?;
    let region_count_before = renderer.atlas_region_count();
    let error = renderer
        .atlas_regions(
            &atlas,
            [
                AtlasRegionRect::new(0, 0, 8, 8)?,
                AtlasRegionRect::new(12, 0, 8, 8)?,
            ],
        )
        .expect_err("out-of-bounds ready batch should fail synchronously");
    assert!(error.to_string().contains("exceeds source image bounds"));
    assert_eq!(renderer.atlas_region_count(), region_count_before);
    Ok(())
}

#[test]
fn atlas_regions_batch_rejects_zero_dimensions() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(16, 16, vec![255; 16 * 16 * 4])?)?;
    let atlas = renderer.create_atlas(image)?;
    let error = renderer
        .atlas_regions(
            &atlas,
            [AtlasRegionRect {
                x: 0,
                y: 0,
                width: 0,
                height: 8,
            }],
        )
        .expect_err("zero-sized batch rect should fail");
    assert!(error
        .to_string()
        .contains("width and height must be non-zero"));
    Ok(())
}

#[test]
fn atlas_regions_batch_ignores_inflated_upper_size_hint() -> Result<()> {
    struct InflatedHint {
        rect: Option<AtlasRegionRect>,
    }

    impl Iterator for InflatedHint {
        type Item = AtlasRegionRect;

        fn next(&mut self) -> Option<Self::Item> {
            self.rect.take()
        }

        fn size_hint(&self) -> (usize, Option<usize>) {
            (0, Some(usize::MAX))
        }
    }

    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(16, 16, vec![255; 16 * 16 * 4])?)?;
    let atlas = renderer.create_atlas(image)?;
    let regions = renderer.atlas_regions(
        &atlas,
        InflatedHint {
            rect: Some(AtlasRegionRect::new(0, 0, 8, 8)?),
        },
    )?;

    assert_eq!(regions.len(), 1);
    assert_eq!(
        renderer.atlas_region_status(regions[0])?,
        ResourceStatus::Ready
    );
    Ok(())
}

#[test]
fn atlas_regions_batch_preserves_pending_image_semantics() -> Result<()> {
    let mut runtime = host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let channels = assets.load_channels().expect("channels");
    let image = assets.load_image("sheet.png");
    let request = channels.requests.recv().expect("request");

    let mut renderer = runtime.take_renderer(RendererConfig::default())?;
    let atlas = renderer.create_atlas(image)?;
    let regions = renderer.atlas_regions(
        &atlas,
        [
            AtlasRegionRect::new(0, 0, 16, 16)?,
            AtlasRegionRect::new(16, 0, 16, 16)?,
        ],
    )?;

    assert!(regions
        .iter()
        .all(|region| renderer.atlas_region_status(*region).unwrap() != ResourceStatus::Ready));
    channels.completions.send(CompletedLoad {
        id: request.id,
        result: Ok(LoadedAsset::Image(ImageData::rgba8(
            32,
            16,
            vec![255; 32 * 16 * 4],
        )?)),
    })?;
    assets.prepare()?;
    assets.prepare_renderer(&mut renderer)?;
    renderer.prepare()?;

    assert!(regions
        .iter()
        .all(|region| renderer.atlas_region_status(*region).unwrap() == ResourceStatus::Ready));
    Ok(())
}

#[test]
fn atlas_regions_batch_reports_stale_atlas() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(16, 16, vec![255; 16 * 16 * 4])?)?;
    let atlas = renderer.create_atlas(image)?;
    renderer.destroy_atlas(atlas)?;

    let error = renderer
        .atlas_regions(&atlas, [AtlasRegionRect::new(0, 0, 8, 8)?])
        .expect_err("destroyed atlas should be stale");
    assert!(error.downcast_ref::<StaleHandle>().is_some());
    Ok(())
}

#[test]
fn atlas_region_from_loading_image_validates_after_prepare() -> Result<()> {
    let mut runtime = host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let channels = assets.load_channels().expect("channels");
    let image = assets.load_image("sheet.png");
    let request = channels.requests.recv().expect("request");

    let mut renderer = runtime.take_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let atlas = renderer.create_atlas(image)?;
    let region = renderer.atlas_region(&atlas, AtlasRegionRect::new(16, 0, 16, 16)?)?;
    renderer.create_sprite(SpriteSource::AtlasRegion(region), SpriteInit::new(layer))?;

    assert_ne!(renderer.atlas_region_status(region)?, ResourceStatus::Ready);
    assert!(renderer.render_sprites().is_empty());
    channels.completions.send(CompletedLoad {
        id: request.id,
        result: Ok(LoadedAsset::Image(ImageData::rgba8(
            32,
            16,
            vec![255; 32 * 16 * 4],
        )?)),
    })?;
    assets.prepare()?;
    assets.prepare_renderer(&mut renderer)?;
    renderer.prepare()?;

    assert_eq!(renderer.atlas_region_status(region)?, ResourceStatus::Ready);
    let sprites = renderer.render_sprites();
    assert_eq!(sprites.len(), 1);
    assert_eq!(sprites[0].source_rect, AtlasRegionRect::new(16, 0, 16, 16)?);
    assert_eq!(sprites[0].size, vec2(16.0, 16.0));
    Ok(())
}

#[test]
fn invalid_pending_atlas_region_becomes_stable_failed_region() -> Result<()> {
    let mut runtime = host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let channels = assets.load_channels().expect("channels");
    let image = assets.load_image("sheet.png");
    let request = channels.requests.recv().expect("request");

    let mut renderer = runtime.take_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let atlas = renderer.create_atlas(image)?;
    let region = renderer.atlas_region(&atlas, AtlasRegionRect::new(24, 0, 16, 16)?)?;
    renderer.create_sprite(SpriteSource::AtlasRegion(region), SpriteInit::new(layer))?;

    channels.completions.send(CompletedLoad {
        id: request.id,
        result: Ok(LoadedAsset::Image(ImageData::rgba8(
            32,
            16,
            vec![255; 32 * 16 * 4],
        )?)),
    })?;
    assets.prepare()?;
    assets.prepare_renderer(&mut renderer)?;
    renderer.prepare()?;
    renderer.prepare()?;

    assert_eq!(
        renderer.atlas_region_status(region)?,
        ResourceStatus::Failed
    );
    assert!(renderer
        .atlas_region_error(region)?
        .unwrap()
        .contains("exceeds source image bounds"));
    assert!(renderer.render_sprites().is_empty());
    Ok(())
}

#[test]
fn failed_source_image_fails_pending_atlas_region() -> Result<()> {
    let mut runtime = host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let channels = assets.load_channels().expect("channels");
    let image = assets.load_image("missing.png");
    let request = channels.requests.recv().expect("request");

    let mut renderer = runtime.take_renderer(RendererConfig::default())?;
    let atlas = renderer.create_atlas(image)?;
    let region = renderer.atlas_region(&atlas, AtlasRegionRect::new(0, 0, 16, 16)?)?;
    channels
        .completions
        .send(CompletedLoad::failed(&request, "missing"))?;
    assets.prepare()?;
    assets.prepare_renderer(&mut renderer)?;
    renderer.prepare()?;

    assert_eq!(
        renderer.atlas_region_status(region)?,
        ResourceStatus::Failed
    );
    let error = renderer
        .atlas_region_error(region)?
        .expect("region should be failed");
    assert!(error.contains("atlas source image failed"));
    assert!(error.contains("missing.png"));
    assert!(error.contains("missing"));
    Ok(())
}
