//! Glyphs are prepared only for layers that could need new ones.
//!
//! A frame used to look up every letter of every text. These tests pin down what
//! must still prepare (`LayerChanges::begin_glyph_preparation`), and that text
//! left incomplete by a load or the frame's glyph budget still finishes when
//! nothing else changes.

use super::*;
use crate::host::{begin_render_frame, extract_run_into, RendererOutputContext};

fn context(renderer: &Renderer) -> RendererOutputContext {
    RendererOutputContext::from_projection_fit(
        renderer
            .viewport()
            .fit_to_physical_output(renderer.viewport().size),
    )
}

/// One host frame: begin, then extract every run. Returns how many primitives.
fn frame(renderer: &mut Renderer) -> usize {
    let context = context(renderer);
    let mut runs = Vec::new();
    begin_render_frame(renderer, context, &mut runs);
    let mut primitives = Vec::new();
    for index in 0..runs.len() {
        extract_run_into(renderer, index, context, &mut primitives);
    }
    primitives.len()
}

fn text_setup() -> Result<(Renderer, Font, LayerId)> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let font = renderer.create_ttf_font(super::kenney_ttf())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    Ok((renderer, font, layer))
}

#[test]
fn only_a_changed_layer_prepares_its_glyphs_again() -> Result<()> {
    let (mut renderer, font, layer) = text_setup()?;
    let other = renderer.create_layer(LayerConfig { priority: 1 })?;
    let text = renderer.create_text(TextInit::new(font, layer).text("Score").font_size_px(16))?;
    let white = renderer.create_image(ImageData::rgba8(1, 1, vec![255; 4])?)?;
    let sprite = renderer.create_sprite(SpriteSource::Image(white), SpriteInit::new(other))?;

    frame(&mut renderer);
    assert!(renderer.prepared_glyphs_for_tests(layer));

    frame(&mut renderer);
    assert!(
        !renderer.prepared_glyphs_for_tests(layer),
        "nothing changed"
    );

    renderer.update_sprite(
        sprite,
        SpriteMutation::new().color_mod(Color::rgb(1.0, 0.0, 0.0)),
    )?;
    frame(&mut renderer);
    assert!(
        !renderer.prepared_glyphs_for_tests(layer),
        "another layer changed"
    );

    renderer.update_text(text, TextMutation::new().text("Score 2"))?;
    let drawn = frame(&mut renderer);
    assert!(
        renderer.prepared_glyphs_for_tests(layer),
        "its text changed"
    );
    assert!(drawn > 1);

    frame(&mut renderer);
    assert!(!renderer.prepared_glyphs_for_tests(layer));
    Ok(())
}

#[test]
fn a_hidden_layer_prepares_nothing_until_it_is_shown() -> Result<()> {
    let (mut renderer, font, layer) = text_setup()?;
    renderer.create_text(TextInit::new(font, layer).text("Hidden").font_size_px(16))?;
    renderer.set_layer_visible(layer, false)?;

    assert_eq!(frame(&mut renderer), 0);
    assert!(!renderer.prepared_glyphs_for_tests(layer));

    renderer.set_layer_visible(layer, true)?;
    assert_eq!(frame(&mut renderer), 6);
    assert!(renderer.prepared_glyphs_for_tests(layer));
    Ok(())
}

#[test]
fn text_over_the_glyph_budget_finishes_with_nothing_else_changing() -> Result<()> {
    let (mut renderer, font, layer) = text_setup()?;
    // Many more distinct glyphs than one frame may rasterize.
    let letters = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    for size in 8..16 {
        renderer.create_text(TextInit::new(font, layer).text(letters).font_size_px(size))?;
    }
    let total = letters.len() * 8;

    let first = frame(&mut renderer);
    assert!(first < total, "the budget should leave text out: {first}");
    for _ in 0..20 {
        if frame(&mut renderer) == total {
            break;
        }
    }
    assert_eq!(frame(&mut renderer), total);
    // Finished, so it stops preparing.
    frame(&mut renderer);
    assert!(!renderer.prepared_glyphs_for_tests(layer));
    Ok(())
}

#[test]
fn text_whose_font_loads_later_is_prepared_when_it_arrives() -> Result<()> {
    let mut runtime = host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let channels = assets.load_channels().expect("channels");
    let font = assets.load_ttf("hud.ttf");
    let request = channels.requests.recv().expect("request");
    let mut renderer = runtime.take_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_text(TextInit::new(font, layer).text("Late").font_size_px(16))?;

    assert_eq!(frame(&mut renderer), 0);
    assert_eq!(frame(&mut renderer), 0);
    assert!(renderer.prepared_glyphs_for_tests(layer), "still waiting");

    channels.completions.send(CompletedLoad {
        id: request.id,
        result: Ok(LoadedAsset::Font(super::kenney_ttf())),
    })?;
    assets.prepare()?;
    assets.prepare_renderer(&mut renderer)?;

    assert_eq!(frame(&mut renderer), 4);
    frame(&mut renderer);
    assert!(!renderer.prepared_glyphs_for_tests(layer));
    Ok(())
}

#[test]
fn a_new_output_scale_prepares_every_layer_again() -> Result<()> {
    let (mut renderer, font, layer) = text_setup()?;
    renderer.create_text(TextInit::new(font, layer).text("Scale").font_size_px(16))?;
    frame(&mut renderer);
    frame(&mut renderer);
    assert!(!renderer.prepared_glyphs_for_tests(layer));

    let size = renderer.viewport().size;
    let larger = RendererOutputContext::from_projection_fit(
        renderer.viewport().fit_to_physical_output(size * 3),
    );
    let mut runs = Vec::new();
    begin_render_frame(&mut renderer, larger, &mut runs);
    assert!(renderer.prepared_glyphs_for_tests(layer));
    Ok(())
}
