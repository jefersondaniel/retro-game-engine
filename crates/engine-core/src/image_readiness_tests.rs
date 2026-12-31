//! Focused tests for image readiness and renderer-owned install semantics.

use std::sync::Arc;

use super::*;

fn complete_image_load(
    assets: &mut Assets,
    renderer: &mut Renderer,
    path: &str,
    data: ImageData,
) -> Result<Image> {
    let channels = assets.load_channels().expect("channels");
    let image = assets.load_image(path);
    let request = channels.requests.recv().expect("request");
    channels.completions.send(CompletedLoad {
        id: request.id,
        result: Ok(LoadedAsset::Image(data)),
    })?;
    assets.prepare()?;
    assets.prepare_renderer(renderer)?;
    Ok(image)
}

#[test]
fn rgba8_rejects_zero_dimensions_and_overflow() {
    let zero_width = ImageData::rgba8(0, 1, Vec::new()).expect_err("zero width should fail");
    assert!(zero_width.to_string().contains("non-zero"));

    let zero_height = ImageData::rgba8(1, 0, Vec::new()).expect_err("zero height should fail");
    assert!(zero_height.to_string().contains("non-zero"));

    let overflow = ImageData::rgba8(u32::MAX, u32::MAX, Vec::new())
        .expect_err("overflowing dimensions should fail");
    assert!(overflow.to_string().contains("overflows"));
}

#[test]
fn image_becomes_ready_without_retained_renderer_reference() -> Result<()> {
    let mut runtime = host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let mut renderer = runtime.take_renderer(RendererConfig::default())?;
    let image = complete_image_load(
        &mut assets,
        &mut renderer,
        "solo.png",
        ImageData::rgba8(1, 1, vec![255, 0, 0, 255])?,
    )?;

    assert_eq!(renderer.image_status(image)?, ResourceStatus::Ready);
    assert_eq!(renderer.image_install_stats().installed_images, 1);
    assert_eq!(renderer.image_install_stats().installed_bytes, 4);
    Ok(())
}

#[test]
fn drain_all_image_installs_records_batch_count_and_bytes() -> Result<()> {
    let mut runtime = host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let channels = assets.load_channels().expect("channels");
    let images = [
        assets.load_image("one.png"),
        assets.load_image("two.png"),
        assets.load_image("three.png"),
    ];
    for size in [1, 2, 3] {
        let request = channels.requests.recv().expect("request");
        channels.completions.send(CompletedLoad {
            id: request.id,
            result: Ok(LoadedAsset::Image(ImageData::rgba8(
                size,
                1,
                vec![255; size as usize * 4],
            )?)),
        })?;
    }

    let mut renderer = runtime.take_renderer(RendererConfig::default())?;
    assets.prepare()?;
    assets.prepare_renderer(&mut renderer)?;

    for image in images {
        assert_eq!(renderer.image_status(image)?, ResourceStatus::Ready);
    }
    assert_eq!(renderer.image_install_stats().installed_images, 3);
    assert_eq!(renderer.image_install_stats().installed_bytes, 24);
    Ok(())
}

#[test]
fn installed_image_snapshot_shares_decoded_pixel_backing() -> Result<()> {
    let mut runtime = host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let mut renderer = runtime.take_renderer(RendererConfig::default())?;
    let data = ImageData::rgba8(2, 2, vec![128; 16])?;
    let decoded_pixels = data.pixels_arc();
    let image = complete_image_load(&mut assets, &mut renderer, "shared.png", data)?;
    let snapshot = renderer
        .image_ready_snapshot(image)
        .expect("image should be installed");

    assert!(std::ptr::eq(
        &*decoded_pixels,
        snapshot.pixels.in_memory().expect("kept in memory")
    ));
    Ok(())
}

#[test]
fn pending_region_validates_when_source_image_installs_without_sprite_scan() -> Result<()> {
    let mut runtime = host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let channels = assets.load_channels().expect("channels");
    let image = assets.load_image("sheet.png");
    let request = channels.requests.recv().expect("request");
    let mut renderer = runtime.take_renderer(RendererConfig::default())?;
    let sheet = renderer.create_sprite_sheet(image)?;
    let region = renderer.sprite_region(&sheet, SpriteRegionRect::new(16, 0, 16, 16)?)?;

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

    assert_eq!(
        renderer.sprite_region_status(region)?,
        ResourceStatus::Ready
    );
    Ok(())
}

#[test]
fn failed_source_image_fails_dependent_region_without_sprite_scan() -> Result<()> {
    let mut runtime = host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let channels = assets.load_channels().expect("channels");
    let image = assets.load_image("missing.png");
    let request = channels.requests.recv().expect("request");
    let mut renderer = runtime.take_renderer(RendererConfig::default())?;
    let sheet = renderer.create_sprite_sheet(image)?;
    let region = renderer.sprite_region(&sheet, SpriteRegionRect::new(0, 0, 16, 16)?)?;

    channels
        .completions
        .send(CompletedLoad::failed(&request, "missing"))?;
    assets.prepare()?;
    assets.prepare_renderer(&mut renderer)?;

    assert_eq!(
        renderer.sprite_region_status(region)?,
        ResourceStatus::Failed
    );
    let error = renderer
        .sprite_region_error(region)?
        .expect("region should fail");
    assert!(error.contains("sprite sheet source image failed"));
    assert!(error.contains("missing"));
    Ok(())
}

#[test]
fn public_rgba_variant_is_validated_at_direct_and_async_acceptance() -> Result<()> {
    for (width, height, bytes) in [(0, 1, 0), (1, 0, 0), (2, 2, 4), (1, 1, 8)] {
        let data = ImageData::Rgba8 {
            width,
            height,
            pixels: Arc::from(vec![0; bytes]),
            alpha: AlphaMode::Straight,
            filter: TextureFilter::Nearest,
            source: None,
        };
        let mut runtime = host::RuntimeBuilder::new()?;
        let mut assets = runtime.take_assets()?;
        let mut renderer = runtime.take_renderer(RendererConfig::default())?;
        assert!(renderer.create_image(data.clone()).is_err());
        let image = complete_image_load(&mut assets, &mut renderer, "invalid.png", data)?;
        assert_eq!(renderer.image_status(image)?, ResourceStatus::Failed);
        assert!(renderer.image_error(image)?.is_some());
        assert_eq!(renderer.image_install_stats().installed_images, 0);
    }
    Ok(())
}
