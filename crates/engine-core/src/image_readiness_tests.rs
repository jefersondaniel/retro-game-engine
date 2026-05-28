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
fn image_becomes_ready_without_retained_renderer_reference() -> Result<()> {
    let mut assets = Assets::new();
    let mut renderer = Renderer::new(RendererConfig::default())?;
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
    let mut assets = Assets::new();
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

    let mut renderer = Renderer::new(RendererConfig::default())?;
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
    let mut assets = Assets::new();
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let data = ImageData::rgba8(2, 2, vec![128; 16])?;
    let decoded_pixels = data.pixels_arc();
    let image = complete_image_load(&mut assets, &mut renderer, "shared.png", data)?;
    let snapshot = image
        .ready_snapshot_for_render()
        .expect("image should be installed");

    assert!(Arc::ptr_eq(&decoded_pixels, &snapshot.pixels));
    Ok(())
}

#[test]
fn pending_region_validates_when_source_image_installs_without_sprite_scan() -> Result<()> {
    let mut assets = Assets::new();
    let channels = assets.load_channels().expect("channels");
    let image = assets.load_image("sheet.png");
    let request = channels.requests.recv().expect("request");
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let atlas = renderer.create_atlas(image)?;
    let region = renderer.atlas_region(&atlas, AtlasRegionRect::new(16, 0, 16, 16)?)?;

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

    assert!(region.is_ready());
    Ok(())
}

#[test]
fn failed_source_image_fails_dependent_region_without_sprite_scan() -> Result<()> {
    let mut assets = Assets::new();
    let channels = assets.load_channels().expect("channels");
    let image = assets.load_image("missing.png");
    let request = channels.requests.recv().expect("request");
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let atlas = renderer.create_atlas(image)?;
    let region = renderer.atlas_region(&atlas, AtlasRegionRect::new(0, 0, 16, 16)?)?;

    channels
        .completions
        .send(CompletedLoad::failed(&request, "missing"))?;
    assets.prepare()?;
    assets.prepare_renderer(&mut renderer)?;

    assert!(region.is_failed());
    let error = region.error().expect("region should fail");
    assert!(error.contains("atlas source image failed"));
    assert!(error.contains("missing"));
    Ok(())
}
