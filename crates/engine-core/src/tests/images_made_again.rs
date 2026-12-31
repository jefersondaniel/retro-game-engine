//! Images whose pixels a game can make again (`ImageData::made_again_by`).

use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

const RED: [u8; 4] = [255, 0, 0, 255];

fn renderer(uploads_textures: bool, max_texture_size: UVec2) -> Result<Renderer> {
    test_renderer(RendererConfig {
        backend_caps: RendererBackendCaps {
            uploads_textures,
            max_texture_size,
            ..RendererBackendCaps::default()
        },
        ..RendererConfig::default()
    })
}

/// A 2 by 2 red image, and how often its pixels were made again.
fn red_image(renderer: &mut Renderer, filter: TextureFilter) -> Result<(Image, Arc<AtomicUsize>)> {
    let made = Arc::new(AtomicUsize::new(0));
    let count = made.clone();
    let data = ImageData::rgba8(2, 2, RED.repeat(4))?
        .with_filter(filter)
        .made_again_by(move || {
            count.fetch_add(1, Ordering::Relaxed);
            Some(RED.repeat(4))
        });
    Ok((renderer.create_image(data)?, made))
}

fn snapshot(renderer: &Renderer, image: Image) -> ImageSnapshot {
    renderer.image_ready_texture(image).expect("ready").0
}

#[test]
fn a_host_that_uploads_textures_lets_the_pixels_go_and_asks_for_them_again() -> Result<()> {
    let mut renderer = renderer(true, uvec2(64, 64))?;
    let (image, made) = red_image(&mut renderer, TextureFilter::Nearest)?;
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
    let mut renderer = renderer(false, uvec2(64, 64))?;
    let (image, made) = red_image(&mut renderer, TextureFilter::Nearest)?;
    for _ in 0..3 {
        let texture = snapshot(&renderer, image);
        assert_eq!(texture.pixels.in_memory(), Some(RED.repeat(4).as_slice()));
    }
    assert_eq!(made.load(Ordering::Relaxed), 0);
    Ok(())
}

/// What a frame that draws `renderer`'s scene hands the host to upload.
fn drawn(renderer: &mut Renderer) -> Vec<ImageSnapshot> {
    let mut primitives = Vec::new();
    renderer.render_primitives_into(&mut primitives);
    let textures = primitives.into_iter().map(|primitive| match primitive {
        RenderPrimitive::Quad(quad) => quad.texture,
        RenderPrimitive::Mesh(mesh) => mesh.texture,
    });
    textures
        .map(|texture| match texture {
            RenderTexture::Image { snapshot, .. } => snapshot,
            other => panic!("an image's texture: {other:?}"),
        })
        .collect()
}

#[test]
fn a_repeated_images_copy_takes_its_pixels_and_each_other_form_makes_them() -> Result<()> {
    let mut renderer = renderer(true, uvec2(64, 64))?;
    let (image, made) = red_image(&mut renderer, TextureFilter::Linear)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let mesh = renderer.create_mesh(
        MeshInit::new(layer, MeshSource::Image(image), unit_quad_geometry()?)
            .wrap(MeshWrap::REPEAT),
    )?;

    for _ in 0..3 {
        let textures = drawn(&mut renderer);
        let [copy] = &textures[..] else {
            panic!("one mesh: {textures:?}");
        };
        assert_eq!((copy.width, copy.height), (4, 4), "bordered");
        assert!(copy.pixels.in_memory().is_some(), "the copy stays");
    }
    assert_eq!(made.load(Ordering::Relaxed), 0);

    // The copy took the first pixels: repeating along another axis alone makes them, once.
    let across = MeshWrap::new(TextureWrap::Repeat, TextureWrap::ClampToEdge);
    renderer.update_mesh(mesh, MeshMutation::new().wrap(across))?;
    for _ in 0..3 {
        drawn(&mut renderer);
        assert_eq!(made.load(Ordering::Relaxed), 1);
    }
    // So does uploading the image itself.
    assert_eq!(&*snapshot(&renderer, image).pixels.read(), RED.repeat(4));
    assert_eq!(made.load(Ordering::Relaxed), 2);
    Ok(())
}

#[test]
fn an_oversized_images_tiles_take_its_pixels_and_never_make_them() -> Result<()> {
    let mut renderer = renderer(true, uvec2(1, 1))?;
    let (image, made) = red_image(&mut renderer, TextureFilter::Nearest)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?;

    for _ in 0..3 {
        let tiles = drawn(&mut renderer);
        assert_eq!(tiles.len(), 4);
        for tile in &tiles {
            assert_eq!(tile.pixels.in_memory(), Some(&RED[..]), "the tile stays");
        }
    }
    assert_eq!(made.load(Ordering::Relaxed), 0);
    // The tiles hold the only pixels: the image's own went.
    snapshot(&renderer, image).pixels.read();
    assert_eq!(made.load(Ordering::Relaxed), 1);
    Ok(())
}
