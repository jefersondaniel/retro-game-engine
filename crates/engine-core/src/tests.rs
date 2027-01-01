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

mod atlas;
mod atlas_admission;
mod bitmap_font_rendering;
mod culling;
mod draw_order;
mod glyph_preparation;
mod grey_images;
mod images_made_again;
mod indexed_image_views;
mod item_visibility;
mod layer_dependencies;
mod layer_runs;
mod linear_sampling;
mod mesh_vertices;
mod output_scale_text;
mod oversized_textures;
mod palette_text;
mod premultiplied_images;
mod prewarm;
mod render_extraction_scratch;
mod sprite_sheet;
mod text_metrics;
mod truetype_fallbacks;
mod truetype_outlines;
mod truetype_tables;
mod unload_if_unused;
mod viewport_mutation;

struct TestGame {
    frames: u64,
}

thread_local! {
    static RUN_LIST: RefCell<host::RunList> = RefCell::new(host::RunList::new());
}

/// Start a frame and list its runs as hosts do, into one run list kept from
/// frame to frame: it is updated in place whenever this renderer filled it
/// last, which `Renderer::list_runs` checks against a whole fill in tests.
pub(crate) fn begin_frame_runs(
    renderer: &mut Renderer,
    context: host::RendererOutputContext,
) -> Vec<host::RenderRun> {
    RUN_LIST.with(|list| {
        let mut list = list.borrow_mut();
        host::begin_render_frame(renderer, context, &mut list);
        list.runs().to_vec()
    })
}

pub(crate) fn kenney_ttf() -> TtfFontData {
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
            let left_metrics = data.metrics(left, font_size);
            if left_metrics.width == 0 || left_metrics.height == 0 {
                continue;
            }
            for right in CANDIDATES.chars() {
                let right_metrics = data.metrics(right, font_size);
                if right_metrics.width == 0 || right_metrics.height == 0 {
                    continue;
                }
                let kerning = data.horizontal_kern(left, right, font_size).unwrap_or(0.0);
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
    fn playback_start_gate(&self) -> BackendStartGate {
        BackendStartGate::Open
    }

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

    fn pause(&mut self, _playback: BackendPlaybackId) -> Result<()> {
        Ok(())
    }

    fn resume(
        &mut self,
        _playback: BackendPlaybackId,
        _params: &PlayParams,
    ) -> Result<BackendResume> {
        Ok(BackendResume::Resumed)
    }
}

#[test]
fn adapter_constructs_and_frames_game() -> Result<()> {
    let input = SampledInputs::default();
    let mut input_bindings =
        InputBindings::for_host_config(&InputConfig::default().validate().unwrap());
    let mut runtime = host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let mut renderer = runtime.take_renderer(RendererConfig::default())?;
    let mut audio = runtime.take_audio(AudioConfig::default())?;
    let mut effects = Vec::new();
    let mut ctx = FrameContext {
        frame: 0,
        dt: Duration::ZERO,
        time: crate::FrameTime::default(),
        focused: true,
        available_heap_bytes: None,
        input: &input,
        input_bindings: &mut input_bindings,
        rumble: &mut crate::Rumble::default(),
        render_stats: RenderStats::default(),
        assets: &mut assets,
        renderer: &mut renderer,
        audio: &mut audio,
        storage: &mut crate::Storage::default(),
        workers: &mut crate::Workers::default(),
        host_effects: &mut effects,
    };
    let mut adapter = GameAdapter::<TestGame>::new(&mut ctx)?;
    adapter.frame(&mut ctx)?;
    assert_eq!(ctx.renderer.clear_color(), Color::rgb(0.1, 0.2, 0.3));
    Ok(())
}

#[test]
fn asset_handles_are_copy_send_sync_keys() -> Result<()> {
    fn assert_handle<T: Copy + Send + Sync + 'static>() {}
    assert_handle::<Image>();
    assert_handle::<Sound>();
    assert_handle::<Font>();
    assert_handle::<SpriteSheet>();
    assert_handle::<SpriteRegion>();
    assert_handle::<IndexedImage>();
    assert_handle::<PaletteVariant>();

    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(1, 1, vec![255; 4])?)?;
    let sheet = renderer.create_sprite_sheet(image)?;
    let region = renderer.sprite_region(&sheet, SpriteRegionRect::new(0, 0, 1, 1)?)?;
    let copied = region;
    assert_eq!(region.debug_id(), copied.debug_id());
    Ok(())
}

#[test]
fn unloaded_path_backed_image_reloads_with_fresh_generation() -> Result<()> {
    let mut runtime = host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let channels = assets.load_channels().expect("channels");
    let image = assets.load_image("sprite.png");
    let first_request = channels.requests.recv().expect("first request");

    let mut renderer = runtime.take_renderer(RendererConfig::default())?;
    renderer.unload_image(image)?;
    let reloaded = assets.load_image("sprite.png");
    let second_request = channels.requests.recv().expect("second request");

    assert_ne!(image.debug_id(), reloaded.debug_id());
    assert_eq!(first_request.path, second_request.path);
    assert_eq!(second_request.kind, AssetKind::Image);
    Ok(())
}

#[test]
fn play_on_loading_sound_starts_after_install() -> Result<()> {
    let mut runtime = host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let channels = assets.load_channels().expect("channels");
    let sound = assets.load_audio("jump.ogg");
    let request = channels.requests.recv().expect("request");
    let backend = SpyAudioBackend::new();
    let spy = Rc::clone(&backend.state);
    let mut audio = runtime.take_audio_with_backend(AudioConfig::default(), Box::new(backend))?;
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
    assert_eq!(audio.sound_status(sound)?, ResourceStatus::Ready);
    assert_eq!(spy.borrow().play_params.len(), 1);
    Ok(())
}

#[test]
fn failed_sound_play_is_silent_no_op() -> Result<()> {
    let mut runtime = host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let channels = assets.load_channels().expect("channels");
    let sound = assets.load_audio("missing.ogg");
    let request = channels.requests.recv().expect("request");
    let backend = SpyAudioBackend::new();
    let spy = Rc::clone(&backend.state);
    let mut audio = runtime.take_audio_with_backend(AudioConfig::default(), Box::new(backend))?;
    audio.play(sound, PlayParams::default())?;

    channels
        .completions
        .send(CompletedLoad::failed(&request, "missing"))?;
    assets.prepare()?;
    audio.prepare()?;
    let error = audio.sound_error(sound)?.expect("sound should be failed");
    assert!(error.contains("missing.ogg"));
    assert!(error.contains("missing"));
    assert!(spy.borrow().play_params.is_empty());
    Ok(())
}

#[test]
fn stale_audio_group_rejects_play() -> Result<()> {
    let mut audio = test_audio(AudioConfig::default())?;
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
    let mut audio = test_audio_with_backend(AudioConfig::default(), Box::new(backend))?;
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
    let mut audio = test_audio(AudioConfig::default())?;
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
fn retained_text_from_loading_font_appears_after_renderer_install() -> Result<()> {
    let mut runtime = host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let channels = assets.load_channels().expect("channels");
    let font = assets.load_ttf("hud.ttf");
    let request = channels.requests.recv().expect("request");

    let mut renderer = runtime.take_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.create_text(TextInit::new(font, layer).text("Score").font_size_px(24))?;
    assert!(renderer.render_quads().is_empty());

    channels.completions.send(CompletedLoad {
        id: request.id,
        result: Ok(LoadedAsset::Font(kenney_ttf())),
    })?;
    assets.prepare()?;
    assets.prepare_renderer(&mut renderer)?;

    assert_eq!(renderer.font_status(font)?, ResourceStatus::Ready);
    assert!(!renderer.render_quads().is_empty());
    Ok(())
}

#[test]
fn text_alignment_offsets_lines_from_anchor() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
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
    let mut renderer = test_renderer(RendererConfig::default())?;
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
    let mut renderer = test_renderer(RendererConfig::default())?;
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
        let mut renderer = test_renderer(RendererConfig::default())?;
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
    let left_metrics = font_data.metrics(left, font_size as f32);
    let right_metrics = font_data.metrics(right, font_size as f32);
    let expected_width = left_metrics.advance_width + kerning + right_metrics.advance_width;
    let expected_delta =
        left_metrics.advance_width + kerning + right_metrics.xmin as f32 - left_metrics.xmin as f32;

    let mut renderer = test_renderer(RendererConfig::default())?;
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
    let mut renderer = test_renderer(RendererConfig::default())?;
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
    let mut renderer = test_renderer(RendererConfig::default())?;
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
    let mut runtime = host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let channels = assets.load_channels().expect("channels");
    let image = assets.load_image("sprite.png");
    let request = channels.requests.recv().expect("request");

    let mut renderer = runtime.take_renderer(RendererConfig::default())?;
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
    assets.prepare_renderer(&mut renderer)?;
    renderer.prepare()?;
    assert_eq!(renderer.render_sprites().len(), 1);
    Ok(())
}

#[test]
fn render_quads_share_image_snapshots_without_pixel_clones() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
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
    assert!(std::ptr::eq(
        a.pixels.in_memory().expect("kept in memory"),
        b.pixels.in_memory().expect("kept in memory")
    ));
    Ok(())
}

/// The four RGBA8 texels `index` maps to in `row` of a palette page.
fn palette_texel(page: &PalettePageTexture, row: u32, index: usize) -> &[u8] {
    let start = (row as usize * PALETTE_PAGE_SIZE as usize + index) * 4;
    &page.pixels[start..start + 4]
}

#[test]
fn palette_variant_draws_indices_through_a_palette_row() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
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
    let RenderTexture::Indexed {
        indices,
        palette,
        palette_row,
    } = &quads[0].texture
    else {
        panic!("sprite should render from an index texture");
    };
    // The image has a texture of its own; the quad samples all of it.
    let rect = quads[0].source_rect;
    assert_eq!((rect.width, rect.height), (2, 1));
    let start = (rect.y * indices.width + rect.x) as usize;
    assert_eq!(&indices.indices.read()[start..start + 2], &[0, 1]);
    assert_eq!(palette_texel(palette, *palette_row, 0), &[0, 0, 0, 0]);
    assert_eq!(palette_texel(palette, *palette_row, 1), &[0, 0, 255, 255]);
    Ok(())
}

#[test]
fn palette_variant_dedupes_and_update_mutates_aliases() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let indexed = renderer.create_indexed_image(IndexedImageData::new(1, 1, vec![0])?)?;
    let red = Palette::from_colors(vec![Color::rgb(1.0, 0.0, 0.0)])?;
    let blue = Palette::from_colors(vec![Color::rgb(0.0, 0.0, 1.0)])?;

    let first = renderer.palette_variant(indexed, red.clone(), MaskPolicy::Opaque)?;
    let second = renderer.palette_variant(indexed, red, MaskPolicy::Opaque)?;
    assert_eq!(first, second);
    let initial = renderer
        .palette_variant_texture(first)
        .expect("initial variant texture");
    let (indices, red_row) = (initial.indices, initial.palette_row);

    renderer.update_palette_variant(first, blue.clone())?;
    let updated = renderer
        .palette_variant_texture(second)
        .expect("updated variant texture");
    let (updated_indices, page, blue_row) = (updated.indices, updated.palette, updated.palette_row);
    assert_eq!(
        updated_indices.id, indices.id,
        "indices are not re-uploaded"
    );
    assert_eq!(palette_texel(&page, blue_row, 0), &[0, 0, 255, 255]);

    // The handle moved off the red palette, so asking for blue makes a new
    // handle, which shares the updated variant's row.
    let third = renderer.palette_variant(indexed, blue, MaskPolicy::Opaque)?;
    assert_ne!(first, third);
    let third_row = renderer
        .palette_variant_texture(third)
        .expect("replacement variant texture")
        .palette_row;
    assert_eq!(third_row, blue_row);
    assert_ne!(blue_row, red_row);
    Ok(())
}

#[test]
fn palette_rows_are_shared_by_palette_and_reused_once_free() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let a = renderer.create_indexed_image(IndexedImageData::new(1, 1, vec![0])?)?;
    let b = renderer.create_indexed_image(IndexedImageData::new(1, 1, vec![0])?)?;
    let red = Palette::from_colors(vec![Color::rgb(1.0, 0.0, 0.0)])?;
    let green = Palette::from_colors(vec![Color::rgb(0.0, 1.0, 0.0)])?;

    let red_a = renderer.palette_variant(a, red.clone(), MaskPolicy::Opaque)?;
    let red_b = renderer.palette_variant(b, red, MaskPolicy::Opaque)?;
    let row = |renderer: &Renderer, variant| {
        renderer
            .palette_variant_texture(variant)
            .expect("variant texture")
            .palette_row
    };
    assert_eq!(row(&renderer, red_a), row(&renderer, red_b));

    let green_a = renderer.palette_variant(a, green.clone(), MaskPolicy::Opaque)?;
    let green_row = row(&renderer, green_a);
    assert_ne!(green_row, row(&renderer, red_a));

    // Freeing the only green user frees its row for the next palette.
    renderer.destroy_palette_variant(green_a)?;
    let blue = Palette::from_colors(vec![Color::rgb(0.0, 0.0, 1.0)])?;
    let blue_b = renderer.palette_variant(b, blue, MaskPolicy::Opaque)?;
    assert_eq!(row(&renderer, blue_b), green_row);
    Ok(())
}

/// The variant cache is keyed on rows, and rows get reused: an entry must
/// leave with its variant, or a new palette would find someone else's.
#[test]
fn a_reused_row_does_not_find_the_variant_that_left_it() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = renderer.create_indexed_image(IndexedImageData::new(1, 1, vec![0])?)?;
    let palette = |r, g, b| Palette::from_colors(vec![Color::rgb(r, g, b)]);
    let row = |renderer: &Renderer, variant| {
        renderer
            .palette_variant_texture(variant)
            .expect("variant texture")
            .palette_row
    };

    let destroyed = renderer.palette_variant(image, palette(1.0, 0.0, 0.0)?, MaskPolicy::Opaque)?;
    let freed_row = row(&renderer, destroyed);
    renderer.destroy_palette_variant(destroyed)?;
    let next = renderer.palette_variant(image, palette(0.0, 1.0, 0.0)?, MaskPolicy::Opaque)?;
    assert_eq!(row(&renderer, next), freed_row, "the row was reused");
    assert_ne!(next, destroyed);

    // An updated variant leaves the cache, and its old row can be reused too.
    renderer.update_palette_variant(next, palette(0.0, 0.0, 1.0)?)?;
    let moved_to = row(&renderer, next);
    let other = renderer.palette_variant(image, palette(1.0, 1.0, 0.0)?, MaskPolicy::Opaque)?;
    assert_eq!(row(&renderer, other), freed_row, "the row was reused");
    assert_ne!(other, next);

    // Asking for the palette an updated variant moved to makes a new variant
    // on the same row, so re-tinting that variant won't recolor this one.
    let same_colors =
        renderer.palette_variant(image, palette(0.0, 0.0, 1.0)?, MaskPolicy::Opaque)?;
    assert_ne!(same_colors, next);
    assert_eq!(row(&renderer, same_colors), moved_to);
    Ok(())
}

#[test]
fn palette_variant_rejects_indices_outside_the_palette() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let indexed = renderer.create_indexed_image(IndexedImageData::new(2, 1, vec![0, 2])?)?;
    let palette = Palette::from_colors(vec![Color::WHITE])?;
    assert!(renderer
        .palette_variant(indexed, palette.clone(), MaskPolicy::Opaque)
        .is_err());
    let masked = renderer.create_indexed_image(IndexedImageData::new(1, 1, vec![0])?)?;
    assert!(renderer
        .palette_variant(masked, palette, MaskPolicy::Index0Transparent)
        .is_ok());
    Ok(())
}

#[test]
fn indexed_unload_cascades_palette_variants_and_sprites() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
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
            MeshVertex::new(vec2(0.0, 0.0), vec2(0.0, 0.0), Color::WHITE),
            MeshVertex::new(vec2(1.0, 0.0), vec2(1.0, 0.0), Color::WHITE),
            MeshVertex::new(vec2(0.0, 1.0), vec2(0.0, 1.0), Color::WHITE),
            MeshVertex::new(vec2(1.0, 1.0), vec2(1.0, 1.0), Color::WHITE),
        ],
        vec![0, 1, 2, 2, 1, 3],
    )
}

fn quad_geometry_with_uvs(uvs: [Vec2; 4]) -> Result<MeshGeometry> {
    MeshGeometry::indexed_triangles(
        vec![
            MeshVertex::new(vec2(0.0, 0.0), uvs[0], Color::rgb(0.5, 1.0, 1.0)),
            MeshVertex::new(vec2(1.0, 0.0), uvs[1], Color::WHITE),
            MeshVertex::new(vec2(0.0, 1.0), uvs[2], Color::WHITE),
            MeshVertex::new(vec2(1.0, 1.0), uvs[3], Color::WHITE),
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
        vec![MeshVertex::new(Vec2::ZERO, Vec2::ZERO, Color::WHITE)],
        vec![0, 1]
    )
    .is_err());
    assert!(MeshGeometry::indexed_triangles(
        vec![MeshVertex::new(Vec2::ZERO, Vec2::ZERO, Color::WHITE)],
        vec![0, 1, 2]
    )
    .is_err());
    assert!(unit_quad_geometry().is_ok());
    Ok(())
}

#[test]
fn mesh_vertex_w_is_flat_by_default_and_must_be_positive() -> Result<()> {
    let vertex = MeshVertex::new(Vec2::ZERO, Vec2::ZERO, Color::WHITE);
    assert_eq!(vertex.w, 1.0);
    let triangle = |w: f32| {
        MeshGeometry::indexed_triangles(
            vec![
                vertex.w(w),
                MeshVertex::new(Vec2::X, Vec2::X, Color::WHITE),
                MeshVertex::new(Vec2::Y, Vec2::Y, Color::WHITE),
            ],
            vec![0, 1, 2],
        )
    };
    assert!(triangle(0.25).is_ok());
    assert!(triangle(4.0).is_ok());
    for invalid in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        assert!(triangle(invalid).is_err(), "w = {invalid} is refused");
    }
    Ok(())
}

#[test]
fn mesh_extraction_keeps_each_vertex_w() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(2, 2, vec![255; 16])?)?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let geometry = MeshGeometry::indexed_triangles(
        vec![
            MeshVertex::new(Vec2::ZERO, Vec2::ZERO, Color::WHITE).w(0.5),
            MeshVertex::new(Vec2::X, Vec2::X, Color::WHITE).w(2.0),
            MeshVertex::new(Vec2::Y, Vec2::Y, Color::WHITE),
        ],
        vec![0, 1, 2],
    )?;
    renderer
        .create_mesh(MeshInit::new(layer, MeshSource::Image(image), geometry).scale_uniform(3.0))?;
    let primitives = renderer.render_primitives();
    let RenderPrimitive::Mesh(mesh) = &primitives[0] else {
        panic!("expected a mesh primitive");
    };
    // Transforms move positions, never weights.
    let weights: Vec<f32> = mesh.vertices().map(|vertex| vertex.w).collect();
    assert_eq!(weights, [0.5, 2.0, 1.0]);
    Ok(())
}

#[test]
fn mesh_extracts_textured_triangles_with_transform() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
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
    assert_eq!(mesh.indices(), [0, 1, 2, 2, 1, 3]);
    assert_eq!(mesh.vertex(0).position, vec2(10.0, 20.0));
    assert_eq!(mesh.vertex(3).position, vec2(14.0, 24.0));
    Ok(())
}

#[test]
fn atlas_mesh_rejects_repeat_and_out_of_range_uvs() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(2, 2, vec![255; 16])?)?;
    let sheet = renderer.create_sprite_sheet(image)?;
    let region = renderer.sprite_region(&sheet, SpriteRegionRect::new(0, 0, 1, 1)?)?;
    let layer = renderer.create_layer(LayerConfig::default())?;

    assert!(renderer
        .create_mesh(
            MeshInit::new(
                layer,
                MeshSource::SpriteRegion(region),
                unit_quad_geometry()?
            )
            .wrap(TextureWrap::Repeat),
        )
        .is_err());

    let bad_uv = MeshGeometry::indexed_triangles(
        vec![
            MeshVertex::new(Vec2::ZERO, vec2(2.0, 0.0), Color::WHITE),
            MeshVertex::new(vec2(1.0, 0.0), vec2(1.0, 0.0), Color::WHITE),
            MeshVertex::new(vec2(0.0, 1.0), vec2(0.0, 1.0), Color::WHITE),
        ],
        vec![0, 1, 2],
    )?;
    assert!(renderer
        .create_mesh(MeshInit::new(
            layer,
            MeshSource::SpriteRegion(region),
            bad_uv
        ))
        .is_err());
    Ok(())
}

#[test]
fn mesh_sources_remap_atlas_uvs_and_allow_repeat_for_full_textures() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(4, 4, vec![255; 64])?)?;
    let sheet = renderer.create_sprite_sheet(image)?;
    let region = renderer.sprite_region(&sheet, SpriteRegionRect::new(1, 2, 2, 1)?)?;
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
        MeshSource::SpriteRegion(region),
        unit_quad_geometry()?,
    ))?;

    let primitives = renderer.render_primitives();
    assert_eq!(primitives.len(), 3);
    let RenderPrimitive::Mesh(image_mesh) = &primitives[0] else {
        panic!("expected image mesh");
    };
    assert_eq!(image_mesh.wrap, MeshWrap::REPEAT);
    assert_eq!(image_mesh.vertex(0).uv, vec2(-1.0, -0.5));
    let RenderPrimitive::Mesh(variant_mesh) = &primitives[1] else {
        panic!("expected palette-variant mesh");
    };
    assert_eq!(variant_mesh.vertex(3).uv, vec2(2.0, 1.5));
    let RenderTexture::Indexed { .. } = variant_mesh.texture else {
        panic!("expected indexed mesh texture");
    };
    let RenderPrimitive::Mesh(atlas_mesh) = &primitives[2] else {
        panic!("expected sprite-region mesh");
    };
    assert_eq!(atlas_mesh.vertex(0).uv, vec2(0.25, 0.5));
    assert_eq!(atlas_mesh.vertex(3).uv, vec2(0.75, 0.75));
    Ok(())
}

#[test]
fn mesh_mutation_updates_source_geometry_wrap_transform_color_and_order() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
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
            MeshVertex::new(vec2(0.0, 0.0), vec2(0.0, 0.0), Color::rgb(0.5, 1.0, 1.0)),
            MeshVertex::new(vec2(2.0, 0.0), vec2(1.0, 0.0), Color::WHITE),
            MeshVertex::new(vec2(0.0, 2.0), vec2(0.0, 1.0), Color::WHITE),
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
    assert_eq!(mesh.wrap, MeshWrap::REPEAT);
    assert_eq!(mesh.indices(), [0, 1, 2]);
    assert_eq!(mesh.vertex(0).position, vec2(3.0, 4.0));
    assert_eq!(mesh.vertex(1).position, vec2(7.0, 4.0));
    assert_eq!(mesh.vertex(0).color, Color::rgba(0.25, 0.25, 1.0, 0.5));
    let RenderTexture::Indexed { .. } = mesh.texture else {
        panic!("expected indexed mesh texture");
    };
    Ok(())
}

#[test]
fn color_transform_defaults_to_identity_for_sprite_mesh_and_text() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(2, 2, vec![255; 16])?)?;
    let font = renderer.create_ttf_font(kenney_ttf())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let sprite = renderer.create_sprite(SpriteSource::Image(image), SpriteInit::new(layer))?;
    let mesh = renderer.create_mesh(MeshInit::new(
        layer,
        MeshSource::Image(image),
        unit_quad_geometry()?,
    ))?;
    let text = renderer.create_text(TextInit::new(font, layer).text("A").font_size_px(24))?;

    let primitives = renderer.render_primitives();

    assert!(primitives.iter().any(|primitive| matches!(
        primitive,
        RenderPrimitive::Quad(quad)
            if quad.item == sprite && quad.color_transform == ColorTransform::identity()
    )));
    assert!(primitives.iter().any(|primitive| matches!(
        primitive,
        RenderPrimitive::Mesh(rendered)
            if rendered.item == mesh
                && rendered
                    .vertices()
                    .all(|vertex| vertex.color_transform == ColorTransform::identity())
    )));
    assert!(primitives.iter().any(|primitive| matches!(
        primitive,
        RenderPrimitive::Quad(quad)
            if quad.item == text && quad.color_transform == ColorTransform::identity()
    )));
    Ok(())
}

#[test]
fn color_transform_init_and_mutation_reach_extracted_primitives_without_reordering() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(2, 2, vec![255; 16])?)?;
    let font = renderer.create_ttf_font(kenney_ttf())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let sprite_transform = ColorTransform::flash(Color::rgb(0.4, 0.2, 0.1));
    let mesh_transform = ColorTransform::grayscale(0.5);
    let text_transform = ColorTransform::inverted();
    let updated_transform = ColorTransform::flash(Color::rgba(0.7, 0.1, 0.0, 0.25))
        .desaturate(0.8)
        .with_invert();
    let sprite = renderer.create_sprite(
        SpriteSource::Image(image),
        SpriteInit::new(layer)
            .z(0)
            .color_transform(sprite_transform),
    )?;
    let mesh = renderer.create_mesh(
        MeshInit::new(layer, MeshSource::Image(image), unit_quad_geometry()?)
            .z(-1)
            .color_transform(mesh_transform),
    )?;
    let text = renderer.create_text(
        TextInit::new(font, layer)
            .text("A")
            .font_size_px(24)
            .z(1)
            .color_transform(text_transform),
    )?;

    let primitives = renderer.render_primitives();
    let original_order = primitives
        .iter()
        .map(|primitive| match primitive {
            RenderPrimitive::Quad(quad) => quad.item,
            RenderPrimitive::Mesh(rendered) => rendered.item,
        })
        .collect::<Vec<_>>();
    assert!(matches!(
        &primitives[0],
        RenderPrimitive::Mesh(rendered)
            if rendered.item == mesh
                && rendered
                    .vertices()
                    .all(|vertex| vertex.color_transform == mesh_transform)
    ));
    assert!(matches!(
        &primitives[1],
        RenderPrimitive::Quad(quad)
            if quad.item == sprite && quad.color_transform == sprite_transform
    ));
    assert!(primitives.iter().skip(2).any(|primitive| matches!(
        primitive,
        RenderPrimitive::Quad(quad)
            if quad.item == text && quad.color_transform == text_transform
    )));

    renderer.update_sprite(
        sprite,
        SpriteMutation::new().color_transform(updated_transform),
    )?;
    renderer.update_mesh(mesh, MeshMutation::new().color_transform(updated_transform))?;
    renderer.update_text(text, TextMutation::new().color_transform(updated_transform))?;

    let primitives = renderer.render_primitives();
    let updated_order = primitives
        .iter()
        .map(|primitive| match primitive {
            RenderPrimitive::Quad(quad) => quad.item,
            RenderPrimitive::Mesh(rendered) => rendered.item,
        })
        .collect::<Vec<_>>();

    assert_eq!(updated_order, original_order);
    assert!(primitives.iter().any(|primitive| matches!(
        primitive,
        RenderPrimitive::Quad(quad) if quad.item == sprite && quad.color_transform == updated_transform
    )));
    assert!(primitives.iter().any(|primitive| matches!(
        primitive,
        RenderPrimitive::Mesh(rendered)
            if rendered.item == mesh
                && rendered
                    .vertices()
                    .all(|vertex| vertex.color_transform == updated_transform)
    )));
    assert!(primitives.iter().any(|primitive| matches!(
        primitive,
        RenderPrimitive::Quad(quad) if quad.item == text && quad.color_transform == updated_transform
    )));
    Ok(())
}

#[test]
fn meshes_render_in_layer_z_insertion_order_with_sprites_and_text() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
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
    let mut renderer = test_renderer(RendererConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(2, 2, vec![255; 16])?)?;
    let sheet = renderer.create_sprite_sheet(image)?;
    let region = renderer.sprite_region(&sheet, SpriteRegionRect::new(0, 0, 1, 1)?)?;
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
        MeshSource::SpriteRegion(region),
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
        matches!(&primitives[0], RenderPrimitive::Mesh(mesh) if matches!(mesh.texture, RenderTexture::Indexed { .. }))
    );

    renderer.unload_indexed_image(indexed)?;
    assert!(renderer.render_primitives().is_empty());
    Ok(())
}

#[test]
fn text_glyphs_share_final_page_snapshot_across_items() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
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
fn glyph_atlas_ids_do_not_alias_across_renderers() -> Result<()> {
    fn first_glyph_page_id(renderer: &mut Renderer) -> Result<u64> {
        let font = renderer.create_ttf_font(kenney_ttf())?;
        let layer = renderer.create_layer(LayerConfig::default())?;
        renderer.create_text(TextInit::new(font, layer).text("A").font_size_px(24))?;
        let quads = renderer.render_quads();
        let RenderTexture::GlyphAtlas { page, .. } = &quads[0].texture else {
            panic!("text should render from a glyph atlas page");
        };
        Ok(page.id)
    }

    let mut first = test_renderer(RendererConfig::default())?;
    let mut second = test_renderer(RendererConfig::default())?;
    assert_ne!(
        first_glyph_page_id(&mut first)?,
        first_glyph_page_id(&mut second)?
    );
    Ok(())
}

#[test]
fn sprite_source_mutates_between_sprite_regions() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(32, 16, vec![255; 32 * 16 * 4])?)?;
    let sheet = renderer.create_sprite_sheet(image)?;
    let first = renderer.sprite_region(&sheet, SpriteRegionRect::new(0, 0, 16, 16)?)?;
    let second = renderer.sprite_region(&sheet, SpriteRegionRect::new(16, 0, 16, 16)?)?;
    let item = renderer.create_sprite(SpriteSource::SpriteRegion(first), SpriteInit::new(layer))?;

    renderer.update_sprite(
        item,
        SpriteMutation::new().source(SpriteSource::SpriteRegion(second)),
    )?;

    let sprites = renderer.render_sprites();
    assert_eq!(sprites.len(), 1);
    assert_eq!(
        sprites[0].source_rect,
        SpriteRegionRect::new(16, 0, 16, 16)?
    );
    Ok(())
}

#[test]
fn sprites_render_in_layer_z_insertion_order() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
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
    let mut renderer = test_renderer(RendererConfig {
        viewport: ViewportConfig {
            size: uvec2(320, 240),
            ..ViewportConfig::default()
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
fn local_transforms_apply_after_the_origin_and_before_scale_and_position() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    let image = renderer.create_image(ImageData::rgba8(10, 20, vec![255; 10 * 20 * 4])?)?;
    // A shadow leaning right: each pixel above the origin moves by half its
    // height, then the sprite is squashed to a third and placed.
    let item = renderer.create_sprite(
        SpriteSource::Image(image),
        SpriteInit::new(layer)
            .position(vec2(100.0, 50.0))
            .scale(vec2(1.0, 1.0 / 3.0))
            .origin(vec2(5.0, 20.0))
            .local_transform(Transform2D::skew(vec2(-0.5, 0.0))),
    )?;
    let quads = renderer.render_quads();
    // Top-left (0, 0) is 20 above the origin: skewed 10 right, at y = -20/3.
    assert_eq!(quads[0].positions[0], vec2(105.0, 50.0 - 20.0 / 3.0));
    // Bottom-left (0, 20) sits on the origin's row and does not skew.
    assert_eq!(quads[0].positions[2], vec2(95.0, 50.0));

    renderer.update_sprite(
        item,
        SpriteMutation::new().local_transform(Transform2D::identity()),
    )?;
    assert_eq!(
        renderer.render_quads()[0].positions[0],
        vec2(95.0, 50.0 - 20.0 / 3.0)
    );

    let mesh = renderer.create_mesh(
        MeshInit::new(layer, MeshSource::Image(image), unit_quad_geometry()?)
            .position(vec2(10.0, 20.0))
            .local_transform(Transform2D::skew(vec2(1.0, 0.0))),
    )?;
    let primitives = renderer.render_primitives();
    let mesh_primitive = primitives
        .iter()
        .find_map(|primitive| match primitive {
            RenderPrimitive::Mesh(extracted) if extracted.item == mesh => Some(extracted),
            _ => None,
        })
        .expect("mesh primitive");
    // The unit quad's (1, 1) corner skews to (2, 1).
    assert_eq!(mesh_primitive.vertex(3).position, vec2(12.0, 21.0));
    Ok(())
}

#[test]
fn sprite_builders_and_flip_state_are_extracted() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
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
fn stale_layer_color_returns_stale_handle() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
    let layer = renderer.create_layer(LayerConfig::default())?;
    renderer.destroy_layer(layer)?;
    let error = renderer
        .set_layer_color(layer, LayerColor::identity())
        .unwrap_err();
    assert!(error.is::<StaleHandle>());
    Ok(())
}

#[test]
fn stale_layer_transform_returns_stale_handle() -> Result<()> {
    let mut renderer = test_renderer(RendererConfig::default())?;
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
    let mut renderer = test_renderer(RendererConfig::default())?;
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
    let mut audio = test_audio(AudioConfig::default())?;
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
    let mut renderer = test_renderer(RendererConfig::default())?;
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
