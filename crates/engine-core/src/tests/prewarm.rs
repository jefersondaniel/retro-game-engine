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
    let atlas = renderer.create_atlas()?;
    let a = renderer.create_indexed_image_in(atlas, IndexedImageData::new(2, 2, vec![1; 4])?)?;
    let b = renderer.create_indexed_image_in(atlas, IndexedImageData::new(3, 1, vec![2; 3])?)?;
    // Two palettes of `a` and one of `b`: one atlas page, one palette page,
    // so a single upload set.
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

/// The stats a host reports after a render that deferred `deferred` uploads.
fn rendered(deferred: u32) -> RenderStats {
    RenderStats {
        deferred_texture_uploads: deferred,
        ..RenderStats::default()
    }
}

#[test]
fn pending_work_waits_for_this_frames_prewarm_requests_to_render() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(1, 1, vec![255; 4])?)?;
    let source = SpriteSource::Image(image);
    assert!(
        !renderer.has_pending_work(),
        "nothing rendered or requested"
    );

    // First loading-screen frame: the request has not rendered yet.
    renderer.prewarm(&source);
    assert!(renderer.has_pending_work());
    renderer.render_quads();
    assert!(renderer.has_pending_work(), "the host has not reported");
    renderer.record_render(&rendered(1));

    // Second frame: the upload was put off.
    renderer.prewarm(&source);
    assert!(renderer.has_pending_work());
    renderer.render_quads();
    renderer.record_render(&rendered(0));

    // Third frame: the same request was uploaded by the last render.
    renderer.prewarm(&source);
    assert!(!renderer.has_pending_work());

    // A source the last render did not prewarm is pending again.
    let other = renderer.create_image(ImageData::rgba8(2, 1, vec![255; 8])?)?;
    renderer.prewarm(&SpriteSource::Image(other));
    assert!(renderer.has_pending_work());
    Ok(())
}

#[test]
fn pending_work_waits_for_loading_images_and_ignores_failed_ones() -> Result<()> {
    let mut runtime = host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let channels = assets.load_channels().expect("channels");
    let drawn = assets.load_image("drawn.png");
    let drawn_request = channels.requests.recv().expect("request");
    let prewarmed = assets.load_image("prewarmed.png");
    let prewarmed_request = channels.requests.recv().expect("request");
    let mut renderer = runtime.take_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_sprite(SpriteSource::Image(drawn), SpriteInit::new(layer))?;

    // A retained sprite whose image is still loading.
    renderer.render_quads();
    renderer.record_render(&rendered(0));
    assert!(renderer.has_pending_work());

    // The sprite's image fails, so there is nothing to wait for; a
    // prewarmed image is still loading.
    channels
        .completions
        .send(CompletedLoad::failed(&drawn_request, "missing"))?;
    assets.prepare()?;
    assets.prepare_renderer(&mut renderer)?;
    renderer.prepare()?;
    renderer.prewarm(&SpriteSource::Image(prewarmed));
    renderer.render_quads();
    renderer.record_render(&rendered(0));
    renderer.prewarm(&SpriteSource::Image(prewarmed));
    assert!(renderer.has_pending_work());

    channels.completions.send(CompletedLoad {
        id: prewarmed_request.id,
        result: Ok(LoadedAsset::Image(ImageData::rgba8(1, 1, vec![255; 4])?)),
    })?;
    assets.prepare()?;
    assets.prepare_renderer(&mut renderer)?;
    renderer.prepare()?;
    renderer.prewarm(&SpriteSource::Image(prewarmed));
    renderer.render_quads();
    renderer.record_render(&rendered(0));
    renderer.prewarm(&SpriteSource::Image(prewarmed));
    assert!(!renderer.has_pending_work());
    Ok(())
}

/// The texture id and size of a quad's or mesh's image texture.
fn image_texture(texture: &RenderTexture) -> (u64, u32, u32) {
    let RenderTexture::Image { snapshot, .. } = texture else {
        panic!("expected an image texture: {texture:?}");
    };
    (snapshot.id, snapshot.width, snapshot.height)
}

#[test]
fn prewarming_a_mesh_wrap_uploads_the_copy_a_mesh_wrapping_so_later_samples() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let atlas = renderer.create_atlas()?;
    renderer.create_image_in(atlas, ImageData::rgba8(4, 4, vec![255; 64])?)?;
    let image = renderer.create_image_in(
        atlas,
        ImageData::rgba8(3, 2, vec![200; 24])?.with_filter(TextureFilter::Linear),
    )?;
    let source = MeshSource::Image(image);
    let across = MeshWrap::new(TextureWrap::Repeat, TextureWrap::ClampToEdge);

    // A loading screen: the copy is made and uploaded before anything draws.
    renderer.prewarm_mesh(source, across);
    assert!(renderer.has_pending_work(), "the copy isn't made yet");
    let quads = renderer.render_quads();
    let [prewarm] = quads.as_slice() else {
        panic!("one prewarm quad: {quads:?}");
    };
    assert!(is_prewarm(prewarm));
    let (copy, width, height) = image_texture(&prewarm.texture);
    assert_eq!((width, height), (5, 2), "bordered across only");
    let part = crate::host::repeated_part(&renderer, copy).expect("a bordered copy");
    assert_eq!(
        (part.x, part.width),
        (0.2, 0.6),
        "the image inside its border"
    );
    renderer.record_render(&rendered(0));
    renderer.prewarm_mesh(source, across);
    assert!(!renderer.has_pending_work(), "the copy was uploaded");
    renderer.render_quads();
    renderer.record_render(&rendered(0));

    // A mesh that switches to that wrap while the game runs draws from the
    // same copy: nothing new to make or upload.
    let layer = renderer.create_layer(LayerConfig::default())?;
    let mesh = renderer.create_mesh(MeshInit::new(layer, source, unit_quad_geometry()?))?;
    renderer.update_mesh(mesh, MeshMutation::new().wrap(across))?;
    let primitives = renderer.render_primitives();
    let [RenderPrimitive::Mesh(drawn)] = primitives.as_slice() else {
        panic!("one mesh: {primitives:?}");
    };
    assert_eq!(image_texture(&drawn.texture).0, copy);

    // A wrap that clamps samples the image's own page, as a sprite would.
    let prewarmed = |renderer: &mut Renderer| {
        let quads = renderer.render_quads();
        let quad = quads
            .iter()
            .find(|quad| is_prewarm(quad))
            .expect("a prewarm quad");
        image_texture(&quad.texture).0
    };
    renderer.prewarm_mesh(source, MeshWrap::CLAMP_TO_EDGE);
    let clamped = prewarmed(&mut renderer);
    renderer.prewarm(&SpriteSource::Image(image));
    assert_eq!(clamped, prewarmed(&mut renderer));
    assert_ne!(clamped, copy);
    Ok(())
}
