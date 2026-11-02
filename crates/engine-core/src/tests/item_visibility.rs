//! Hidden items and hidden layers.
//!
//! Hiding keeps an item's place in the draw order, emits nothing, does no
//! preparation work (glyphs, pending loads), and changes the layer's stamp so
//! hosts extract it again; resending the current visibility changes nothing.

use super::*;
use crate::host::{begin_render_frame, RenderRun, RendererOutputContext};

fn white(renderer: &mut Renderer) -> Result<Image> {
    renderer.create_image(ImageData::rgba8(2, 2, vec![255; 16])?)
}

fn drawn_items(renderer: &mut Renderer) -> Vec<ItemId> {
    renderer
        .render_primitives()
        .iter()
        .map(|primitive| match primitive {
            RenderPrimitive::Quad(quad) => quad.item,
            RenderPrimitive::Mesh(mesh) => mesh.item,
        })
        .collect()
}

fn stamps(renderer: &mut Renderer) -> Vec<RenderRun> {
    let context = RendererOutputContext::from_projection_fit(
        renderer
            .viewport()
            .fit_to_physical_output(renderer.viewport().size),
    );
    let mut runs = Vec::new();
    begin_render_frame(renderer, context, &mut runs);
    runs
}

#[test]
fn hidden_items_draw_nothing_and_keep_their_place() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = white(&mut renderer)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let first = renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?;
    let middle = renderer.create_sprite(
        SpriteSource::Image(image),
        SpriteInit::new(layer).visible(false),
    )?;
    let mesh = renderer.create_mesh(
        MeshInit::new(layer, MeshSource::Image(image), unit_quad_geometry()?).visible(false),
    )?;
    let last = renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?;
    assert_eq!(drawn_items(&mut renderer), [first, last]);

    renderer.update_sprite(middle, SpriteMutation::new().visible(true))?;
    renderer.update_mesh(mesh, MeshMutation::new().visible(true))?;
    assert_eq!(drawn_items(&mut renderer), [first, middle, mesh, last]);

    renderer.update_sprite(first, SpriteMutation::new().visible(false))?;
    assert_eq!(drawn_items(&mut renderer), [middle, mesh, last]);
    Ok(())
}

#[test]
fn an_item_draws_only_while_it_and_its_layer_are_visible() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = white(&mut renderer)?;
    let hud = renderer.create_layer(LayerConfig::default())?;
    let world = renderer.create_layer(LayerConfig { priority: -1 })?;
    let tree = renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(world))?;
    let icon = renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(hud))?;
    let hint = renderer.create_sprite(
        SpriteSource::Image(image),
        SpriteInit::new(hud).visible(false),
    )?;

    renderer.set_layer_visible(hud, false)?;
    assert_eq!(drawn_items(&mut renderer), [tree]);
    renderer.update_sprite(hint, SpriteMutation::new().visible(true))?;
    assert_eq!(
        drawn_items(&mut renderer),
        [tree],
        "the layer is still hidden"
    );

    renderer.set_layer_visible(hud, true)?;
    assert_eq!(drawn_items(&mut renderer), [tree, icon, hint]);
    Ok(())
}

#[test]
fn hiding_changes_the_layer_stamp_and_resending_it_does_not() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = white(&mut renderer)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let sprite = renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?;
    let shown = stamps(&mut renderer)[0].stamp;

    renderer.update_sprite(sprite, SpriteMutation::new().visible(true))?;
    assert_eq!(stamps(&mut renderer)[0].stamp, shown);
    renderer.update_sprite(sprite, SpriteMutation::new().visible(false))?;
    let hidden = stamps(&mut renderer)[0].stamp;
    assert_ne!(hidden, shown);

    renderer.set_layer_visible(layer, true)?;
    assert_eq!(stamps(&mut renderer)[0].stamp, hidden);
    renderer.set_layer_visible(layer, false)?;
    assert_ne!(stamps(&mut renderer)[0].stamp, hidden);
    Ok(())
}

#[test]
fn hidden_text_rasterizes_no_glyphs_until_shown() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let font = renderer.create_ttf_font(kenney_ttf())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let text = renderer.create_text(
        TextInit::new(font, layer)
            .text("Paused")
            .font_size_px(16)
            .visible(false),
    )?;
    assert!(drawn_items(&mut renderer).is_empty());
    assert_eq!(renderer.glyphs_rasterized(), 0);

    renderer.update_text(text, TextMutation::new().visible(true))?;
    assert!(!drawn_items(&mut renderer).is_empty());
    assert!(renderer.glyphs_rasterized() > 0);
    Ok(())
}

#[test]
fn hidden_items_waiting_for_their_image_are_not_pending_work() -> Result<()> {
    let mut runtime = host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let _channels = assets.load_channels().expect("channels");
    let loading = assets.load_image("later.png");
    let mut renderer = runtime.take_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let sprite = renderer.create_sprite(
        SpriteSource::Image(loading),
        SpriteInit::new(layer).visible(false),
    )?;
    renderer.render_quads();
    renderer.record_render(&RenderStats::default());
    assert!(!renderer.has_pending_work());

    renderer.update_sprite(sprite, SpriteMutation::new().visible(true))?;
    renderer.render_quads();
    renderer.record_render(&RenderStats::default());
    assert!(renderer.has_pending_work());
    Ok(())
}

#[test]
fn hiding_a_destroyed_layer_or_item_reports_a_stale_handle() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = white(&mut renderer)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let sprite = renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?;
    renderer.destroy_item(sprite)?;
    assert!(renderer
        .update_sprite(sprite, SpriteMutation::new().visible(false))
        .is_err());
    renderer.destroy_layer(layer)?;
    assert!(renderer.set_layer_visible(layer, false).is_err());
    Ok(())
}
