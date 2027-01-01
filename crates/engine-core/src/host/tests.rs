//! Executable host-composition and between-frame installation recipe.
//!
//! This no-device fixture follows guide Appendix B with a recording audio
//! backend and injected completed I/O. Rendering and platform scheduling remain
//! host-owned; this checks that the public host seam settles loaded resources
//! before calling the same Game implementation.

use std::{cell::Cell, rc::Rc, time::Duration};

use super::*;
use crate::*;

struct Backend {
    installed: Rc<Cell<u32>>,
    started: Rc<Cell<u32>>,
}

impl AudioBackend for Backend {
    fn playback_start_gate(&self) -> BackendStartGate {
        BackendStartGate::Open
    }
    fn install_sound(&mut self, id: u64, _: &SoundPayload) -> Result<BackendInstall> {
        self.installed.set(self.installed.get() + 1);
        Ok(BackendInstall::Ready(BackendSoundId::new(id)))
    }
    fn play(&mut self, _: BackendSoundId, _: &PlayParams) -> Result<BackendPlay> {
        self.started.set(self.started.get() + 1);
        Ok(BackendPlay::Started(BackendPlaybackId::new(1)))
    }
    fn pause(&mut self, _: BackendPlaybackId) -> Result<()> {
        Ok(())
    }
    fn resume(&mut self, _: BackendPlaybackId, _: &PlayParams) -> Result<BackendResume> {
        Ok(BackendResume::Resumed)
    }
}

struct RecipeGame {
    image: Image,
    sound: Sound,
}
impl Game for RecipeGame {
    fn config() -> GameConfig {
        GameConfig {
            projection: Projection::Stretch,
            ..GameConfig::default()
        }
    }
    fn new(ctx: &mut FrameContext<'_>) -> Result<Self> {
        let image = ctx.assets.load_image("sprite.png");
        let sound = ctx.assets.load_audio("sound.wav");
        ctx.audio.play(sound, PlayParams::default())?;
        Ok(Self { image, sound })
    }
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> Result<()> {
        assert_eq!(
            ctx.renderer.viewport().projection,
            Self::config().projection
        );
        assert_eq!(
            ctx.renderer.image_status(self.image)?,
            ResourceStatus::Ready
        );
        assert_eq!(ctx.audio.sound_status(self.sound)?, ResourceStatus::Ready);
        Ok(())
    }
}

#[test]
fn host_recipe_installs_completed_assets_before_game_frame() -> Result<()> {
    let config = RecipeGame::config();
    let input_config = config.input.validate()?;
    let input = SampledInputs::empty_for_host_config(&input_config);
    let mut input_bindings = crate::InputBindings::for_host_config(&input_config);
    let mut runtime = RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let mut renderer = runtime.take_renderer(RendererConfig {
        viewport: ViewportConfig {
            size: config.internal_resolution,
            projection: config.projection,
        },
        ..RendererConfig::default()
    })?;
    let installed = Rc::new(Cell::new(0));
    let started = Rc::new(Cell::new(0));
    let mut audio = runtime.take_audio_with_backend(
        config.audio,
        Box::new(Backend {
            installed: installed.clone(),
            started: started.clone(),
        }),
    )?;
    let channels = assets.load_channels().expect("one-shot channels");
    let mut effects = Vec::new();
    let mut adapter = GameAdapter::<RecipeGame>::new(&mut FrameContext {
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
    })?;
    for request in channels.requests.try_iter() {
        let asset = match request.kind {
            AssetKind::Image => LoadedAsset::Image(ImageData::rgba8(1, 1, vec![255; 4])?),
            AssetKind::Sound => {
                LoadedAsset::Sound(SoundData::pcm(DecodedPcm::new(8000, 1, vec![0; 8])?))
            }
            _ => unreachable!(),
        };
        channels.completions.send(CompletedLoad {
            id: request.id,
            result: Ok(asset),
        })?;
    }
    assets.prepare()?;
    assert_eq!(
        installed.get(),
        0,
        "settling alone cannot install backend assets"
    );
    assets.prepare_renderer(&mut renderer)?;
    assets.prepare_audio(&mut audio)?;
    renderer.prepare()?;
    audio.prepare()?;
    assert_eq!(installed.get(), 1);
    assert_eq!(started.get(), 1, "queued sound starts after installation");
    adapter.frame(&mut FrameContext {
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
    })?;
    Ok(())
}
