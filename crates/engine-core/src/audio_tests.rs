//! Focused audio playback API and backend-seam behavior tests.
//!
//! These tests stay near the crate root so they can exercise the public audio
//! surface while using a small spy backend for play-on-loading and parameter
//! update contracts.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::*;

#[derive(Default)]
struct SpyAudioState {
    play_params: Vec<PlayParams>,
    set_params: Vec<PlayParams>,
    fail_next_play: Cell<bool>,
}

#[derive(Clone, Default)]
struct SpyAudioBackend {
    state: Rc<RefCell<SpyAudioState>>,
    next_playback_id: u64,
}

impl SpyAudioBackend {
    fn new() -> (Self, Rc<RefCell<SpyAudioState>>) {
        let backend = Self::default();
        let state = Rc::clone(&backend.state);
        (backend, state)
    }
}

impl AudioBackend for SpyAudioBackend {
    fn install_sound(&mut self, sound_id: u64, _payload: &SoundPayload) -> Result<BackendInstall> {
        Ok(BackendInstall::Ready(BackendSoundId::new(sound_id)))
    }

    fn play(&mut self, _sound: BackendSoundId, params: &PlayParams) -> Result<BackendPlay> {
        self.state.borrow_mut().play_params.push(*params);
        if self.state.borrow().fail_next_play.replace(false) {
            anyhow::bail!("spy backend rejected playback");
        }
        self.next_playback_id += 1;
        Ok(BackendPlay::Started(BackendPlaybackId::new(
            self.next_playback_id,
        )))
    }

    fn set_params(&mut self, _playback: BackendPlaybackId, params: &PlayParams) -> Result<()> {
        self.state.borrow_mut().set_params.push(*params);
        Ok(())
    }
}

#[test]
fn loop_region_seconds_validates_and_reports_seconds() -> Result<()> {
    fn assert_copy<T: Copy>() {}

    let region = LoopRegion::seconds(4.2..38.6)?;
    assert_copy::<LoopRegion>();
    assert_eq!(region.start_seconds(), 4.2);
    assert_eq!(region.end_seconds(), 38.6);
    assert!((region.duration_seconds() - 34.4).abs() < 0.001);
    assert!(LoopRegion::seconds(-0.1..1.0).is_err());
    assert!(LoopRegion::seconds(f32::NAN..1.0).is_err());
    assert!(LoopRegion::seconds(0.0..f32::INFINITY).is_err());
    assert!(LoopRegion::seconds(1.0..1.0).is_err());
    assert!(LoopRegion::seconds(2.0..1.0).is_err());
    Ok(())
}

#[test]
fn play_params_loop_builders_use_last_call_wins_precedence() -> Result<()> {
    fn assert_copy<T: Copy>() {}

    let region = LoopRegion::seconds(0.2..0.8)?;
    assert_copy::<PlayParams>();
    assert!(!std::mem::needs_drop::<PlayParams>());

    let default = PlayParams::default();
    assert!(!default.looping);
    assert_eq!(default.loop_region, None);

    let looped = PlayParams::default().looped();
    assert!(looped.looping);
    assert_eq!(looped.loop_region, None);

    let regional = PlayParams::default().loop_region(region);
    assert!(regional.looping);
    assert_eq!(regional.loop_region, Some(region));

    let whole_clip_wins = PlayParams::default().loop_region(region).looped();
    assert!(whole_clip_wins.looping);
    assert_eq!(whole_clip_wins.loop_region, None);

    let one_shot_wins = PlayParams::default().loop_region(region).one_shot();
    assert!(!one_shot_wins.looping);
    assert_eq!(one_shot_wins.loop_region, None);

    let region_wins = PlayParams::default().one_shot().loop_region(region);
    assert!(region_wins.looping);
    assert_eq!(region_wins.loop_region, Some(region));
    Ok(())
}

#[test]
fn queued_playback_captures_loop_region_before_set_params() -> Result<()> {
    let mut assets = Assets::new();
    let channels = assets.load_channels().expect("channels");
    let sound = assets.load_audio("intro-loop.ogg");
    let request = channels.requests.recv().expect("request");
    let (backend, state) = SpyAudioBackend::new();
    let mut audio = Audio::with_backend(AudioConfig::default(), Box::new(backend))?;
    let original = LoopRegion::seconds(0.1..0.4)?;
    let replacement = LoopRegion::seconds(0.2..0.5)?;
    let handle = audio.play(sound, PlayParams::default().loop_region(original))?;

    audio.set_params(
        handle,
        PlayParams::default().volume(0.5).loop_region(replacement),
    )?;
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

    let state = state.borrow();
    assert_eq!(state.play_params.len(), 1);
    assert_eq!(state.play_params[0].loop_region, Some(original));
    assert!(state.play_params[0].looping);
    assert_eq!(state.play_params[0].volume, 0.5);
    Ok(())
}

#[test]
fn active_loop_region_survives_volume_only_set_params() -> Result<()> {
    let (backend, state) = SpyAudioBackend::new();
    let mut audio = Audio::with_backend(AudioConfig::default(), Box::new(backend))?;
    let sound = audio.create_sound(SoundPayload::Pcm(DecodedPcm::new(48_000, 1, vec![0; 16])?))?;
    let region = LoopRegion::seconds(0.0..0.25)?;
    let handle = audio.play(sound, PlayParams::default().loop_region(region))?;

    audio.set_params(handle, PlayParams::default().volume(0.25))?;

    let state = state.borrow();
    assert_eq!(state.play_params[0].loop_region, Some(region));
    assert_eq!(state.set_params.len(), 1);
    assert_eq!(state.set_params[0].loop_region, Some(region));
    assert!(state.set_params[0].looping);
    assert_eq!(state.set_params[0].volume, 0.25);
    Ok(())
}

#[test]
fn voices_without_loop_regions_keep_whole_clip_loop_toggles() -> Result<()> {
    let (backend, state) = SpyAudioBackend::new();
    let mut audio = Audio::with_backend(AudioConfig::default(), Box::new(backend))?;
    let sound = audio.create_sound(SoundPayload::Pcm(DecodedPcm::new(48_000, 1, vec![0; 16])?))?;
    let handle = audio.play(sound, PlayParams::default())?;
    let ignored_region = LoopRegion::seconds(0.0..0.25)?;

    audio.set_params(handle, PlayParams::default().loop_region(ignored_region))?;
    audio.set_params(handle, PlayParams::default().looped())?;
    audio.set_params(handle, PlayParams::default().one_shot())?;

    let state = state.borrow();
    assert_eq!(state.set_params.len(), 3);
    assert_eq!(state.set_params[0].loop_region, None);
    assert!(!state.set_params[0].looping);
    assert_eq!(state.set_params[1].loop_region, None);
    assert!(state.set_params[1].looping);
    assert_eq!(state.set_params[2].loop_region, None);
    assert!(!state.set_params[2].looping);
    Ok(())
}

#[test]
fn queued_backend_start_failure_is_reported_once() -> Result<()> {
    let mut assets = Assets::new();
    let channels = assets.load_channels().expect("channels");
    let sound = assets.load_audio("too-short.ogg");
    let request = channels.requests.recv().expect("request");
    let (backend, state) = SpyAudioBackend::new();
    state.borrow().fail_next_play.set(true);
    let mut audio = Audio::with_backend(AudioConfig::default(), Box::new(backend))?;
    audio.play(sound, PlayParams::default().looped())?;

    channels.completions.send(CompletedLoad {
        id: request.id,
        result: Ok(LoadedAsset::Sound(SoundData::encoded(
            vec![1, 2, 3],
            "audio/ogg",
        )?)),
    })?;
    assets.prepare()?;
    assets.prepare_audio(&mut audio)?;

    let error = audio
        .prepare()
        .expect_err("backend start failure should surface");
    assert!(error.to_string().contains("spy backend rejected playback"));
    audio.prepare()?;

    let state = state.borrow();
    assert_eq!(state.play_params.len(), 1);
    Ok(())
}
