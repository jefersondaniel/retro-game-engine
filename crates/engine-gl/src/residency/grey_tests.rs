//! An opaque grey picture is uploaded, and counted against the budgets, at one
//! byte per texel where the host can draw it so
//! (`RendererBackendCaps::grey_textures`).

use super::*;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use engine_core::host::{render_primitives_for_host, RendererOutputContext, RuntimeBuilder};
use engine_core::{
    uvec2, ImageData, LayerConfig, Renderer, RendererBackendCaps, RendererConfig, SpriteInit,
    SpriteSource, ViewportConfig,
};

use crate::{Batch, BatchPlanner, BatchScratch, TextureFormat};

const SIDE: u32 = 256;
const TEXELS: usize = (SIDE * SIDE) as usize;

fn renderer(grey_textures: bool) -> Renderer {
    let config = RendererConfig {
        viewport: ViewportConfig::letterbox(uvec2(SIDE, SIDE)),
        backend_caps: RendererBackendCaps {
            uploads_textures: true,
            grey_textures,
            ..RendererBackendCaps::default()
        },
        ..RendererConfig::default()
    };
    let mut runtime = RuntimeBuilder::new().expect("runtime");
    runtime.take_renderer(config).expect("renderer")
}

fn grey(level: u8) -> Vec<u8> {
    [level, level, level, 255].repeat(TEXELS)
}

/// The batches of a frame that draws a sprite of each of `images`.
fn batches(renderer: &mut Renderer, images: Vec<ImageData>) -> Vec<Batch> {
    let layer = renderer
        .create_layer(LayerConfig::default())
        .expect("layer");
    for image in images {
        let image = renderer.create_image(image).expect("image");
        renderer
            .create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))
            .expect("sprite");
    }
    let fit = renderer
        .viewport()
        .fit_to_physical_output(uvec2(SIDE, SIDE));
    let context = RendererOutputContext::from_projection_fit(fit);
    let primitives = render_primitives_for_host(renderer, context);
    let planner = BatchPlanner::new(crate::test_support::webgl1_capabilities()).expect("planner");
    let mut scratch = BatchScratch::default();
    let frame = planner
        .build_frame_into(&primitives, &mut scratch)
        .expect("batches");
    frame.batches().to_vec()
}

fn image(pixels: Vec<u8>) -> ImageData {
    ImageData::rgba8(SIDE, SIDE, pixels).expect("image")
}

#[test]
fn grey_pictures_upload_and_count_one_byte_per_texel_where_the_host_draws_them() {
    // Two pictures of one byte per texel, but no RGBA8 one, fit the budget.
    let budget = 2 * TEXELS as u64;
    for (grey_textures, format, bytes) in [
        (true, TextureFormat::Index8, TEXELS),
        (false, TextureFormat::Rgba8, 4 * TEXELS),
    ] {
        let images = vec![image(grey(10)), image(grey(20))];
        let batches = batches(&mut renderer(grey_textures), images);
        let residency = TextureResidency::new();
        let mut scratch = TextureResidencyScratch::default();
        let plan = residency
            .plan_drawable_batch_frame_into(
                DrawableFrameIndex::new(1),
                &batches,
                batches.len(),
                &TextureResidencyPolicy::new(TextureResidentBudget::bytes(budget)),
                &mut scratch,
            )
            .expect("plan");
        let stats = plan.stats();
        assert_eq!(stats.resident_bytes, 2 * bytes as u64);
        assert_eq!(stats.resident_bytes <= budget, grey_textures);
        assert_eq!(stats.uploads.planned_upload_bytes.get(), 2 * bytes as u64);
        let uploads = batches.iter().map(|batch| batch.texture.upload_source());
        for (upload, level) in uploads.zip([10, 20]) {
            assert_eq!((upload.format(), upload.bytes()), (format, bytes as u64));
            let (sent, texels) = upload.texels();
            assert_eq!((sent, texels.len()), (format, bytes));
            assert_eq!(texels[0], level);
        }
    }
}

#[test]
fn a_picture_made_again_in_another_color_uploads_as_rgba8() {
    let changed = Arc::new(AtomicBool::new(false));
    let red = [255, 0, 0, 255].repeat(TEXELS);
    let make = {
        let (changed, red) = (changed.clone(), red.clone());
        move || {
            Some(if changed.load(Ordering::Relaxed) {
                red.clone()
            } else {
                grey(10)
            })
        }
    };
    let batches = batches(
        &mut renderer(true),
        vec![image(grey(10)).made_again_by(make)],
    );
    let upload = batches[0].texture.upload_source();
    for _ in 0..2 {
        let (format, texels) = upload.texels();
        assert_eq!(format, TextureFormat::Index8);
        assert_eq!(*texels, vec![10; TEXELS][..]);
    }
    changed.store(true, Ordering::Relaxed);
    let (format, texels) = upload.texels();
    assert_eq!(format, TextureFormat::Rgba8);
    assert_eq!(*texels, red[..]);
}
