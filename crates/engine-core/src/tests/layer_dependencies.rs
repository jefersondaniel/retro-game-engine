//! Resource changes rebuild only the layers that depend on them
//! (`layer_runs.rs`).
//!
//! Each test draws a few layers, makes one change, and checks which run
//! stamps moved: a moved stamp means hosts extract that layer again.

use super::*;
use crate::host::{extract_run_into, RendererOutputContext, RunStamp};

fn context(renderer: &Renderer) -> RendererOutputContext {
    RendererOutputContext::from_projection_fit(
        renderer
            .viewport()
            .fit_to_physical_output(renderer.viewport().size),
    )
}

/// Start a frame and extract every run, as a host with an empty cache does,
/// and return the stamps.
fn extract_all(renderer: &mut Renderer) -> Vec<RunStamp> {
    let context = context(renderer);
    let runs = begin_frame_runs(renderer, context);
    for index in 0..runs.len() {
        extract_run_into(renderer, index, context, &mut Vec::new());
    }
    runs.iter().map(|run| run.stamp).collect()
}

fn stamps(renderer: &mut Renderer) -> Vec<RunStamp> {
    let context = context(renderer);
    let runs = begin_frame_runs(renderer, context);
    runs.iter().map(|run| run.stamp).collect()
}

/// Which of `before`'s runs have a new stamp now.
fn restamped(before: &[RunStamp], after: &[RunStamp]) -> Vec<bool> {
    before.iter().zip(after).map(|(a, b)| a != b).collect()
}

fn layer(renderer: &mut Renderer, priority: i32) -> Result<LayerId> {
    renderer.create_layer(LayerConfig { priority })
}

fn white(renderer: &mut Renderer, side: u32) -> Result<Image> {
    renderer.create_image(ImageData::rgba8(
        side,
        side,
        vec![255; (side * side * 4) as usize],
    )?)
}

#[test]
fn an_atlas_page_rebuilds_its_layers_only_when_it_grows() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let atlas = renderer.create_atlas()?;
    let coin = renderer.create_image_in(atlas, ImageData::rgba8(4, 4, vec![255; 64])?)?;
    let tree = white(&mut renderer, 8)?;
    let level = layer(&mut renderer, 0)?;
    let scenery = layer(&mut renderer, 1)?;
    renderer.create_sprite(SpriteSource::Image(coin), SpriteInit::new(level))?;
    renderer.create_sprite(SpriteSource::Image(tree), SpriteInit::new(scenery))?;
    let before = extract_all(&mut renderer);

    // Another small image fits the page as it is.
    renderer.create_image_in(atlas, ImageData::rgba8(4, 4, vec![0; 64])?)?;
    assert_eq!(restamped(&before, &stamps(&mut renderer)), [false, false]);

    // A tall one grows the page: texture coordinates into it change.
    renderer.create_image_in(atlas, ImageData::rgba8(4, 200, vec![0; 3200])?)?;
    assert_eq!(restamped(&before, &stamps(&mut renderer)), [true, false]);
    Ok(())
}

#[test]
fn a_palette_update_rebuilds_only_layers_drawing_its_old_row() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let indexed = renderer.create_indexed_image(IndexedImageData::new(2, 2, vec![0, 1, 1, 0])?)?;
    let palette = |r| Palette::from_colors(vec![Color::BLACK, Color::rgb(r, 0.0, 0.0)]);
    let hero = renderer.palette_variant(indexed, palette(1.0)?, MaskPolicy::Opaque)?;
    let enemy = renderer.palette_variant(indexed, palette(0.5)?, MaskPolicy::Opaque)?;
    let image = white(&mut renderer, 2)?;
    let heroes = layer(&mut renderer, 0)?;
    let enemies = layer(&mut renderer, 1)?;
    let ground = layer(&mut renderer, 2)?;
    renderer.create_sprite(SpriteSource::PaletteVariant(hero), SpriteInit::new(heroes))?;
    renderer.create_sprite(
        SpriteSource::PaletteVariant(enemy),
        SpriteInit::new(enemies),
    )?;
    renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(ground))?;
    let before = extract_all(&mut renderer);

    // A new variant writes a row nothing draws yet.
    renderer.palette_variant(indexed, palette(0.25)?, MaskPolicy::Opaque)?;
    assert_eq!(
        restamped(&before, &stamps(&mut renderer)),
        [false, false, false]
    );

    // Flashing the hero moves it to another row.
    renderer.update_palette_variant(hero, palette(0.9)?)?;
    assert_eq!(
        restamped(&before, &stamps(&mut renderer)),
        [true, false, false]
    );
    Ok(())
}

#[test]
fn freeing_a_resource_rebuilds_the_layers_that_showed_it() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let coin = white(&mut renderer, 2)?;
    let tree = white(&mut renderer, 4)?;
    let pickups = layer(&mut renderer, 0)?;
    let scenery = layer(&mut renderer, 1)?;
    let gem = white(&mut renderer, 3)?;
    renderer.create_sprite(SpriteSource::Image(coin), SpriteInit::new(pickups))?;
    renderer.create_sprite(SpriteSource::Image(gem), SpriteInit::new(pickups))?;
    renderer.create_sprite(SpriteSource::Image(tree), SpriteInit::new(scenery))?;
    let before = extract_all(&mut renderer);

    // The coin's sprite goes with it; the gem keeps the layer drawn.
    renderer.unload_image(coin)?;
    assert_eq!(restamped(&before, &stamps(&mut renderer)), [true, false]);
    Ok(())
}

#[test]
fn new_letters_leave_other_text_alone_and_dropped_pages_do_not() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let font = renderer.create_ttf_font(kenney_ttf())?;
    let other_font = renderer.create_ttf_font(kenney_ttf())?;
    let hud = layer(&mut renderer, 0)?;
    let menu = layer(&mut renderer, 1)?;
    let scenery = layer(&mut renderer, 2)?;
    let image = white(&mut renderer, 2)?;
    renderer.create_text(TextInit::new(font, hud).text("AB"))?;
    let menu_text = renderer.create_text(TextInit::new(font, menu).text("AB"))?;
    renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(scenery))?;
    let before = extract_all(&mut renderer);

    // The menu shows letters never drawn before: only the menu changed.
    renderer.update_text(menu_text, TextMutation::new().text("XYZ"))?;
    let after = extract_all(&mut renderer);
    assert_eq!(restamped(&before, &after), [false, true, false]);

    // Unloading a font that has glyphs drops every glyph page, so every
    // layer with text is rebuilt; the scenery is not.
    renderer.create_text(TextInit::new(other_font, hud).text("Q"))?;
    let before = extract_all(&mut renderer);
    renderer.unload_font(other_font)?;
    assert_eq!(
        restamped(&before, &stamps(&mut renderer)),
        [true, true, false]
    );
    Ok(())
}

#[test]
fn unloading_a_font_has_hosts_delete_the_glyph_pages_it_drops() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let font = renderer.create_ttf_font(kenney_ttf())?;
    let hud = layer(&mut renderer, 0)?;
    renderer.create_text(TextInit::new(font, hud).text("AB"))?;
    let context = context(&renderer);
    let mut drawn = Vec::new();
    for index in 0..begin_frame_runs(&mut renderer, context).len() {
        extract_run_into(&mut renderer, index, context, &mut drawn);
    }
    let glyph_pages: Vec<u64> = drawn
        .iter()
        .filter_map(|primitive| match primitive {
            RenderPrimitive::Quad(quad) => match &quad.texture {
                RenderTexture::GlyphAtlas { page, .. } => Some(page.id),
                _ => None,
            },
            RenderPrimitive::Mesh(_) => None,
        })
        .collect();
    assert!(!glyph_pages.is_empty(), "the letters were drawn");

    // Before the next frame starts, so that a host making room for new pages doesn't count these.
    renderer.unload_font(font)?;
    let mut released = Vec::new();
    host::take_released_textures(&mut renderer, &mut released);
    assert!(glyph_pages.iter().all(|page| released.contains(page)));
    Ok(())
}

/// A HUD that stays the same, in one font, and a level's title in another: `draws` says how many
/// quads the frame after the level's font is unloaded draws.
fn quads_after_another_font_is_unloaded(draws: fn(&mut Renderer) -> usize) -> Result<usize> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let hud_font = renderer.create_ttf_font(kenney_ttf())?;
    let level_font = renderer.create_ttf_font(kenney_ttf())?;
    let hud = layer(&mut renderer, 0)?;
    let level = layer(&mut renderer, 1)?;
    renderer.create_text(TextInit::new(hud_font, hud).text("AB"))?;
    renderer.create_text(TextInit::new(level_font, level).text("C"))?;
    assert_eq!(draws(&mut renderer), 3);

    renderer.unload_font(level_font)?;
    Ok(draws(&mut renderer))
}

#[test]
fn text_in_one_font_stays_when_another_font_is_unloaded() -> Result<()> {
    let run_by_run = |renderer: &mut Renderer| {
        let context = context(renderer);
        let mut drawn = Vec::new();
        for index in 0..begin_frame_runs(renderer, context).len() {
            extract_run_into(renderer, index, context, &mut drawn);
        }
        drawn.len()
    };
    let all_at_once = |renderer: &mut Renderer| renderer.render_quads().len();
    assert_eq!(quads_after_another_font_is_unloaded(run_by_run)?, 2);
    assert_eq!(quads_after_another_font_is_unloaded(all_at_once)?, 2);
    Ok(())
}

#[test]
fn text_that_is_off_screen_waits_for_what_shows_after_a_font_is_unloaded() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let hud_font = renderer.create_ttf_font(kenney_ttf())?;
    let level_font = renderer.create_ttf_font(kenney_ttf())?;
    let [away, hud, level] = [0, 1, 2].map(|priority| layer(&mut renderer, priority));
    let (away, hud, level) = (away?, hud?, level?);
    renderer.set_layer_transform(away, Transform2D::translation(Vec2::new(100_000.0, 0.0)))?;
    renderer.create_text(TextInit::new(hud_font, away).text("CD"))?;
    renderer.create_text(TextInit::new(hud_font, hud).text("AB"))?;
    renderer.create_text(TextInit::new(level_font, level).text("E"))?;
    // The second frame looks again at the layer that moved out of view.
    for _ in 0..2 {
        extract_all(&mut renderer);
        assert!(renderer.prepared_glyphs_for_tests(away));
    }

    renderer.unload_font(level_font)?;
    extract_all(&mut renderer);
    assert!(renderer.prepared_glyphs_for_tests(hud));
    assert!(!renderer.prepared_glyphs_for_tests(away));
    Ok(())
}

#[test]
fn text_that_lost_its_letters_off_screen_has_them_when_it_scrolls_in() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let dot = white(&mut renderer, 2)?;
    let sign_font = renderer.create_ttf_font(kenney_ttf())?;
    let title_font = renderer.create_ttf_font(kenney_ttf())?;
    let level = layer(&mut renderer, 0)?;
    let bullets = layer(&mut renderer, 0)?;
    let title = layer(&mut renderer, 1)?;
    let away = Vec2::new(100_000.0, 0.0);
    renderer.set_layer_transform(level, Transform2D::translation(-away))?;
    let unsnapped = TextOptions::default().snap(TextSnap::Never);
    let sign = TextInit::new(sign_font, level).options(unsnapped);
    renderer.create_text(sign.text("AB"))?;
    let ground = SpriteInit::new(level).position(away).z(2);
    renderer.create_sprite(SpriteSource::Image(dot), ground)?;
    renderer.create_text(TextInit::new(title_font, title).text("C"))?;
    for _ in 0..2 {
        extract_all(&mut renderer);
    }

    renderer.unload_font(title_font)?;
    extract_all(&mut renderer);
    // Splits the level in two, which has it extracted again.
    let bullet = SpriteInit::new(bullets).z(1);
    renderer.create_sprite(SpriteSource::Image(dot), bullet)?;
    for _ in 0..2 {
        extract_all(&mut renderer);
    }

    renderer.set_layer_transform(level, Transform2D::identity())?;
    let context = context(&renderer);
    let mut drawn = Vec::new();
    for index in 0..begin_frame_runs(&mut renderer, context).len() {
        extract_run_into(&mut renderer, index, context, &mut drawn);
    }
    let letters = drawn.iter().filter(|primitive| {
        matches!(primitive, RenderPrimitive::Quad(quad)
            if matches!(quad.texture, RenderTexture::GlyphAtlas { .. }))
    });
    assert_eq!(letters.count(), 2);
    Ok(())
}

#[test]
fn clipped_text_that_slid_away_has_its_letters_when_it_slides_back() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let menu_font = renderer.create_ttf_font(kenney_ttf())?;
    let title_font = renderer.create_ttf_font(kenney_ttf())?;
    let menu = layer(&mut renderer, 0)?;
    let title = layer(&mut renderer, 1)?;
    renderer.set_layer_clip(menu, LayerClip::layer_xywh(0.0, 0.0, 200.0, 100.0)?)?;
    renderer.create_text(TextInit::new(menu_font, menu).text("AB"))?;
    renderer.create_text(TextInit::new(title_font, title).text("C"))?;
    assert_eq!(renderer.render_quads().len(), 3);

    let away = Vec2::new(-10_000.0, 0.0);
    renderer.set_layer_transform(menu, Transform2D::translation(away))?;
    renderer.render_quads();
    renderer.unload_font(title_font)?;
    assert_eq!(renderer.render_quads().len(), 0);

    renderer.set_layer_transform(menu, Transform2D::identity())?;
    assert_eq!(renderer.render_quads().len(), 2);
    Ok(())
}

#[test]
fn letters_no_page_has_room_for_are_not_asked_for_every_frame() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let font = renderer.create_ttf_font(kenney_ttf())?;
    let story = layer(&mut renderer, 0)?;
    // More than the cache's eight pages hold at this size.
    let options = TextOptions::default().snap(TextSnap::Never);
    let text = TextInit::new(font, story)
        .options(options)
        .font_size_px(500);
    renderer.create_text(text.text("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz"))?;
    for _ in 0..10 {
        extract_all(&mut renderer);
    }
    assert!(!renderer.prepared_glyphs_for_tests(story));
    // A text shows whole or not at all.
    assert_eq!(renderer.render_quads().len(), 0);
    Ok(())
}

#[test]
fn a_finished_load_leaves_layers_that_were_not_waiting_alone() -> Result<()> {
    let mut runtime = host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let channels = assets.load_channels().expect("channels");
    let late = assets.load_image("late.png");
    let request = channels.requests.recv().expect("request");
    let mut renderer = runtime.take_renderer(RendererConfig::default())?;
    let ready = white(&mut renderer, 2)?;
    let scenery = layer(&mut renderer, 0)?;
    let arrivals = layer(&mut renderer, 1)?;
    renderer.create_sprite(SpriteSource::Image(ready), SpriteInit::new(scenery))?;
    renderer.create_sprite(SpriteSource::Image(late), SpriteInit::new(arrivals))?;
    let before = extract_all(&mut renderer);

    channels.completions.send(CompletedLoad {
        id: request.id,
        result: Ok(LoadedAsset::Image(ImageData::rgba8(1, 1, vec![255; 4])?)),
    })?;
    assets.prepare()?;
    assets.prepare_renderer(&mut renderer)?;
    renderer.prepare()?;
    let after = stamps(&mut renderer);
    assert!(
        !restamped(&before, &after)[0],
        "the scenery was not waiting"
    );
    assert!(
        restamped(&before, &after)[1],
        "the waiting layer is extracted"
    );
    Ok(())
}

/// A level and its bullets share a priority, and the level's items draw on
/// both sides of the bullet, so the level has two runs: its first draws
/// `first`, its second `second`. All three runs are extracted, then the
/// level's first run alone, as a host does when only that run's textures
/// went. Returns the level and the stamps of the first extraction.
fn split_level_with_first_run_extracted_again(
    renderer: &mut Renderer,
    first: SpriteSource,
    second: (SpriteSource, Vec2),
) -> Result<(LayerId, Vec<RunStamp>)> {
    let image = white(renderer, 2)?;
    let level = layer(renderer, 0)?;
    let bullets = layer(renderer, 0)?;
    renderer.create_sprite(first, SpriteInit::new(level).z(0))?;
    renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(bullets).z(1))?;
    let (source, position) = second;
    renderer.create_sprite(source, SpriteInit::new(level).z(2).position(position))?;
    let before = extract_all(renderer);
    assert_eq!(before.len(), 3);

    let context = context(renderer);
    assert_eq!(restamped(&before, &stamps(renderer)), [false; 3]);
    extract_run_into(renderer, 0, context, &mut Vec::new());
    Ok((level, before))
}

#[test]
fn extracting_one_run_of_a_split_layer_keeps_what_its_other_runs_draw_from() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let indexed = renderer.create_indexed_image(IndexedImageData::new(2, 2, vec![0, 1, 1, 0])?)?;
    let palette = |r| Palette::from_colors(vec![Color::BLACK, Color::rgb(r, 0.0, 0.0)]);
    let hero = renderer.palette_variant(indexed, palette(1.0)?, MaskPolicy::Opaque)?;
    let ground = white(&mut renderer, 4)?;
    let (_, before) = split_level_with_first_run_extracted_again(
        &mut renderer,
        SpriteSource::Image(ground),
        (SpriteSource::PaletteVariant(hero), Vec2::ZERO),
    )?;

    // The hero, drawn by the level's second run, changes colors.
    renderer.update_palette_variant(hero, palette(0.5)?)?;
    assert_eq!(
        restamped(&before, &stamps(&mut renderer)),
        [true, false, true]
    );
    Ok(())
}

#[test]
fn extracting_one_run_of_a_split_layer_keeps_what_its_other_runs_culled() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let far = 4.0 * renderer.viewport().size.x as f32;
    let ground = white(&mut renderer, 4)?;
    let (level, before) = split_level_with_first_run_extracted_again(
        &mut renderer,
        SpriteSource::Image(ground),
        (SpriteSource::Image(ground), vec2(far, 0.0)),
    )?;

    // The level scrolls to the item its second run culled.
    renderer.set_layer_transform(level, Transform2D::translation(vec2(-far, 0.0)))?;
    assert_eq!(
        restamped(&before, &stamps(&mut renderer)),
        [true, false, true]
    );
    Ok(())
}

#[test]
fn a_baked_layer_that_moved_forgets_what_it_no_longer_draws() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let indexed = renderer.create_indexed_image(IndexedImageData::new(2, 2, vec![0, 1, 1, 0])?)?;
    let palette = |r| Palette::from_colors(vec![Color::BLACK, Color::rgb(r, 0.0, 0.0)]);
    let hero = renderer.palette_variant(indexed, palette(1.0)?, MaskPolicy::Opaque)?;
    let ground = white(&mut renderer, 4)?;
    let far = 4.0 * renderer.viewport().size.x as f32;
    let level = layer(&mut renderer, 0)?;
    // A clip in layer space bakes the layer transform into positions, so the
    // layer is culled against the screen and extracted again when it moves.
    renderer.set_layer_clip(
        level,
        LayerClip::layer_xywh(-2.0 * far, -2.0 * far, 4.0 * far, 4.0 * far)?,
    )?;
    renderer.create_sprite(SpriteSource::PaletteVariant(hero), SpriteInit::new(level))?;
    renderer.create_sprite(
        SpriteSource::Image(ground),
        SpriteInit::new(level).position(vec2(far, 0.0)),
    )?;
    extract_all(&mut renderer);

    // The layer moves so that the ground shows and the hero does not.
    renderer.set_layer_transform(level, Transform2D::translation(vec2(-far, 0.0)))?;
    let moved = extract_all(&mut renderer);

    // The hero, off screen and drawn by nothing, changes colors.
    renderer.update_palette_variant(hero, palette(0.5)?)?;
    assert_eq!(restamped(&moved, &stamps(&mut renderer)), [false]);
    Ok(())
}

/// A split level whose two runs each cull an item, extracted at the origin;
/// then the level moves right by 200, within the margin, and its first run
/// alone is extracted again there, so the runs culled against different
/// areas. Returns the level and the stamps of the first extraction.
fn split_level_whose_runs_culled_at_different_places(
    renderer: &mut Renderer,
) -> Result<(LayerId, Vec<RunStamp>)> {
    let image = white(renderer, 4)?;
    let far = 4.0 * renderer.viewport().size.x as f32;
    let level = layer(renderer, 0)?;
    let bullets = layer(renderer, 0)?;
    let at = |z, x| SpriteInit::new(level).z(z).position(vec2(x, 0.0));
    renderer.create_sprite(SpriteSource::Image(image), at(0, 0.0))?;
    renderer.create_sprite(SpriteSource::Image(image), at(0, far))?;
    renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(bullets).z(1))?;
    renderer.create_sprite(SpriteSource::Image(image), at(2, 0.0))?;
    renderer.create_sprite(SpriteSource::Image(image), at(2, -far))?;
    let before = extract_all(renderer);
    assert_eq!(before.len(), 3);

    renderer.set_layer_transform(level, Transform2D::translation(vec2(-200.0, 0.0)))?;
    assert_eq!(restamped(&before, &stamps(renderer)), [false; 3]);
    let context = context(renderer);
    extract_run_into(renderer, 0, context, &mut Vec::new());
    Ok((level, before))
}

#[test]
fn a_split_layer_is_extracted_again_once_its_view_leaves_any_of_its_runs_areas() -> Result<()> {
    // The default viewport is 640 wide, so a run culls against its view
    // plus 320 on each side: the first run now keeps x in -120..1160, the
    // second still keeps -320..960.
    for (left, view) in [
        ("the first run's new area", -150.0),
        ("the second run's old area", 350.0),
    ] {
        let mut renderer = test_renderer(RendererConfig::default())?;
        let (level, before) = split_level_whose_runs_culled_at_different_places(&mut renderer)?;
        renderer.set_layer_transform(level, Transform2D::translation(vec2(-view, 0.0)))?;
        assert_eq!(
            restamped(&before, &stamps(&mut renderer)),
            [true, false, true],
            "the view at {view} leaves {left}"
        );
    }
    Ok(())
}
