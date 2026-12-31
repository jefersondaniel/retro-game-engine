//! Images whose pixels a game can make again (`ImageData::made_again_by`).

use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

const RED: [u8; 4] = [255, 0, 0, 255];

/// A 2 by 2 red image, and how often its pixels were made again.
fn red_image(uploads_textures: bool) -> Result<(Renderer, Image, Arc<AtomicUsize>)> {
    let mut renderer = test_renderer(RendererConfig {
        backend_caps: RendererBackendCaps {
            uploads_textures,
            ..RendererBackendCaps::default()
        },
        ..RendererConfig::default()
    })?;
    let made = Arc::new(AtomicUsize::new(0));
    let count = made.clone();
    let image = renderer.create_image(ImageData::rgba8(2, 2, RED.repeat(4))?.made_again_by(
        move || {
            count.fetch_add(1, Ordering::Relaxed);
            Some(RED.repeat(4))
        },
    ))?;
    Ok((renderer, image, made))
}

fn snapshot(renderer: &Renderer, image: Image) -> ImageSnapshot {
    renderer.image_ready_texture(image).expect("ready").0
}

#[test]
fn a_host_that_uploads_textures_lets_the_pixels_go_and_asks_for_them_again() -> Result<()> {
    let (renderer, image, made) = red_image(true)?;
    let texture = snapshot(&renderer, image);
    assert_eq!(texture.pixels.in_memory(), None);
    assert_eq!(&*texture.pixels.read(), RED.repeat(4));
    assert_eq!(made.load(Ordering::Relaxed), 0, "the first upload");
    assert_eq!(
        &*snapshot(&renderer, image).pixels.read(),
        RED.repeat(4),
        "an upload after the GPU's copy went"
    );
    assert_eq!(made.load(Ordering::Relaxed), 1);
    Ok(())
}

#[test]
fn a_host_that_draws_on_the_cpu_keeps_the_pixels() -> Result<()> {
    let (renderer, image, made) = red_image(false)?;
    for _ in 0..3 {
        let texture = snapshot(&renderer, image);
        assert_eq!(texture.pixels.in_memory(), Some(RED.repeat(4).as_slice()));
    }
    assert_eq!(made.load(Ordering::Relaxed), 0);
    Ok(())
}
