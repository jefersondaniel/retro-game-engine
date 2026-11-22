//! Culling at extraction (ADR 0046).
//!
//! The baked path culls against the screen and clips exactly; runs extracted
//! in layer space cull against the view plus half a view per side and are
//! extracted again once their layer moves past that.

use super::*;
use crate::host::{
    begin_render_frame, extract_render_primitives_into, extract_run_into, RenderPrimitiveScratch,
    RenderRun, RendererOutputContext,
};

/// The default viewport is 640 x 480.
fn context(renderer: &Renderer) -> RendererOutputContext {
    RendererOutputContext::from_projection_fit(
        renderer
            .viewport()
            .fit_to_physical_output(renderer.viewport().size),
    )
}

/// Extract with every layer transform baked in; returns the drawn items and
/// the culled count.
fn baked(renderer: &mut Renderer) -> (Vec<ItemId>, u32) {
    let mut scratch = RenderPrimitiveScratch::new();
    let context = context(renderer);
    extract_render_primitives_into(renderer, context, &mut scratch);
    let items = scratch.as_slice().iter().map(item_of).collect();
    (items, scratch.culled_items())
}

/// Extract run by run, as hosts do; returns the runs and, per run, its
/// drawn items and culled count.
fn runs(renderer: &mut Renderer) -> (Vec<RenderRun>, Vec<(Vec<ItemId>, u32)>) {
    let context = context(renderer);
    let mut runs = Vec::new();
    begin_render_frame(renderer, context, &mut runs);
    let extracted = (0..runs.len())
        .map(|index| {
            let mut primitives = Vec::new();
            let extraction = extract_run_into(renderer, index, context, &mut primitives);
            let items = primitives.iter().map(item_of).collect();
            (items, extraction.culled_items)
        })
        .collect();
    (runs, extracted)
}

fn stamps(renderer: &mut Renderer) -> Vec<RenderRun> {
    let context = context(renderer);
    let mut runs = Vec::new();
    begin_render_frame(renderer, context, &mut runs);
    runs
}

fn item_of(primitive: &RenderPrimitive) -> ItemId {
    match primitive {
        RenderPrimitive::Quad(quad) => quad.item,
        RenderPrimitive::Mesh(mesh) => mesh.item,
    }
}

/// A 16 x 16 sprite with its top-left corner at `at`.
fn sprite_at(renderer: &mut Renderer, layer: LayerId, at: Vec2) -> Result<ItemId> {
    let image = renderer.create_image(ImageData::rgba8(16, 16, vec![255; 16 * 16 * 4])?)?;
    renderer.create_sprite(
        SpriteSource::Image(image),
        SpriteInit::new(layer).position(at),
    )
}

#[test]
fn items_wholly_off_screen_are_culled_and_counted() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let inside = sprite_at(&mut renderer, layer, vec2(100.0, 100.0))?;
    let left_edge = sprite_at(&mut renderer, layer, vec2(-8.0, 0.0))?;
    let bottom_right = sprite_at(&mut renderer, layer, vec2(632.0, 472.0))?;
    for off in [
        vec2(-16.0, 0.0), // touches the left edge from outside
        vec2(640.0, 0.0),
        vec2(0.0, -40.0),
        vec2(0.0, 480.0),
    ] {
        sprite_at(&mut renderer, layer, off)?;
    }
    let (drawn, culled) = baked(&mut renderer);
    assert_eq!(drawn, [inside, left_edge, bottom_right]);
    assert_eq!(culled, 4);
    Ok(())
}

#[test]
fn rotated_items_are_kept_while_their_corners_reach_the_screen() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(100, 4, vec![255; 100 * 4 * 4])?)?;
    // A long bar left of the screen, rotated so its far end reaches in.
    let bar = renderer.create_sprite(
        SpriteSource::Image(image),
        SpriteInit::new(layer)
            .position(vec2(-60.0, 50.0))
            .rotation(-0.5),
    )?;
    assert_eq!(baked(&mut renderer), (vec![bar], 0));
    renderer.update_sprite(bar, SpriteMutation::new().position(vec2(-120.0, 50.0)))?;
    assert_eq!(baked(&mut renderer), (vec![], 1));
    Ok(())
}

#[test]
fn clips_cull_what_they_hide_and_clipped_away_items_count() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let window = ItemClip::screen_xywh(0.0, 0.0, 50.0, 50.0)?;
    let seen = sprite_at(&mut renderer, layer, vec2(40.0, 40.0))?;
    let hidden = sprite_at(&mut renderer, layer, vec2(100.0, 100.0))?;
    let off = sprite_at(&mut renderer, layer, vec2(10.0, 10.0))?;
    renderer.update_sprite(seen, SpriteMutation::new().clip(window))?;
    renderer.update_sprite(hidden, SpriteMutation::new().clip(window))?;
    renderer.update_sprite(
        off,
        SpriteMutation::new().clip(ItemClip::screen_xywh(700.0, 0.0, 10.0, 10.0)?),
    )?;
    assert_eq!(baked(&mut renderer), (vec![seen], 2));
    Ok(())
}

#[test]
fn tiles_of_a_partly_visible_sprite_off_screen_are_dropped() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig {
        backend_caps: RendererBackendCaps {
            max_texture_size: uvec2(64, 64),
            ..RendererBackendCaps::default()
        },
        ..RendererConfig::default()
    })?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    // A 256 x 64 picture drawn as 64 x 64 tiles, half off the right edge.
    let wide = renderer.create_image(ImageData::rgba8(256, 64, vec![255; 256 * 64 * 4])?)?;
    let banner = renderer.create_sprite(
        SpriteSource::Image(wide),
        SpriteInit::new(layer).position(vec2(512.0, 0.0)),
    )?;
    let (drawn, culled) = baked(&mut renderer);
    assert_eq!(culled, 0, "part of it shows");
    assert_eq!(drawn, [banner, banner]);
    Ok(())
}

#[test]
fn glyphs_off_screen_are_dropped_and_text_wholly_off_is_culled() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let font = renderer.create_ttf_font(kenney_ttf())?;
    let words = renderer.create_text(
        TextInit::new(font, layer)
            .text("WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW")
            .font_size_px(32)
            .position(vec2(500.0, 200.0)),
    )?;
    let (drawn, culled) = baked(&mut renderer);
    assert_eq!(culled, 0, "part of it shows");
    assert!(
        (1..40).contains(&drawn.len()),
        "{} glyphs drawn",
        drawn.len()
    );

    renderer.update_text(words, TextMutation::new().position(vec2(700.0, 200.0)))?;
    let (drawn, culled) = baked(&mut renderer);
    assert!(!drawn.contains(&words));
    assert_eq!(culled, 1);
    Ok(())
}

#[test]
fn mesh_bounds_follow_their_vertices() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(2, 2, vec![255; 16])?)?;
    let mesh = renderer.create_mesh(
        MeshInit::new(layer, MeshSource::Image(image), unit_quad_geometry()?)
            .position(vec2(-100.0, 0.0))
            .scale_uniform(50.0),
    )?;
    assert_eq!(baked(&mut renderer), (vec![], 1));
    // Stretch one corner onto the screen.
    renderer.update_mesh_vertices(mesh, |vertices| vertices[3].position.x = 3.0)?;
    assert_eq!(baked(&mut renderer), (vec![mesh], 0));
    Ok(())
}

#[test]
fn off_screen_items_still_waiting_for_their_file_keep_work_pending() -> Result<()> {
    let mut runtime = host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let _channels = assets.load_channels().expect("channels");
    let loading = assets.load_image("far.png");
    let mut renderer = runtime.take_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_sprite(
        SpriteSource::Image(loading),
        SpriteInit::new(layer).position(vec2(5_000.0, 0.0)),
    )?;
    let (drawn, culled) = baked(&mut renderer);
    assert_eq!((drawn.len(), culled), (0, 0));
    renderer.record_render(&RenderStats::default());
    assert!(renderer.has_pending_work());
    Ok(())
}

#[test]
fn layer_space_runs_keep_a_margin_and_are_extracted_again_past_it() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let world = renderer.create_layer(LayerConfig::default())?;
    let near = sprite_at(&mut renderer, world, vec2(700.0, 100.0))?; // within the margin
    let far = sprite_at(&mut renderer, world, vec2(1_200.0, 100.0))?; // beyond it
    let (_, extracted) = runs(&mut renderer);
    assert_eq!(extracted[0], (vec![near], 1));

    // A camera move that keeps the view inside the culled area reuses the run.
    let before = stamps(&mut renderer)[0].stamp;
    renderer.set_layer_transform(world, Transform2D::translation(vec2(-200.0, 0.0)))?;
    assert_eq!(stamps(&mut renderer)[0].stamp, before);

    // Moving on leaves it: the layer is extracted again for its new view.
    renderer.set_layer_transform(world, Transform2D::translation(vec2(-500.0, 0.0)))?;
    let (runs_now, extracted) = runs(&mut renderer);
    assert_ne!(runs_now[0].stamp, before);
    assert_eq!(extracted[0], (vec![near, far], 0));
    Ok(())
}

#[test]
fn layers_that_culled_nothing_are_never_extracted_again_for_moving() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let world = renderer.create_layer(LayerConfig::default())?;
    sprite_at(&mut renderer, world, vec2(10.0, 10.0))?;
    runs(&mut renderer);
    let before = stamps(&mut renderer)[0].stamp;
    renderer.set_layer_transform(world, Transform2D::translation(vec2(-5_000.0, 0.0)))?;
    assert_eq!(stamps(&mut renderer)[0].stamp, before);
    Ok(())
}

#[test]
fn a_layer_squashed_flat_culls_nothing() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let world = renderer.create_layer(LayerConfig::default())?;
    renderer.set_layer_transform(world, Transform2D::scale(vec2(0.0, 1.0)))?;
    let far = sprite_at(&mut renderer, world, vec2(5_000.0, 0.0))?;
    let (_, extracted) = runs(&mut renderer);
    assert_eq!(extracted[0], (vec![far], 0));
    Ok(())
}

#[test]
fn a_layer_moving_towards_the_dropped_tiles_of_a_sprite_is_extracted_again() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig {
        backend_caps: RendererBackendCaps {
            max_texture_size: uvec2(64, 64),
            ..RendererBackendCaps::default()
        },
        ..RendererConfig::default()
    })?;
    let world = renderer.create_layer(LayerConfig::default())?;
    // A 256 x 64 picture drawn as 64 x 64 tiles; the area the layer keeps
    // ends at x = 960, so only its first tile is kept.
    let wide = renderer.create_image(ImageData::rgba8(256, 64, vec![255; 256 * 64 * 4])?)?;
    let banner = renderer.create_sprite(
        SpriteSource::Image(wide),
        SpriteInit::new(world).position(vec2(900.0, 0.0)),
    )?;
    let (_, extracted) = runs(&mut renderer);
    assert_eq!(extracted[0], (vec![banner], 0), "part of it is kept");

    // The camera moves on until the whole banner is on screen.
    let before = stamps(&mut renderer)[0].stamp;
    renderer.set_layer_transform(world, Transform2D::translation(vec2(-500.0, 0.0)))?;
    let (runs_now, extracted) = runs(&mut renderer);
    assert_ne!(runs_now[0].stamp, before);
    assert_eq!(extracted[0], (vec![banner; 4], 0));
    Ok(())
}

#[test]
fn a_layer_moving_towards_the_dropped_glyphs_of_a_text_is_extracted_again() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let world = renderer.create_layer(LayerConfig::default())?;
    let font = renderer.create_ttf_font(kenney_ttf())?;
    // Text that does not snap stays in layer space. It starts inside the
    // area the layer keeps, which ends at x = 960, and runs past it.
    let words = renderer.create_text(
        TextInit::new(font, world)
            .text("WWWWWWWWWWWWWWWWWWWW")
            .font_size_px(32)
            .position(vec2(900.0, 200.0))
            .options(TextOptions::default().snap(TextSnap::Never)),
    )?;
    let (_, extracted) = runs(&mut renderer);
    let kept = extracted[0].0.len();
    assert_eq!(extracted[0].1, 0, "part of it is kept");
    assert!((1..20).contains(&kept), "{kept} glyphs kept");

    let before = stamps(&mut renderer)[0].stamp;
    renderer.set_layer_transform(world, Transform2D::translation(vec2(-600.0, 0.0)))?;
    let (runs_now, extracted) = runs(&mut renderer);
    assert_ne!(runs_now[0].stamp, before);
    assert!(extracted[0].0.len() > kept);
    assert!(extracted[0].0.iter().all(|item| *item == words));
    Ok(())
}
