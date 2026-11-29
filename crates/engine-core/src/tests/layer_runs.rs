//! Layer runs and their stamps (ADR 0044).
//!
//! Hosts reuse a run's extracted geometry while its stamp holds, so these
//! tests pin down what changes a stamp and what does not, and that runs
//! extracted in layer space draw where baked extraction does once the layer
//! transform is applied.

use super::*;
use crate::host::{extract_run_into, RenderRun, RendererOutputContext};

fn context(renderer: &Renderer) -> RendererOutputContext {
    RendererOutputContext::from_projection_fit(
        renderer
            .viewport()
            .fit_to_physical_output(renderer.viewport().size),
    )
}

/// Start a frame and extract every run, as a host with an empty cache does.
fn frame(renderer: &mut Renderer) -> (Vec<RenderRun>, Vec<Vec<RenderPrimitive>>) {
    let context = context(renderer);
    let mut runs = begin_frame_runs(renderer, context);
    let mut extracted = Vec::new();
    for index in 0..runs.len() {
        let mut primitives = Vec::new();
        let transform = extract_run_into(renderer, index, context, &mut primitives).transform;
        runs[index].transform = transform;
        extracted.push(primitives);
    }
    (runs, extracted)
}

fn stamps(renderer: &mut Renderer) -> Vec<RenderRun> {
    let context = context(renderer);
    begin_frame_runs(renderer, context)
}

fn white(renderer: &mut Renderer) -> Result<Image> {
    renderer.create_image(ImageData::rgba8(2, 2, vec![255; 16])?)
}

fn quad(primitive: &RenderPrimitive) -> &RenderQuad {
    let RenderPrimitive::Quad(quad) = primitive else {
        panic!("expected a quad");
    };
    quad
}

#[test]
fn resending_current_values_keeps_the_stamp_and_new_values_change_it() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = white(&mut renderer)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let sprite = renderer.create_sprite(
        SpriteSource::Image(image),
        SpriteInit::new(layer).position(vec2(4.0, 5.0)),
    )?;
    let (first, _) = frame(&mut renderer);

    renderer.update_sprite(
        sprite,
        SpriteMutation::new()
            .position(vec2(4.0, 5.0))
            .source(SpriteSource::Image(image))
            .z(0),
    )?;
    assert_eq!(stamps(&mut renderer)[0].stamp, first[0].stamp);

    renderer.update_sprite(sprite, SpriteMutation::new().position(vec2(6.0, 5.0)))?;
    assert_ne!(stamps(&mut renderer)[0].stamp, first[0].stamp);
    Ok(())
}

#[test]
fn moving_a_plain_layer_changes_only_its_gpu_transform() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = white(&mut renderer)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?;
    let (first, _) = frame(&mut renderer);
    assert_eq!(first[0].transform, Transform2D::identity());

    let camera = Transform2D::translation(vec2(-30.0, 12.0));
    renderer.set_layer_transform(layer, camera)?;
    let moved = stamps(&mut renderer);

    assert_eq!(moved[0].stamp, first[0].stamp);
    assert_eq!(moved[0].transform, camera);
    Ok(())
}

#[test]
fn recoloring_a_layer_changes_no_stamp_and_reaches_its_run() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = white(&mut renderer)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?;
    let (first, _) = frame(&mut renderer);
    assert_eq!(first[0].color, LayerColor::identity());

    let fade = LayerColor::fade_to(Color::WHITE, 0.25);
    renderer.set_layer_color(layer, fade)?;
    let faded = stamps(&mut renderer);

    assert_eq!(faded[0].stamp, first[0].stamp);
    assert_eq!(faded[0].color, fade);
    Ok(())
}

#[test]
fn a_layer_that_bakes_its_transform_still_takes_its_color_as_a_uniform() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = white(&mut renderer)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?;
    renderer.set_layer_clip(layer, LayerClip::layer_xywh(0.0, 0.0, 10.0, 10.0)?)?;
    frame(&mut renderer);

    let tint = LayerColor::tint(Color::rgb(0.5, 0.5, 0.5));
    renderer.set_layer_color(layer, tint)?;
    let (runs, extracted) = frame(&mut renderer);

    assert_eq!(runs[0].color, tint);
    let RenderPrimitive::Quad(quad) = &extracted[0][0] else {
        panic!("expected a quad");
    };
    assert_eq!(quad.color_mod, Color::WHITE, "extraction leaves it out");
    Ok(())
}

#[test]
fn the_path_that_bakes_everything_bakes_the_layer_color() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = white(&mut renderer)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let other = renderer.create_layer(LayerConfig { priority: 1 })?;
    renderer.create_sprite(
        SpriteSource::Image(image),
        SpriteInit::new(layer)
            .color_mod(Color::rgba(0.5, 1.0, 1.0, 0.5))
            .color_transform(ColorTransform::flash(Color::rgb(0.5, 0.0, 0.0))),
    )?;
    renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(other))?;
    renderer.set_layer_color(
        layer,
        LayerColor::tint(Color::rgba(0.5, 0.5, 0.5, 0.5)).add(Color::rgb(0.0, 0.25, 0.0)),
    )?;

    let primitives = renderer.render_primitives();

    let RenderPrimitive::Quad(colored) = &primitives[0] else {
        panic!("expected a quad");
    };
    assert_eq!(colored.color_mod, Color::rgba(0.25, 0.5, 0.5, 0.25));
    assert_eq!(
        colored.color_transform.add_color(),
        Color::rgb(0.25, 0.25, 0.0)
    );
    let RenderPrimitive::Quad(untouched) = &primitives[1] else {
        panic!("expected a quad");
    };
    assert_eq!(untouched.color_mod, Color::WHITE);
    assert!(untouched.color_transform.is_identity());
    Ok(())
}

#[test]
fn layer_space_clips_and_snapped_text_bake_the_layer_transform() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = white(&mut renderer)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.set_layer_clip(layer, LayerClip::layer_xywh(0.0, 0.0, 50.0, 50.0)?)?;
    renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?;
    renderer.set_layer_transform(layer, Transform2D::translation(vec2(3.0, 0.0)))?;
    let (first, extracted) = frame(&mut renderer);
    assert_eq!(first[0].transform, Transform2D::identity());
    assert_eq!(quad(&extracted[0][0]).positions[0], vec2(3.0, 0.0));

    renderer.set_layer_transform(layer, Transform2D::translation(vec2(4.0, 0.0)))?;
    assert_ne!(stamps(&mut renderer)[0].stamp, first[0].stamp);
    Ok(())
}

/// The run list of a frame drawn at `physical` pixels, extracted whole.
fn runs_at(renderer: &mut Renderer, physical: UVec2) -> Vec<RenderRun> {
    let context = RendererOutputContext::from_projection_fit(
        renderer.viewport().fit_to_physical_output(physical),
    );
    let mut runs = begin_frame_runs(renderer, context);
    for (index, run) in runs.iter_mut().enumerate() {
        run.transform = extract_run_into(renderer, index, context, &mut Vec::new()).transform;
    }
    runs
}

#[test]
fn text_that_snaps_when_minified_bakes_its_layer_only_on_a_smaller_scene() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let font = renderer.create_ttf_font(kenney_ttf())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_text(
        TextInit::new(font, layer)
            .text("A")
            .font_size_px(24)
            .options(TextOptions::default().snap(TextSnap::WhenMinified)),
    )?;
    let logical = renderer.viewport().size;
    let camera = Transform2D::translation(vec2(3.0, 0.0));
    renderer.set_layer_transform(layer, camera)?;

    // At the logical size and above, the layer moves on the GPU as one
    // without the text would (ADR 0044).
    for physical in [logical, logical * 2] {
        let first = runs_at(&mut renderer, physical);
        assert_eq!(first[0].transform, camera, "at {physical}");
        let moved_camera = Transform2D::translation(vec2(4.0, 0.0));
        renderer.set_layer_transform(layer, moved_camera)?;
        let moved = runs_at(&mut renderer, physical);
        assert_eq!(moved[0].stamp, first[0].stamp, "at {physical}");
        assert_eq!(moved[0].transform, moved_camera);
        renderer.set_layer_transform(layer, camera)?;
        runs_at(&mut renderer, physical);
    }

    // On a scene smaller than the logical size the text snaps, so its
    // layer is extracted with its final positions, and moving it changes
    // the run.
    let half = logical / 2;
    let first = runs_at(&mut renderer, half);
    assert_eq!(first[0].transform, Transform2D::identity());
    renderer.set_layer_transform(layer, Transform2D::translation(vec2(4.0, 0.0)))?;
    assert_ne!(runs_at(&mut renderer, half)[0].stamp, first[0].stamp);
    Ok(())
}

#[test]
fn layer_space_extraction_draws_where_baked_extraction_does() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = white(&mut renderer)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_sprite(
        SpriteSource::Image(image),
        SpriteInit::new(layer)
            .position(vec2(10.0, 20.0))
            .rotation(0.5),
    )?;
    let camera = Transform2D::translation(vec2(-4.0, 7.0)) * Transform2D::scale_uniform(2.0);
    renderer.set_layer_transform(layer, camera)?;
    let baked = renderer.render_primitives();

    let (runs, extracted) = frame(&mut renderer);

    let local = quad(&extracted[0][0]);
    for (corner, expected) in local.positions.iter().zip(quad(&baked[0]).positions) {
        let moved = runs[0].transform.transform_point(*corner);
        assert!((moved - expected).length() < 1e-3, "{moved} vs {expected}");
    }
    Ok(())
}

#[test]
fn layers_sharing_a_priority_split_into_runs_by_draw_order() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = white(&mut renderer)?;
    let a = renderer.create_layer(LayerConfig::default())?;
    let b = renderer.create_layer(LayerConfig::default())?;
    let hud = renderer.create_layer(LayerConfig { priority: 10 })?;
    for (layer, z) in [(a, 0), (b, 1), (a, 2), (hud, 0)] {
        renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer).z(z))?;
    }
    let (runs, extracted) = frame(&mut renderer);
    assert_eq!(runs.len(), 4);
    assert_eq!(
        extracted.iter().map(Vec::len).collect::<Vec<_>>(),
        [1, 1, 1, 1]
    );

    // A new item on `b`, after everything on `a`, adds a run but leaves the
    // items of `a`'s runs where they were.
    renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(b).z(3))?;
    let after = stamps(&mut renderer);
    assert_eq!(after.len(), 5);
    assert_eq!(
        after[0].stamp, runs[0].stamp,
        "a's first run holds the same"
    );
    assert_eq!(
        after[2].stamp, runs[2].stamp,
        "a's second run holds the same"
    );
    assert_ne!(after[1].stamp, runs[1].stamp, "b changed");
    assert_eq!(after[4].stamp, runs[3].stamp, "the HUD did not change");

    // An item on `b` between `a`'s items would be the same split, but one on
    // `a` itself moves the boundary between `a`'s runs.
    renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(a).z(1))?;
    let moved = stamps(&mut renderer);
    assert_ne!(moved[0].stamp, after[0].stamp, "a changed");
    Ok(())
}

#[test]
fn a_run_waiting_for_its_image_is_extracted_again_every_frame() -> Result<()> {
    let mut runtime = host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let _channels = assets.load_channels().expect("channels");
    let loading = assets.load_image("still-loading.png");
    let mut renderer = runtime.take_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_sprite(SpriteSource::Image(loading), SpriteInit::new(layer))?;

    let (first, extracted) = frame(&mut renderer);
    assert!(extracted[0].is_empty());
    assert!(renderer.has_pending_work());
    assert_ne!(stamps(&mut renderer)[0].stamp, first[0].stamp);
    Ok(())
}

#[test]
fn resource_changes_elsewhere_keep_the_stamp() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = white(&mut renderer)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?;
    let (first, _) = frame(&mut renderer);

    let atlas = renderer.create_atlas()?;
    renderer.create_image_in(atlas, ImageData::rgba8(1, 1, vec![0; 4])?)?;

    assert_eq!(stamps(&mut renderer)[0].stamp, first[0].stamp);
    Ok(())
}
