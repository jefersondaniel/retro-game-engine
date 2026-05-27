//! Crate-level behavior checks for public framework contracts.
//!
//! Tests here exercise cross-subsystem behavior through the crate-root API so
//! the private module split cannot accidentally break existing public paths.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use super::*;
use crate::host::{GameAdapter, HostAdapter};

struct TestGame {
    frames: u64,
}

fn kenney_ttf() -> TtfFontData {
    TtfFontData::from_bytes(include_bytes!(
        "../../../examples/assets/kenney-fonts/Fonts/Kenney Pixel.ttf"
    ))
    .expect("Kenney test font should parse")
}

fn kenney_ttf_fonts() -> &'static [(&'static str, &'static [u8])] {
    &[
        (
            "Kenney Pixel",
            include_bytes!("../../../examples/assets/kenney-fonts/Fonts/Kenney Pixel.ttf")
                as &[u8],
        ),
        (
            "Kenney Future",
            include_bytes!("../../../examples/assets/kenney-fonts/Fonts/Kenney Future.ttf")
                as &[u8],
        ),
        (
            "Kenney Rocket",
            include_bytes!("../../../examples/assets/kenney-fonts/Fonts/Kenney Rocket.ttf")
                as &[u8],
        ),
        (
            "Kenney High",
            include_bytes!("../../../examples/assets/kenney-fonts/Fonts/Kenney High.ttf")
                as &[u8],
        ),
    ]
}

fn kerning_fixture(font_size: f32) -> Option<(TtfFontData, char, char, f32)> {
    const CANDIDATES: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz.,:;!?0123456789";

    for (_name, bytes) in kenney_ttf_fonts() {
        let data = TtfFontData::from_bytes(*bytes).expect("Kenney test font should parse");
        for left in CANDIDATES.chars() {
            let left_metrics = data.font().metrics(left, font_size);
            if left_metrics.width == 0 || left_metrics.height == 0 {
                continue;
            }
            for right in CANDIDATES.chars() {
                let right_metrics = data.font().metrics(right, font_size);
                if right_metrics.width == 0 || right_metrics.height == 0 {
                    continue;
                }
                let kerning = data
                    .font()
                    .horizontal_kern(left, right, font_size)
                    .unwrap_or(0.0);
                if kerning.abs() > 0.01 {
                    return Some((data, left, right, kerning));
                }
            }
        }
    }

    None
}

fn assert_approx_eq(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() < 0.001,
        "expected {actual} to approximately equal {expected}"
    );
}

impl Game for TestGame {
    fn new(ctx: &mut FrameContext<'_>) -> Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.1, 0.2, 0.3));
        Ok(Self { frames: 0 })
    }

    fn frame(&mut self, _ctx: &mut FrameContext<'_>) -> Result<()> {
        self.frames += 1;
        Ok(())
    }
}

#[derive(Default)]
struct SpyAudioState {
    play_params: Vec<PlayParams>,
}

#[derive(Clone, Default)]
struct SpyAudioBackend {
    state: Rc<RefCell<SpyAudioState>>,
    next_playback_id: u64,
}

impl SpyAudioBackend {
    fn new() -> Self {
        Self::default()
    }
}

impl AudioBackend for SpyAudioBackend {
    fn install_sound(&mut self, sound_id: u64, _payload: &SoundPayload) -> Result<BackendInstall> {
        Ok(BackendInstall::Ready(BackendSoundId::new(sound_id)))
    }

    fn play(&mut self, _sound: BackendSoundId, params: &PlayParams) -> Result<BackendPlay> {
        self.state.borrow_mut().play_params.push(*params);
        self.next_playback_id += 1;
        Ok(BackendPlay::Started(BackendPlaybackId::new(
            self.next_playback_id,
        )))
    }
}

#[test]
fn adapter_constructs_and_frames_game() -> Result<()> {
    let input = SampledInputs::default();
    let mut assets = Assets::new();
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let mut audio = Audio::new(AudioConfig::default())?;
    let mut effects = Vec::new();
    let mut ctx = FrameContext {
        frame: 0,
        dt: Duration::ZERO,
        input: &input,
        render_stats: RenderStats::default(),
        assets: &mut assets,
        renderer: &mut renderer,
        audio: &mut audio,
        host_effects: &mut effects,
    };
    let mut adapter = GameAdapter::<TestGame>::new(&mut ctx)?;
    adapter.frame(&mut ctx)?;
    assert_eq!(ctx.renderer.clear_color(), Color::rgb(0.1, 0.2, 0.3));
    Ok(())
}

#[test]
fn button_state_tracks_down_pressed_released_edges() {
    let pressed = ButtonState::from_down_transition(false, true);
    assert!(pressed.is_down());
    assert!(pressed.pressed());
    assert!(!pressed.released());

    let held = ButtonState::from_down_transition(true, true);
    assert!(held.is_down());
    assert!(!held.pressed());
    assert!(!held.released());

    let released = ButtonState::from_down_transition(true, false);
    assert!(!released.is_down());
    assert!(!released.pressed());
    assert!(released.released());
}

#[test]
fn default_input_snapshots_are_empty() {
    let input = SampledInputs::default();
    assert!(!input.system().start().is_down());
    assert!(!input.players().player0().up().is_down());
    assert!(!input.pointer().is_inside());
    assert_eq!(input.pointer().position(), None);
    assert!(input.text().is_empty());
    assert!(!input.action("missing").is_down());
}

#[test]
fn player_slots_are_bounded() {
    let players = PlayerInputSet::default();
    assert!(players.player(0).is_some());
    assert!(players.player(PLAYER_SLOTS - 1).is_some());
    assert!(players.player(PLAYER_SLOTS).is_none());
}

#[test]
fn pointer_snapshot_clears_outside_position_and_delta() {
    let pointer = PointerInputSnapshot::new(
        false,
        Some(vec2(10.0, 20.0)),
        vec2(3.0, 4.0),
        ButtonState::from_down_transition(true, false),
    );
    assert!(!pointer.is_inside());
    assert_eq!(pointer.position(), None);
    assert_eq!(pointer.delta(), Vec2::ZERO);
    assert!(pointer.primary().released());
}

#[test]
fn action_resolver_aggregates_controls_and_edges() {
    const BINDINGS: &[InputBinding] = &[
        InputBinding::player("jump", 0, PlayerButton::ActionSouth),
        InputBinding::system("jump", SystemButton::Start),
        InputBinding::player("never", PLAYER_SLOTS, PlayerButton::ActionSouth),
    ];

    let mut resolver = InputResolver::new(InputConfig::new(BINDINGS));
    let mut player0 = PlayerInputSnapshot::default();
    player0.set_button(
        PlayerButton::ActionSouth,
        ButtonState::from_down_transition(false, true),
    );
    let mut players = [PlayerInputSnapshot::default(); PLAYER_SLOTS];
    players[0] = player0;

    let first = resolver.resolve(SampledInputs::from_snapshots(
        SystemInputSnapshot::default(),
        PlayerInputSet::new(players),
        PointerInputSnapshot::default(),
        TextInputSnapshot,
    ));
    assert!(first.action("jump").is_down());
    assert!(first.action("jump").pressed());
    assert!(!first.action("never").is_down());
    assert!(!first.action("missing").is_down());

    let second = resolver.resolve(SampledInputs::from_snapshots(
        SystemInputSnapshot::default(),
        PlayerInputSet::new(players),
        PointerInputSnapshot::default(),
        TextInputSnapshot,
    ));
    assert!(second.action("jump").is_down());
    assert!(!second.action("jump").pressed());

    let released = resolver.resolve(SampledInputs::default());
    assert!(!released.action("jump").is_down());
    assert!(released.action("jump").released());
}

#[test]
fn load_channels_are_one_shot() {
    let mut assets = Assets::new();
    assert!(assets.load_channels().is_some());
    assert!(assets.load_channels().is_none());
}

#[test]
fn asset_handles_are_copy_send_sync_keys() -> Result<()> {
    fn assert_handle<T: Copy + Send + Sync + 'static>() {}
    assert_handle::<Image>();
    assert_handle::<Sound>();
    assert_handle::<Font>();
    assert_handle::<Atlas>();
    assert_handle::<AtlasRegion>();
    assert_handle::<IndexedImage>();
    assert_handle::<PaletteVariant>();

    let mut renderer = Renderer::new(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(1, 1, vec![255; 4])?)?;
    let atlas = renderer.create_atlas(image)?;
    let region = renderer.atlas_region(&atlas, AtlasRegionRect::new(0, 0, 1, 1)?)?;
    let copied = region;
    assert_eq!(region.debug_id(), copied.debug_id());
    Ok(())
}

#[test]
fn image_loads_are_deduplicated_by_path() {
    let mut assets = Assets::new();
    let channels = assets.load_channels().expect("channels");
    let first = assets.load_image("sprite.png");
    let second = assets.load_image("sprite.png");
    assert_eq!(first.debug_id(), second.debug_id());

    let requests = channels.requests.try_iter().collect::<Vec<_>>();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].path, "sprite.png");
    assert_eq!(requests[0].kind, AssetKind::Image);
}

#[test]
fn sound_loads_are_deduplicated_by_path_and_type() {
    let mut assets = Assets::new();
    let channels = assets.load_channels().expect("channels");
    let first = assets.load_audio("jump.ogg");
    let second = assets.load_audio("jump.ogg");
    assert_eq!(first.debug_id(), second.debug_id());

    let requests = channels.requests.try_iter().collect::<Vec<_>>();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].path, "jump.ogg");
    assert_eq!(requests[0].kind, AssetKind::Sound);
}

#[test]
fn font_loads_are_deduplicated_by_path_and_type() {
    let mut assets = Assets::new();
    let channels = assets.load_channels().expect("channels");
    let first = assets.load_ttf("hud.ttf");
    let second = assets.load_ttf("hud.ttf");
    assert_eq!(first.debug_id(), second.debug_id());

    let requests = channels.requests.try_iter().collect::<Vec<_>>();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].path, "hud.ttf");
    assert_eq!(requests[0].kind, AssetKind::Font);
}

#[test]
fn unloaded_path_backed_image_reloads_with_fresh_generation() -> Result<()> {
    let mut assets = Assets::new();
    let channels = assets.load_channels().expect("channels");
    let image = assets.load_image("sprite.png");
    let first_request = channels.requests.recv().expect("first request");

    let mut renderer = Renderer::new(RendererConfig::default())?;
    renderer.unload_image(image)?;
    let reloaded = assets.load_image("sprite.png");
    let second_request = channels.requests.recv().expect("second request");

    assert_ne!(image.debug_id(), reloaded.debug_id());
    assert_eq!(first_request.path, second_request.path);
    assert_eq!(second_request.kind, AssetKind::Image);
    Ok(())
}

#[test]
fn image_and_sound_loads_with_same_path_are_distinct() {
    let mut assets = Assets::new();
    let channels = assets.load_channels().expect("channels");
    let _image = assets.load_image("shared.ogg");
    let _sound = assets.load_audio("shared.ogg");

    let requests = channels.requests.try_iter().collect::<Vec<_>>();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].kind, AssetKind::Image);
    assert_eq!(requests[1].kind, AssetKind::Sound);
}

#[test]
fn image_sound_and_font_loads_with_same_path_are_distinct() {
    let mut assets = Assets::new();
    let channels = assets.load_channels().expect("channels");
    let _image = assets.load_image("shared.ttf");
    let _sound = assets.load_audio("shared.ttf");
    let _font = assets.load_ttf("shared.ttf");

    let requests = channels.requests.try_iter().collect::<Vec<_>>();
    assert_eq!(requests.len(), 3);
    assert_eq!(requests[0].kind, AssetKind::Image);
    assert_eq!(requests[1].kind, AssetKind::Sound);
    assert_eq!(requests[2].kind, AssetKind::Font);
}

#[test]
fn play_on_loading_sound_starts_after_install() -> Result<()> {
    let mut assets = Assets::new();
    let channels = assets.load_channels().expect("channels");
    let sound = assets.load_audio("jump.ogg");
    let request = channels.requests.recv().expect("request");
    let backend = SpyAudioBackend::new();
    let spy = Rc::clone(&backend.state);
    let mut audio = Audio::with_backend(AudioConfig::default(), Box::new(backend))?;
    audio.play(sound, PlayParams::default())?;
    assert!(spy.borrow().play_params.is_empty());

    channels.completions.send(CompletedLoad {
        id: request.id,
        result: Ok(LoadedAsset::Sound(SoundData::encoded(
            vec![1, 2, 3],
            "audio/ogg",
        )?)),
    })?;
    assets.prepare()?;
    assets.prepare_audio(&mut audio)?;
    audio.prepare()?;
    assert!(sound.is_ready());
    assert_eq!(spy.borrow().play_params.len(), 1);
    Ok(())
}

#[test]
fn failed_sound_play_is_silent_no_op() -> Result<()> {
    let mut assets = Assets::new();
    let channels = assets.load_channels().expect("channels");
    let sound = assets.load_audio("missing.ogg");
    let request = channels.requests.recv().expect("request");
    let backend = SpyAudioBackend::new();
    let spy = Rc::clone(&backend.state);
    let mut audio = Audio::with_backend(AudioConfig::default(), Box::new(backend))?;
    audio.play(sound, PlayParams::default())?;

    channels
        .completions
        .send(CompletedLoad::failed(&request, "missing"))?;
    assets.prepare()?;
    audio.prepare()?;
    assert_eq!(sound.error().as_deref(), Some("missing"));
    assert!(spy.borrow().play_params.is_empty());
    Ok(())
}

#[test]
fn stale_audio_group_rejects_play() -> Result<()> {
    let mut audio = Audio::new(AudioConfig::default())?;
    let sound = audio.create_sound(SoundPayload::Encoded {
        bytes: vec![1, 2, 3],
        mime: "audio/ogg",
    })?;
    let group = audio.create_group()?;
    audio.destroy_group(group)?;

    let error = audio
        .play(
            sound,
            PlayParams {
                group: Some(group),
                ..PlayParams::default()
            },
        )
        .expect_err("destroyed group should be stale");
    assert!(error.downcast_ref::<StaleHandle>().is_some());
    Ok(())
}

#[test]
fn looping_play_params_are_retained() -> Result<()> {
    let backend = SpyAudioBackend::new();
    let spy = Rc::clone(&backend.state);
    let mut audio = Audio::with_backend(AudioConfig::default(), Box::new(backend))?;
    let sound = audio.create_sound(SoundPayload::Encoded {
        bytes: vec![1, 2, 3],
        mime: "audio/ogg",
    })?;
    audio.play(
        sound,
        PlayParams {
            looping: true,
            ..PlayParams::default()
        },
    )?;
    assert!(spy.borrow().play_params[0].looping);
    Ok(())
}

#[test]
fn play_params_builders_set_intent_without_allocations() -> Result<()> {
    let mut audio = Audio::new(AudioConfig::default())?;
    let group = audio.create_group()?;
    let params = PlayParams::default()
        .volume(0.5)
        .pan(-0.25)
        .pitch(1.25)
        .group(group)
        .looped()
        .one_shot();

    assert_eq!(params.volume, 0.5);
    assert_eq!(params.pan, -0.25);
    assert_eq!(params.pitch, 1.25);
    assert_eq!(params.group, Some(group));
    assert!(!params.looping);
    assert!(!std::mem::needs_drop::<PlayParams>());
    Ok(())
}

#[test]
fn failed_load_marks_image_failed() -> Result<()> {
    let mut assets = Assets::new();
    let channels = assets.load_channels().expect("channels");
    let image = assets.load_image("missing.png");
    let request = channels.requests.recv().expect("request");
    channels
        .completions
        .send(CompletedLoad::failed(&request, "missing"))?;
    assets.prepare()?;
    assert_eq!(image.error().as_deref(), Some("missing"));
    Ok(())
}

#[test]
fn invalid_png_completion_marks_image_failed() -> Result<()> {
    let mut assets = Assets::new();
    let channels = assets.load_channels().expect("channels");
    let image = assets.load_image("bad.png");
    let request = channels.requests.recv().expect("request");
    channels
        .completions
        .send(decode_load_request(&request, b"not a png".to_vec()))?;
    assets.prepare()?;
    assert!(image
        .error()
        .expect("image should be failed")
        .contains("failed to decode PNG"));
    Ok(())
}

#[test]
fn unsupported_font_completion_marks_font_failed() -> Result<()> {
    let mut assets = Assets::new();
    let channels = assets.load_channels().expect("channels");
    let font = assets.load_ttf("bad.otf");
    let request = channels.requests.recv().expect("request");
    channels
        .completions
        .send(decode_load_request(&request, b"not a ttf".to_vec()))?;
    assets.prepare()?;
    assert!(font
        .error()
        .expect("font should be failed")
        .contains("unsupported font format"));
    Ok(())
}

#[test]
fn retained_text_from_loading_font_appears_after_renderer_install() -> Result<()> {
    let mut assets = Assets::new();
    let channels = assets.load_channels().expect("channels");
    let font = assets.load_ttf("hud.ttf");
    let request = channels.requests.recv().expect("request");

    let mut renderer = Renderer::new(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_text(TextInit::new(font, layer).text("Score").font_size_px(24))?;
    assert!(renderer.render_quads().is_empty());

    channels.completions.send(CompletedLoad {
        id: request.id,
        result: Ok(LoadedAsset::Font(kenney_ttf())),
    })?;
    assets.prepare()?;
    assets.prepare_renderer(&mut renderer)?;

    assert!(font.is_ready());
    assert!(!renderer.render_quads().is_empty());
    Ok(())
}

#[test]
fn text_alignment_offsets_lines_from_anchor() -> Result<()> {
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let font = renderer.create_ttf_font(kenney_ttf())?;
    let layer = renderer.create_layer(LayerConfig::default())?;

    renderer.create_text(
        TextInit::new(font, layer)
            .text("AAAA")
            .font_size_px(24)
            .position(vec2(100.0, 20.0))
            .options(TextOptions::default().align(TextAlign::Left)),
    )?;

    renderer.create_text(
        TextInit::new(font, layer)
            .text("AAAA")
            .font_size_px(24)
            .position(vec2(100.0, 60.0))
            .options(TextOptions::default().align(TextAlign::Center)),
    )?;

    renderer.create_text(
        TextInit::new(font, layer)
            .text("AAAA")
            .font_size_px(24)
            .position(vec2(100.0, 100.0))
            .options(TextOptions::default().align(TextAlign::Right)),
    )?;

    let quads = renderer.render_quads();
    assert!(quads[0].positions[0].x > quads[4].positions[0].x);
    assert!(quads[4].positions[0].x > quads[8].positions[0].x);
    Ok(())
}

#[test]
fn text_max_width_wraps_at_whitespace() -> Result<()> {
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let font = renderer.create_ttf_font(kenney_ttf())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_text(
        TextInit::new(font, layer)
            .text("AAAA AAAA")
            .font_size_px(24)
            .options(TextOptions::default().max_width(1.0)),
    )?;

    let quads = renderer.render_quads();
    let first_y = quads[0].positions[0].y;
    assert!(quads.iter().any(|quad| quad.positions[0].y > first_y));
    Ok(())
}

#[test]
fn text_options_default_to_snapped_nearest_ttf_text() {
    let options = TextOptions::default();
    assert_eq!(options.snap, TextSnap::Auto);
    assert_eq!(options.filter, TextureFilter::Nearest);
}

#[test]
fn text_filter_option_flows_to_glyph_quads_and_mutates() -> Result<()> {
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let font = renderer.create_ttf_font(kenney_ttf())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let item = renderer.create_text(TextInit::new(font, layer).text("A").font_size_px(24))?;

    let quads = renderer.render_quads();
    let RenderTexture::GlyphAtlas { filter, .. } = quads[0].texture else {
        panic!("text should render from a glyph atlas");
    };
    assert_eq!(filter, TextureFilter::Nearest);

    let mutation =
        TextMutation::new().options(TextOptions::default().filter(TextureFilter::Linear));
    renderer.update_text(item, mutation)?;

    let quads = renderer.render_quads();
    let RenderTexture::GlyphAtlas { filter, .. } = quads[0].texture else {
        panic!("text should render from a glyph atlas");
    };
    assert_eq!(filter, TextureFilter::Linear);
    Ok(())
}

#[test]
fn text_snap_auto_floors_extracted_glyph_origins() -> Result<()> {
    fn first_quad_position(snap: TextSnap) -> Result<Vec2> {
        let mut renderer = Renderer::new(RendererConfig::default())?;
        let font = renderer.create_ttf_font(kenney_ttf())?;
        let layer = renderer.create_layer(LayerConfig::default())?;
        renderer.create_text(
            TextInit::new(font, layer)
                .text("A")
                .font_size_px(24)
                .position(vec2(12.75, 19.25))
                .options(TextOptions::default().snap(snap)),
        )?;
        Ok(renderer.render_quads()[0].positions[0])
    }

    let unsnapped = first_quad_position(TextSnap::Never)?;
    let snapped = first_quad_position(TextSnap::Auto)?;

    assert_approx_eq(snapped.x, unsnapped.x.floor());
    assert_approx_eq(snapped.y, unsnapped.y.floor());
    Ok(())
}

#[test]
fn text_kerning_uses_available_font_pairs_in_measurement_and_placement() -> Result<()> {
    let font_size = 32;
    let Some((font_data, left, right, kerning)) = kerning_fixture(font_size as f32) else {
        return Ok(());
    };
    let left_metrics = font_data.font().metrics(left, font_size as f32);
    let right_metrics = font_data.font().metrics(right, font_size as f32);
    let expected_width = left_metrics.advance_width + kerning + right_metrics.advance_width;
    let expected_delta =
        left_metrics.advance_width + kerning + right_metrics.xmin as f32 - left_metrics.xmin as f32;

    let mut renderer = Renderer::new(RendererConfig::default())?;
    let font = renderer.create_ttf_font(font_data)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_text(
        TextInit::new(font, layer)
            .text(format!("{left}{right}"))
            .font_size_px(font_size)
            .position(vec2(100.0, 20.0))
            .options(
                TextOptions::default()
                    .align(TextAlign::Center)
                    .snap(TextSnap::Never),
            ),
    )?;

    let quads = renderer.render_quads();
    assert_eq!(quads.len(), 2);
    assert_approx_eq(
        quads[0].positions[0].x,
        100.0 - expected_width * 0.5 + left_metrics.xmin as f32,
    );
    assert_approx_eq(
        quads[1].positions[0].x - quads[0].positions[0].x,
        expected_delta,
    );
    Ok(())
}

#[test]
fn glyph_atlas_leaves_padding_around_glyphs() -> Result<()> {
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let font = renderer.create_ttf_font(kenney_ttf())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_text(TextInit::new(font, layer).text("A").font_size_px(24))?;

    let quads = renderer.render_quads();
    assert_eq!(quads.len(), 1);
    assert_eq!(quads[0].source_rect.x, 2);
    assert_eq!(quads[0].source_rect.y, 2);
    Ok(())
}

#[test]
fn glyph_atlas_padding_is_transparent_white() -> Result<()> {
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let font = renderer.create_ttf_font(kenney_ttf())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_text(TextInit::new(font, layer).text("A").font_size_px(24))?;

    let quads = renderer.render_quads();
    let RenderTexture::GlyphAtlas { page, .. } = &quads[0].texture else {
        panic!("text should render from a glyph atlas");
    };
    let padding_pixel =
        ((quads[0].source_rect.y - 1) * page.width + quads[0].source_rect.x - 1) as usize * 4;
    assert_eq!(
        &page.pixels[padding_pixel..padding_pixel + 4],
        &[255, 255, 255, 0]
    );
    Ok(())
}

#[test]
fn sprite_from_loading_image_appears_after_prepare() -> Result<()> {
    let mut assets = Assets::new();
    let channels = assets.load_channels().expect("channels");
    let image = assets.load_image("sprite.png");
    let request = channels.requests.recv().expect("request");

    let mut renderer = Renderer::new(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?;
    assert!(renderer.render_sprites().is_empty());

    channels.completions.send(CompletedLoad {
        id: request.id,
        result: Ok(LoadedAsset::Image(ImageData::rgba8(
            1,
            1,
            vec![255, 255, 255, 255],
        )?)),
    })?;
    assets.prepare()?;
    assert!(renderer.render_sprites().is_empty());
    renderer.prepare()?;
    assert_eq!(renderer.render_sprites().len(), 1);
    Ok(())
}

#[test]
fn render_quads_share_image_snapshots_without_pixel_clones() -> Result<()> {
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(2, 2, vec![255; 16])?)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?;
    renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?;

    let quads = renderer.render_quads();
    assert_eq!(quads.len(), 2);
    let RenderTexture::Image { snapshot: a, .. } = &quads[0].texture else {
        panic!("sprite should render from an image snapshot");
    };
    let RenderTexture::Image { snapshot: b, .. } = &quads[1].texture else {
        panic!("sprite should render from an image snapshot");
    };
    assert_eq!(a.id, b.id);
    assert!(Arc::ptr_eq(&a.pixels, &b.pixels));
    Ok(())
}

#[test]
fn palette_variant_converts_indexed_pixels_for_sprite_quads() -> Result<()> {
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let indexed = renderer.create_indexed_image(IndexedImageData::new(2, 1, vec![0, 1])?)?;
    let palette = Palette::from_colors(vec![Color::rgb(1.0, 0.0, 0.0), Color::rgb(0.0, 0.0, 1.0)])?;
    let variant = renderer.palette_variant(indexed, palette, MaskPolicy::Index0Transparent)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_sprite(
        SpriteSource::PaletteVariant(variant),
        SpriteInit::new(layer),
    )?;

    let quads = renderer.render_quads();
    assert_eq!(quads.len(), 1);
    let RenderTexture::PaletteVariant {
        snapshot, revision, ..
    } = &quads[0].texture
    else {
        panic!("sprite should render from a palette variant texture");
    };
    assert_eq!(*revision, 1);
    assert_eq!((snapshot.width, snapshot.height), (2, 1));
    assert_eq!(snapshot.pixels.as_ref(), &[0, 0, 0, 0, 0, 0, 255, 255]);
    Ok(())
}

#[test]
fn palette_variant_dedupes_and_update_mutates_aliases() -> Result<()> {
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let indexed = renderer.create_indexed_image(IndexedImageData::new(1, 1, vec![0])?)?;
    let red = Palette::from_colors(vec![Color::rgb(1.0, 0.0, 0.0)])?;
    let blue = Palette::from_colors(vec![Color::rgb(0.0, 0.0, 1.0)])?;

    let first = renderer.palette_variant(indexed, red.clone(), MaskPolicy::Opaque)?;
    let second = renderer.palette_variant(indexed, red, MaskPolicy::Opaque)?;
    assert_eq!(first, second);

    renderer.update_palette_variant(first, blue.clone())?;
    let (snapshot, revision) = second.ready_snapshot().expect("updated variant snapshot");
    assert_eq!(revision, 2);
    assert_eq!(snapshot.pixels.as_ref(), &[0, 0, 255, 255]);

    let third = renderer.palette_variant(indexed, blue, MaskPolicy::Opaque)?;
    assert_ne!(first, third);
    Ok(())
}

#[test]
fn palette_variant_rejects_invalid_source_indices_and_backend_caps() -> Result<()> {
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let indexed = renderer.create_indexed_image(IndexedImageData::new(1, 1, vec![2])?)?;
    let palette = Palette::from_colors(vec![Color::WHITE])?;
    assert!(renderer
        .palette_variant(indexed, palette, MaskPolicy::Opaque)
        .is_err());

    let mut capped = Renderer::new(RendererConfig {
        backend_caps: RendererBackendCaps {
            max_texture_size: uvec2(1, 1),
        },
        ..RendererConfig::default()
    })?;
    assert!(capped
        .create_indexed_image(IndexedImageData::new(2, 1, vec![0, 0])?)
        .is_err());
    Ok(())
}

#[test]
fn indexed_unload_cascades_palette_variants_and_sprites() -> Result<()> {
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let indexed = renderer.create_indexed_image(IndexedImageData::new(1, 1, vec![0])?)?;
    let palette = Palette::from_colors(vec![Color::WHITE])?;
    let variant = renderer.palette_variant(indexed, palette, MaskPolicy::Opaque)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_sprite(
        SpriteSource::PaletteVariant(variant),
        SpriteInit::new(layer),
    )?;
    assert_eq!(renderer.render_quads().len(), 1);

    renderer.unload_indexed_image(indexed)?;
    assert!(renderer.render_quads().is_empty());
    assert!(renderer
        .create_sprite(
            SpriteSource::PaletteVariant(variant),
            SpriteInit::new(layer)
        )
        .is_err());
    Ok(())
}

fn unit_quad_geometry() -> Result<MeshGeometry> {
    MeshGeometry::indexed_triangles(
        vec![
            MeshVertex {
                position: vec2(0.0, 0.0),
                uv: vec2(0.0, 0.0),
                color: Color::WHITE,
            },
            MeshVertex {
                position: vec2(1.0, 0.0),
                uv: vec2(1.0, 0.0),
                color: Color::WHITE,
            },
            MeshVertex {
                position: vec2(0.0, 1.0),
                uv: vec2(0.0, 1.0),
                color: Color::WHITE,
            },
            MeshVertex {
                position: vec2(1.0, 1.0),
                uv: vec2(1.0, 1.0),
                color: Color::WHITE,
            },
        ],
        vec![0, 1, 2, 2, 1, 3],
    )
}

fn quad_geometry_with_uvs(uvs: [Vec2; 4]) -> Result<MeshGeometry> {
    MeshGeometry::indexed_triangles(
        vec![
            MeshVertex {
                position: vec2(0.0, 0.0),
                uv: uvs[0],
                color: Color::rgb(0.5, 1.0, 1.0),
            },
            MeshVertex {
                position: vec2(1.0, 0.0),
                uv: uvs[1],
                color: Color::WHITE,
            },
            MeshVertex {
                position: vec2(0.0, 1.0),
                uv: uvs[2],
                color: Color::WHITE,
            },
            MeshVertex {
                position: vec2(1.0, 1.0),
                uv: uvs[3],
                color: Color::WHITE,
            },
        ],
        vec![0, 1, 2, 2, 1, 3],
    )
}

fn test_palette_variant(renderer: &mut Renderer) -> Result<PaletteVariant> {
    let indexed = renderer.create_indexed_image(IndexedImageData::new(1, 1, vec![0])?)?;
    renderer.palette_variant(
        indexed,
        Palette::from_colors(vec![Color::WHITE])?,
        MaskPolicy::Opaque,
    )
}

#[test]
fn mesh_geometry_validates_shape_and_indices() -> Result<()> {
    assert!(MeshGeometry::indexed_triangles(Vec::new(), vec![0, 1, 2]).is_err());
    assert!(MeshGeometry::indexed_triangles(
        vec![MeshVertex {
            position: Vec2::ZERO,
            uv: Vec2::ZERO,
            color: Color::WHITE,
        }],
        vec![0, 1]
    )
    .is_err());
    assert!(MeshGeometry::indexed_triangles(
        vec![MeshVertex {
            position: Vec2::ZERO,
            uv: Vec2::ZERO,
            color: Color::WHITE,
        }],
        vec![0, 1, 2]
    )
    .is_err());
    assert!(unit_quad_geometry().is_ok());
    Ok(())
}

#[test]
fn mesh_extracts_textured_triangles_with_transform() -> Result<()> {
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(2, 2, vec![255; 16])?)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let item = renderer.create_mesh(
        MeshInit::new(layer, MeshSource::Image(image), unit_quad_geometry()?)
            .position(vec2(10.0, 20.0))
            .scale_uniform(4.0),
    )?;

    let primitives = renderer.render_primitives();
    assert_eq!(primitives.len(), 1);
    let RenderPrimitive::Mesh(mesh) = &primitives[0] else {
        panic!("expected a mesh primitive");
    };
    assert_eq!(mesh.item, item);
    assert_eq!(mesh.indices, vec![0, 1, 2, 2, 1, 3]);
    assert_eq!(mesh.vertices[0].position, vec2(10.0, 20.0));
    assert_eq!(mesh.vertices[3].position, vec2(14.0, 24.0));
    Ok(())
}

#[test]
fn atlas_mesh_rejects_repeat_and_out_of_range_uvs() -> Result<()> {
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(2, 2, vec![255; 16])?)?;
    let atlas = renderer.create_atlas(image)?;
    let region = renderer.atlas_region(&atlas, AtlasRegionRect::new(0, 0, 1, 1)?)?;
    let layer = renderer.create_layer(LayerConfig::default())?;

    assert!(renderer
        .create_mesh(
            MeshInit::new(
                layer,
                MeshSource::AtlasRegion(region),
                unit_quad_geometry()?
            )
            .wrap(TextureWrap::Repeat),
        )
        .is_err());

    let bad_uv = MeshGeometry::indexed_triangles(
        vec![
            MeshVertex {
                position: Vec2::ZERO,
                uv: vec2(2.0, 0.0),
                color: Color::WHITE,
            },
            MeshVertex {
                position: vec2(1.0, 0.0),
                uv: vec2(1.0, 0.0),
                color: Color::WHITE,
            },
            MeshVertex {
                position: vec2(0.0, 1.0),
                uv: vec2(0.0, 1.0),
                color: Color::WHITE,
            },
        ],
        vec![0, 1, 2],
    )?;
    assert!(renderer
        .create_mesh(MeshInit::new(
            layer,
            MeshSource::AtlasRegion(region),
            bad_uv
        ))
        .is_err());
    Ok(())
}

#[test]
fn mesh_sources_remap_atlas_uvs_and_allow_repeat_for_full_textures() -> Result<()> {
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(4, 4, vec![255; 64])?)?;
    let atlas = renderer.create_atlas(image)?;
    let region = renderer.atlas_region(&atlas, AtlasRegionRect::new(1, 2, 2, 1)?)?;
    let variant = test_palette_variant(&mut renderer)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let repeated = quad_geometry_with_uvs([
        vec2(-1.0, -0.5),
        vec2(2.0, -0.5),
        vec2(-1.0, 1.5),
        vec2(2.0, 1.5),
    ])?;

    renderer.create_mesh(
        MeshInit::new(layer, MeshSource::Image(image), repeated.clone()).wrap(TextureWrap::Repeat),
    )?;
    renderer.create_mesh(MeshInit::new(
        layer,
        MeshSource::PaletteVariant(variant),
        repeated,
    ))?;
    renderer.create_mesh(MeshInit::new(
        layer,
        MeshSource::AtlasRegion(region),
        unit_quad_geometry()?,
    ))?;

    let primitives = renderer.render_primitives();
    assert_eq!(primitives.len(), 3);
    let RenderPrimitive::Mesh(image_mesh) = &primitives[0] else {
        panic!("expected image mesh");
    };
    assert_eq!(image_mesh.wrap, TextureWrap::Repeat);
    assert_eq!(image_mesh.vertices[0].uv, vec2(-1.0, -0.5));
    let RenderPrimitive::Mesh(variant_mesh) = &primitives[1] else {
        panic!("expected palette-variant mesh");
    };
    assert_eq!(variant_mesh.vertices[3].uv, vec2(2.0, 1.5));
    let RenderTexture::PaletteVariant { .. } = variant_mesh.texture else {
        panic!("expected palette-variant mesh texture");
    };
    let RenderPrimitive::Mesh(atlas_mesh) = &primitives[2] else {
        panic!("expected atlas mesh");
    };
    assert_eq!(atlas_mesh.vertices[0].uv, vec2(0.25, 0.5));
    assert_eq!(atlas_mesh.vertices[3].uv, vec2(0.75, 0.75));
    Ok(())
}

#[test]
fn mesh_mutation_updates_source_geometry_wrap_transform_color_and_order() -> Result<()> {
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(2, 2, vec![255; 16])?)?;
    let variant = test_palette_variant(&mut renderer)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let item = renderer.create_mesh(MeshInit::new(
        layer,
        MeshSource::Image(image),
        unit_quad_geometry()?,
    ))?;

    let triangle = MeshGeometry::indexed_triangles(
        vec![
            MeshVertex {
                position: vec2(0.0, 0.0),
                uv: vec2(0.0, 0.0),
                color: Color::rgb(0.5, 1.0, 1.0),
            },
            MeshVertex {
                position: vec2(2.0, 0.0),
                uv: vec2(1.0, 0.0),
                color: Color::WHITE,
            },
            MeshVertex {
                position: vec2(0.0, 2.0),
                uv: vec2(0.0, 1.0),
                color: Color::WHITE,
            },
        ],
        vec![0, 1, 2],
    )?;
    renderer.update_mesh(
        item,
        MeshMutation::new()
            .source(MeshSource::PaletteVariant(variant))
            .geometry(triangle)
            .wrap(TextureWrap::Repeat)
            .z(-2)
            .position(vec2(3.0, 4.0))
            .scale_uniform(2.0)
            .color_mod(Color::rgba(0.5, 0.25, 1.0, 0.5)),
    )?;

    let primitives = renderer.render_primitives();
    let RenderPrimitive::Mesh(mesh) = &primitives[0] else {
        panic!("expected mesh primitive");
    };
    assert_eq!(mesh.item, item);
    assert_eq!(mesh.wrap, TextureWrap::Repeat);
    assert_eq!(mesh.indices, vec![0, 1, 2]);
    assert_eq!(mesh.vertices[0].position, vec2(3.0, 4.0));
    assert_eq!(mesh.vertices[1].position, vec2(7.0, 4.0));
    assert_eq!(mesh.vertices[0].color, Color::rgba(0.25, 0.25, 1.0, 0.5));
    let RenderTexture::PaletteVariant { .. } = mesh.texture else {
        panic!("expected palette-variant mesh texture");
    };
    Ok(())
}

#[test]
fn meshes_render_in_layer_z_insertion_order_with_sprites_and_text() -> Result<()> {
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(2, 2, vec![255; 16])?)?;
    let font = renderer.create_ttf_font(kenney_ttf())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let sprite = renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer).z(0))?;
    let mesh = renderer
        .create_mesh(MeshInit::new(layer, MeshSource::Image(image), unit_quad_geometry()?).z(-1))?;
    let text = renderer.create_text(TextInit::new(font, layer).text("A").font_size_px(24).z(1))?;

    let primitives = renderer.render_primitives();
    assert!(matches!(&primitives[0], RenderPrimitive::Mesh(rendered) if rendered.item == mesh));
    assert!(matches!(&primitives[1], RenderPrimitive::Quad(rendered) if rendered.item == sprite));
    assert!(primitives.iter().skip(2).all(
        |primitive| matches!(primitive, RenderPrimitive::Quad(rendered) if rendered.item == text)
    ));
    Ok(())
}

#[test]
fn mesh_cleanup_tracks_image_atlas_palette_and_indexed_lifetimes() -> Result<()> {
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(2, 2, vec![255; 16])?)?;
    let atlas = renderer.create_atlas(image)?;
    let region = renderer.atlas_region(&atlas, AtlasRegionRect::new(0, 0, 1, 1)?)?;
    let indexed = renderer.create_indexed_image(IndexedImageData::new(1, 1, vec![0])?)?;
    let variant = renderer.palette_variant(
        indexed,
        Palette::from_colors(vec![Color::WHITE])?,
        MaskPolicy::Opaque,
    )?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_mesh(MeshInit::new(
        layer,
        MeshSource::Image(image),
        unit_quad_geometry()?,
    ))?;
    renderer.create_mesh(MeshInit::new(
        layer,
        MeshSource::AtlasRegion(region),
        unit_quad_geometry()?,
    ))?;
    renderer.create_mesh(MeshInit::new(
        layer,
        MeshSource::PaletteVariant(variant),
        unit_quad_geometry()?,
    ))?;
    assert_eq!(renderer.render_primitives().len(), 3);

    renderer.unload_image(image)?;
    let primitives = renderer.render_primitives();
    assert_eq!(primitives.len(), 1);
    assert!(
        matches!(&primitives[0], RenderPrimitive::Mesh(mesh) if matches!(mesh.texture, RenderTexture::PaletteVariant { .. }))
    );

    renderer.unload_indexed_image(indexed)?;
    assert!(renderer.render_primitives().is_empty());
    Ok(())
}

#[test]
fn text_glyphs_share_final_page_snapshot_across_items() -> Result<()> {
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let font = renderer.create_ttf_font(kenney_ttf())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_text(TextInit::new(font, layer).text("AB").font_size_px(24))?;
    renderer.create_text(TextInit::new(font, layer).text("CD").font_size_px(24))?;

    let quads = renderer.render_quads();
    assert!(quads.len() >= 4);
    let mut page = None;
    for quad in &quads {
        let RenderTexture::GlyphAtlas {
            page: glyph_page, ..
        } = &quad.texture
        else {
            panic!("text should render from glyph atlas pages");
        };
        if let Some((id, version)) = page {
            assert_eq!((glyph_page.id, glyph_page.version), (id, version));
        } else {
            page = Some((glyph_page.id, glyph_page.version));
        }
    }
    Ok(())
}

#[test]
fn atlas_region_rect_rejects_zero_dimensions() {
    assert!(AtlasRegionRect::new(0, 0, 0, 16).is_err());
    assert!(AtlasRegionRect::new(0, 0, 16, 0).is_err());
}

#[test]
fn ready_image_atlas_region_bounds_are_validated_synchronously() -> Result<()> {
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(16, 16, vec![255; 16 * 16 * 4])?)?;
    let atlas = renderer.create_atlas(image)?;
    let error = renderer
        .atlas_region(&atlas, AtlasRegionRect::new(12, 0, 8, 8)?)
        .expect_err("out-of-bounds ready region should fail synchronously");
    assert!(error.to_string().contains("exceeds source image bounds"));
    Ok(())
}

#[test]
fn atlas_region_from_loading_image_validates_after_prepare() -> Result<()> {
    let mut assets = Assets::new();
    let channels = assets.load_channels().expect("channels");
    let image = assets.load_image("sheet.png");
    let request = channels.requests.recv().expect("request");

    let mut renderer = Renderer::new(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let atlas = renderer.create_atlas(image.clone())?;
    let region = renderer.atlas_region(&atlas, AtlasRegionRect::new(16, 0, 16, 16)?)?;
    renderer.create_sprite(SpriteSource::AtlasRegion(region), SpriteInit::new(layer))?;

    assert!(!region.is_ready());
    assert!(renderer.render_sprites().is_empty());
    channels.completions.send(CompletedLoad {
        id: request.id,
        result: Ok(LoadedAsset::Image(ImageData::rgba8(
            32,
            16,
            vec![255; 32 * 16 * 4],
        )?)),
    })?;
    assets.prepare()?;
    renderer.prepare()?;

    assert!(region.is_ready());
    let sprites = renderer.render_sprites();
    assert_eq!(sprites.len(), 1);
    assert_eq!(sprites[0].source_rect, AtlasRegionRect::new(16, 0, 16, 16)?);
    assert_eq!(sprites[0].size, vec2(16.0, 16.0));
    Ok(())
}

#[test]
fn invalid_pending_atlas_region_becomes_stable_failed_region() -> Result<()> {
    let mut assets = Assets::new();
    let channels = assets.load_channels().expect("channels");
    let image = assets.load_image("sheet.png");
    let request = channels.requests.recv().expect("request");

    let mut renderer = Renderer::new(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let atlas = renderer.create_atlas(image.clone())?;
    let region = renderer.atlas_region(&atlas, AtlasRegionRect::new(24, 0, 16, 16)?)?;
    renderer.create_sprite(SpriteSource::AtlasRegion(region), SpriteInit::new(layer))?;

    channels.completions.send(CompletedLoad {
        id: request.id,
        result: Ok(LoadedAsset::Image(ImageData::rgba8(
            32,
            16,
            vec![255; 32 * 16 * 4],
        )?)),
    })?;
    assets.prepare()?;
    renderer.prepare()?;
    renderer.prepare()?;

    assert!(region.is_failed());
    assert!(region
        .error()
        .unwrap()
        .contains("exceeds source image bounds"));
    assert!(renderer.render_sprites().is_empty());
    Ok(())
}

#[test]
fn failed_source_image_fails_pending_atlas_region() -> Result<()> {
    let mut assets = Assets::new();
    let channels = assets.load_channels().expect("channels");
    let image = assets.load_image("missing.png");
    let request = channels.requests.recv().expect("request");

    let mut renderer = Renderer::new(RendererConfig::default())?;
    let atlas = renderer.create_atlas(image.clone())?;
    let region = renderer.atlas_region(&atlas, AtlasRegionRect::new(0, 0, 16, 16)?)?;
    channels
        .completions
        .send(CompletedLoad::failed(&request, "missing"))?;
    assets.prepare()?;
    renderer.prepare()?;

    assert!(region.is_failed());
    assert_eq!(
        region.error().as_deref(),
        Some("atlas source image failed: missing")
    );
    Ok(())
}

#[test]
fn sprite_source_mutates_between_atlas_regions() -> Result<()> {
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(32, 16, vec![255; 32 * 16 * 4])?)?;
    let atlas = renderer.create_atlas(image)?;
    let first = renderer.atlas_region(&atlas, AtlasRegionRect::new(0, 0, 16, 16)?)?;
    let second = renderer.atlas_region(&atlas, AtlasRegionRect::new(16, 0, 16, 16)?)?;
    let item = renderer.create_sprite(SpriteSource::AtlasRegion(first), SpriteInit::new(layer))?;

    renderer.update_sprite(
        item,
        SpriteMutation::new().source(SpriteSource::AtlasRegion(second)),
    )?;

    let sprites = renderer.render_sprites();
    assert_eq!(sprites.len(), 1);
    assert_eq!(sprites[0].source_rect, AtlasRegionRect::new(16, 0, 16, 16)?);
    Ok(())
}

#[test]
fn sprites_render_in_layer_z_insertion_order() -> Result<()> {
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let back = renderer.create_layer(LayerConfig { priority: 0 })?;
    let front = renderer.create_layer(LayerConfig { priority: 10 })?;
    let image = renderer.create_image(ImageData::rgba8(1, 1, vec![255, 255, 255, 255])?)?;

    let mut front_init = SpriteInit::new(front);
    front_init.z = -100;
    let front_item = renderer.create_sprite(SpriteSource::Image(image), front_init)?;

    let mut back_second = SpriteInit::new(back);
    back_second.z = 5;
    let back_second_item = renderer.create_sprite(SpriteSource::Image(image), back_second)?;

    let mut back_first = SpriteInit::new(back);
    back_first.z = 5;
    let back_first_item = renderer.create_sprite(SpriteSource::Image(image), back_first)?;

    let ordered = renderer.render_sprites();
    assert_eq!(ordered[0].item, back_second_item);
    assert_eq!(ordered[1].item, back_first_item);
    assert_eq!(ordered[2].item, front_item);
    Ok(())
}

#[test]
fn layer_and_sprite_transforms_are_baked_without_reordering() -> Result<()> {
    let mut renderer = Renderer::new(RendererConfig {
        viewport: ViewportConfig {
            size: uvec2(320, 240),
        },
        ..RendererConfig::default()
    })?;
    assert_eq!(renderer.viewport().size, uvec2(320, 240));
    let layer = renderer.create_layer(LayerConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(10, 20, vec![255; 10 * 20 * 4])?)?;
    let init = SpriteInit::new(layer)
        .position(vec2(100.0, 50.0))
        .scale(vec2(-2.0, 3.0))
        .origin(vec2(5.0, 10.0));
    let item = renderer.create_sprite(SpriteSource::Image(image), init)?;
    renderer.set_layer_transform(layer, Transform2D::translation(vec2(10.0, 1.0)))?;

    let quads = renderer.render_quads();

    assert_eq!(quads[0].item, item);
    assert_eq!(quads[0].positions[0], vec2(120.0, 21.0));
    assert_eq!(quads[0].positions[1], vec2(100.0, 21.0));
    assert_eq!(quads[0].positions[2], vec2(120.0, 81.0));
    Ok(())
}

#[test]
fn sprite_builders_and_flip_state_are_extracted() -> Result<()> {
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(10, 20, vec![255; 10 * 20 * 4])?)?;

    let item = renderer.create_sprite(
        SpriteSource::Image(image),
        SpriteInit::new(layer)
            .position(vec2(100.0, 50.0))
            .scale_uniform(2.0)
            .origin(vec2(5.0, 10.0))
            .flip_h(true),
    )?;

    let quads = renderer.render_quads();
    assert_eq!(quads[0].item, item);
    assert_eq!(quads[0].positions[0], vec2(110.0, 30.0));
    assert_eq!(quads[0].positions[1], vec2(90.0, 30.0));

    renderer.update_sprite(
        item,
        SpriteMutation::new()
            .position(vec2(120.0, 60.0))
            .scale(vec2(1.0, 1.0))
            .flip_h(false)
            .flip_v(true),
    )?;

    let quads = renderer.render_quads();
    assert_eq!(quads[0].positions[0], vec2(115.0, 70.0));
    assert_eq!(quads[0].positions[2], vec2(115.0, 50.0));
    Ok(())
}

#[test]
fn stale_layer_transform_returns_stale_handle() -> Result<()> {
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.destroy_layer(layer)?;
    let error = renderer
        .set_layer_transform(layer, Transform2D::identity())
        .expect_err("destroyed layer should be stale");
    assert!(error.downcast_ref::<StaleHandle>().is_some());
    Ok(())
}

#[test]
fn unloaded_image_rejects_new_sprite_sources() -> Result<()> {
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(1, 1, vec![255; 4])?)?;

    renderer.unload_image(image)?;
    renderer.unload_image(image)?;
    let error = renderer
        .create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))
        .expect_err("unloaded image should be stale");
    let stale = error.downcast_ref::<StaleHandle>().expect("stale handle");
    assert_eq!(stale.kind, HandleKind::Image);
    Ok(())
}

#[test]
fn unloaded_sound_rejects_play() -> Result<()> {
    let mut audio = Audio::new(AudioConfig::default())?;
    let sound = audio.create_sound(SoundPayload::Pcm(DecodedPcm::new(48_000, 1, vec![0; 16])?))?;

    audio.unload_sound(sound)?;
    audio.unload_sound(sound)?;
    let error = audio
        .play(sound, PlayParams::default())
        .expect_err("unloaded sound should be stale");
    let stale = error.downcast_ref::<StaleHandle>().expect("stale handle");
    assert_eq!(stale.kind, HandleKind::Sound);
    Ok(())
}

#[test]
fn destroy_layer_cascades_and_destroy_is_idempotent() -> Result<()> {
    let mut renderer = Renderer::new(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(1, 1, vec![255, 255, 255, 255])?)?;
    let item = renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?;
    renderer.destroy_layer(layer)?;
    renderer.destroy_layer(layer)?;
    renderer.destroy_item(item)?;
    let error = renderer
        .update_sprite(item, SpriteMutation::new())
        .expect_err("update should fail after cascade");
    assert!(error.downcast_ref::<StaleHandle>().is_some());
    Ok(())
}
