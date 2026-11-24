//! Focused audio playback API and backend-seam behavior tests.
//!
//! These tests stay near the crate root so they can exercise the public audio
//! surface while using a small spy backend for play-on-loading and parameter
//! update contracts.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

mod controls;
mod pcm_stream;

use super::*;
use crate::allocation_counter::count_allocations;
use crate::audio::MAX_START_ATTEMPTS_PER_PREPARE;

struct SpyAudioState {
    play_params: Vec<PlayParams>,
    set_params: Vec<PlayParams>,
    pause_ids: Vec<BackendPlaybackId>,
    resume_ids: Vec<BackendPlaybackId>,
    resume_params: Vec<PlayParams>,
    stop_ids: Vec<BackendPlaybackId>,
    playback_events: Vec<(BackendPlaybackId, BackendPlaybackEvent)>,
    defer_play: Cell<bool>,
    fail_next_install: Cell<bool>,
    fail_next_play: Cell<bool>,
    fail_next_pause: Cell<bool>,
    fail_next_set_params: Cell<bool>,
    fail_next_resume: Cell<bool>,
    resume_result: Cell<BackendResume>,
    start_gate: Cell<BackendStartGate>,
    unlocked: Cell<bool>,
    /// When set, installs of encoded payloads larger than this many bytes
    /// are deferred.
    install_room: Cell<Option<usize>>,
}

impl Default for SpyAudioState {
    fn default() -> Self {
        Self {
            play_params: Vec::new(),
            set_params: Vec::new(),
            pause_ids: Vec::new(),
            resume_ids: Vec::new(),
            resume_params: Vec::new(),
            stop_ids: Vec::new(),
            playback_events: Vec::new(),
            defer_play: Cell::new(false),
            fail_next_install: Cell::new(false),
            fail_next_play: Cell::new(false),
            fail_next_pause: Cell::new(false),
            fail_next_set_params: Cell::new(false),
            fail_next_resume: Cell::new(false),
            resume_result: Cell::new(BackendResume::Resumed),
            start_gate: Cell::new(BackendStartGate::Open),
            unlocked: Cell::new(true),
            install_room: Cell::new(None),
        }
    }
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
    fn playback_start_gate(&self) -> BackendStartGate {
        self.state.borrow().start_gate.get()
    }

    fn is_unlocked(&self) -> bool {
        self.state.borrow().unlocked.get()
    }

    fn install_sound(&mut self, sound_id: u64, payload: &SoundPayload) -> Result<BackendInstall> {
        if self.state.borrow().fail_next_install.replace(false) {
            anyhow::bail!("spy backend rejected installation");
        }
        if let (Some(room), SoundPayload::Encoded { bytes, .. }) =
            (self.state.borrow().install_room.get(), payload)
        {
            if bytes.len() > room {
                return Ok(BackendInstall::Deferred);
            }
        }
        Ok(BackendInstall::Ready(BackendSoundId::new(sound_id)))
    }

    fn play(&mut self, _sound: BackendSoundId, params: &PlayParams) -> Result<BackendPlay> {
        self.state.borrow_mut().play_params.push(*params);
        if self.state.borrow().fail_next_play.replace(false) {
            anyhow::bail!("spy backend rejected playback");
        }
        if self.state.borrow().defer_play.get() {
            return Ok(BackendPlay::Deferred(BackendPlayDeferredReason::Capacity {
                resource: "test streamed decoder workers",
                limit: 16,
            }));
        }
        self.next_playback_id += 1;
        Ok(BackendPlay::Started(BackendPlaybackId::new(
            self.next_playback_id,
        )))
    }

    fn stop(&mut self, playback: BackendPlaybackId) {
        self.state.borrow_mut().stop_ids.push(playback);
    }

    fn set_params(&mut self, _playback: BackendPlaybackId, params: &PlayParams) -> Result<()> {
        if self.state.borrow().fail_next_set_params.replace(false) {
            anyhow::bail!("spy backend rejected parameter update");
        }
        self.state.borrow_mut().set_params.push(*params);
        Ok(())
    }

    fn pause(&mut self, playback: BackendPlaybackId) -> Result<()> {
        self.state.borrow_mut().pause_ids.push(playback);
        if self.state.borrow().fail_next_pause.replace(false) {
            anyhow::bail!("spy backend rejected pause");
        }
        Ok(())
    }

    fn resume(
        &mut self,
        playback: BackendPlaybackId,
        params: &PlayParams,
    ) -> Result<BackendResume> {
        self.state.borrow_mut().resume_ids.push(playback);
        self.state.borrow_mut().resume_params.push(*params);
        if self.state.borrow().fail_next_resume.replace(false) {
            anyhow::bail!("spy backend rejected resume");
        }
        Ok(self.state.borrow().resume_result.get())
    }

    fn poll_playback_events(&mut self) -> Vec<(BackendPlaybackId, BackendPlaybackEvent)> {
        self.state.borrow_mut().playback_events.drain(..).collect()
    }
}

#[test]
fn deferred_ready_playback_returns_game_facing_error_directly() -> Result<()> {
    let (backend, state) = SpyAudioBackend::new();
    state.borrow().defer_play.set(true);
    let mut audio = test_audio_with_backend(AudioConfig::default(), Box::new(backend))?;
    let sound = audio.create_sound(SoundPayload::Pcm(DecodedPcm::new(48_000, 1, vec![0; 16])?))?;

    let error = audio
        .play(sound, PlayParams::default())
        .expect_err("a ready playback should return deferred capacity as a direct error");

    let message = error.to_string();
    assert!(message.contains("all 16 test streamed decoder workers"));
    assert!(message.contains("stop an existing playback that uses this resource"));
    assert!(message.contains("call Audio::play again"));
    assert_eq!(audio.playback_count(), 0);
    assert_eq!(state.borrow().play_params.len(), 1);
    Ok(())
}

#[test]
fn create_sound_immediate_failure_rolls_back_each_reservation() -> Result<()> {
    let (backend, state) = SpyAudioBackend::new();
    let mut audio = test_audio_with_backend(AudioConfig::default(), Box::new(backend))?;
    let payload = || SoundPayload::Pcm(DecodedPcm::new(48_000, 1, vec![0; 16]).unwrap());
    let surviving_sound = audio.create_sound(payload())?;
    for _ in 0..64 {
        state.borrow().fail_next_install.set(true);
        let error = audio
            .create_sound(payload())
            .expect_err("install should fail immediately");
        assert_eq!(error.to_string(), "spy backend rejected installation");
        assert_eq!(audio.owner().with_store(|stores| stores.sound_count()), 1);
        assert_eq!(audio.sound_status(surviving_sound)?, ResourceStatus::Ready);
    }
    let replacement = audio.create_sound(payload())?;
    assert_eq!(audio.sound_status(replacement)?, ResourceStatus::Ready);
    assert_eq!(audio.owner().with_store(|stores| stores.sound_count()), 2);
    audio.unload_sound(replacement)?;
    assert_eq!(audio.owner().with_store(|stores| stores.sound_count()), 1);
    Ok(())
}

#[test]
fn set_params_rejects_stale_or_foreign_group_without_mutation() -> Result<()> {
    let (backend, state) = SpyAudioBackend::new();
    let mut audio = test_audio_with_backend(AudioConfig::default(), Box::new(backend))?;
    let sound = audio.create_sound(SoundPayload::Pcm(DecodedPcm::new(48_000, 1, vec![0; 16])?))?;
    let original_group = audio.create_group()?;
    let stale_group = audio.create_group()?;
    audio.destroy_group(stale_group)?;
    let mut foreign_audio = test_audio(AudioConfig::default())?;
    let foreign_group = foreign_audio.create_group()?;
    let handle = audio.play(
        sound,
        PlayParams::default().group(original_group).volume(0.5),
    )?;

    for invalid_group in [stale_group, foreign_group] {
        let error = audio
            .set_params(
                handle,
                PlayParams::default().group(invalid_group).volume(0.9),
            )
            .expect_err("live playback must reject invalid groups before mutation");
        assert_eq!(
            error.downcast_ref::<StaleHandle>().unwrap().kind,
            HandleKind::AudioGroup
        );
        assert!(state.borrow().set_params.is_empty());
    }
    audio.pause(handle)?;
    audio.resume(handle)?;
    assert_eq!(state.borrow().resume_params[0].volume, 0.5);
    assert_eq!(state.borrow().resume_params[0].group, Some(original_group));
    // The rejected update must preserve membership in the original group.
    audio.destroy_group(original_group)?;
    assert_eq!(state.borrow().stop_ids.len(), 1);
    assert_eq!(audio.playback_count(), 0);
    // Finished updates remain no-ops even with a stale group.
    audio.set_params(handle, PlayParams::default().group(stale_group))?;
    assert!(state.borrow().set_params.is_empty());
    Ok(())
}

#[test]
fn deferred_loading_playback_stays_queued_and_retries_without_prepare_failure_or_allocation(
) -> Result<()> {
    let mut runtime = host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let channels = assets.load_channels().expect("channels");
    let sound = assets.load_audio("deferred-stream.mp3");
    let request = channels.requests.recv().expect("request");
    let (backend, state) = SpyAudioBackend::new();
    state.borrow().defer_play.set(true);
    state.borrow_mut().play_params.reserve(4);
    let mut audio = runtime.take_audio_with_backend(AudioConfig::default(), Box::new(backend))?;
    let handle = audio.play(sound, PlayParams::default().looped())?;

    channels.completions.send(CompletedLoad {
        id: request.id,
        result: Ok(LoadedAsset::Sound(SoundData::encoded(
            vec![1, 2, 3],
            "audio/mpeg",
        )?)),
    })?;
    assets.prepare()?;
    assets.prepare_audio(&mut audio)?;

    audio.prepare()?;
    assert_eq!(audio.playback_count(), 1);
    assert_eq!(state.borrow().play_params.len(), 1);

    let mut retry_result = Ok(());
    let allocations = count_allocations(|| {
        retry_result = audio.prepare();
    });
    retry_result?;
    assert_eq!(allocations, 0);
    assert_eq!(state.borrow().play_params.len(), 2);

    state.borrow().defer_play.set(false);
    audio.prepare()?;
    audio.pause(handle)?;
    assert_eq!(state.borrow().play_params.len(), 3);
    assert_eq!(state.borrow().pause_ids.len(), 1);
    Ok(())
}

#[test]
fn deferred_prepare_start_attempts_are_bounded() -> Result<()> {
    let mut runtime = host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let channels = assets.load_channels().expect("channels");
    let sound = assets.load_audio("many-deferred-streams.mp3");
    let request = channels.requests.recv().expect("request");
    let (backend, state) = SpyAudioBackend::new();
    state.borrow().defer_play.set(true);
    let mut audio = runtime.take_audio_with_backend(AudioConfig::default(), Box::new(backend))?;
    for _ in 0..MAX_START_ATTEMPTS_PER_PREPARE + 1 {
        audio.play(sound, PlayParams::default())?;
    }

    channels.completions.send(CompletedLoad {
        id: request.id,
        result: Ok(LoadedAsset::Sound(SoundData::encoded(
            vec![1, 2, 3],
            "audio/mpeg",
        )?)),
    })?;
    assets.prepare()?;
    assets.prepare_audio(&mut audio)?;
    audio.prepare()?;

    assert_eq!(
        state.borrow().play_params.len(),
        MAX_START_ATTEMPTS_PER_PREPARE
    );
    assert_eq!(audio.playback_count(), MAX_START_ATTEMPTS_PER_PREPARE + 1);
    Ok(())
}

#[test]
fn loop_region_seconds_validates_and_converts_to_frames() -> Result<()> {
    fn assert_copy<T: Copy>() {}

    let region = LoopRegion::seconds(4.2..38.6)?;
    assert_copy::<LoopRegion>();
    assert_eq!(region.start_seconds(44_100), 4.2_f32 as f64);
    assert_eq!(region.end_seconds(44_100), Some(38.6_f32 as f64));
    assert_eq!(region.start_frame(44_100), 185_220);
    assert_eq!(region.end_frame(44_100), Some(1_702_260));
    assert_eq!(LoopRegion::seconds(1.5..)?.end_frame(8_000), None);
    assert_eq!(LoopRegion::seconds(..2.0)?.start_frame(8_000), 0);
    assert!(LoopRegion::seconds(-0.1..1.0).is_err());
    assert!(LoopRegion::seconds(f32::NAN..1.0).is_err());
    assert!(LoopRegion::seconds(0.0..f32::INFINITY).is_err());
    assert!(LoopRegion::seconds(f32::INFINITY..).is_err());
    assert!(LoopRegion::seconds(1.0..1.0).is_err());
    assert!(LoopRegion::seconds(2.0..1.0).is_err());
    Ok(())
}

#[test]
fn loop_region_frames_count_at_the_sound_rate_and_may_end_open() -> Result<()> {
    let region = LoopRegion::frames(100..400)?;
    assert_eq!(region.start_frame(8_000), 100);
    assert_eq!(region.start_frame(48_000), 100);
    assert_eq!(region.end_frame(48_000), Some(400));
    assert_eq!(region.start_seconds(8_000), 0.0125);
    assert_eq!(region.end_seconds(8_000), Some(0.05));
    assert_eq!(LoopRegion::frames(100..=399)?, region);
    assert_eq!(LoopRegion::frames(100..)?.end_frame(8_000), None);
    assert!(LoopRegion::frames(5..5).is_err());
    assert!(LoopRegion::frames(6..5).is_err());
    Ok(())
}

#[test]
fn loop_region_frame_range_resolves_the_open_end_and_checks_the_sound() -> Result<()> {
    assert_eq!(
        LoopRegion::frames(100..)?.frame_range(8_000, 1_000)?,
        100..1_000
    );
    assert_eq!(
        LoopRegion::frames(100..400)?.frame_range(8_000, 1_000)?,
        100..400
    );
    assert!(LoopRegion::frames(100..1_001)?
        .frame_range(8_000, 1_000)
        .is_err());
    assert!(LoopRegion::frames(1_000..)?
        .frame_range(8_000, 1_000)
        .is_err());
    // Seconds compare with the duration at f32 precision.
    let duration = (1_000.0_f64 / 44_100.0) as f32;
    assert_eq!(
        LoopRegion::seconds(0.0..duration)?.frame_range(44_100, 1_000)?,
        0..1_000
    );
    assert!(LoopRegion::seconds(0.0..duration + 0.001)?
        .frame_range(44_100, 1_000)
        .is_err());
    // Seconds that round to an empty frame range are rejected.
    assert!(LoopRegion::seconds(0.01..0.02)?
        .frame_range(10, 10)
        .is_err());
    Ok(())
}

#[test]
fn audio_config_rejects_zero_sample_rate_or_channels() {
    let mut runtime = host::RuntimeBuilder::new().expect("test runtime");
    let zero_sample_rate = runtime
        .take_audio(AudioConfig {
            sample_rate: 0,
            channels: 2,
        })
        .expect_err("zero sample rate should fail");
    assert!(zero_sample_rate.to_string().contains("sample rate"));

    let zero_channels = runtime
        .take_audio(AudioConfig {
            sample_rate: 48_000,
            channels: 0,
        })
        .expect_err("zero channel count should fail");
    assert!(zero_channels.to_string().contains("channel count"));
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
    let mut runtime = host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let channels = assets.load_channels().expect("channels");
    let sound = assets.load_audio("intro-loop.ogg");
    let request = channels.requests.recv().expect("request");
    let (backend, state) = SpyAudioBackend::new();
    let mut audio = runtime.take_audio_with_backend(AudioConfig::default(), Box::new(backend))?;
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
    let mut audio = test_audio_with_backend(AudioConfig::default(), Box::new(backend))?;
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
    let mut audio = test_audio_with_backend(AudioConfig::default(), Box::new(backend))?;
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
    let mut runtime = host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let channels = assets.load_channels().expect("channels");
    let sound = assets.load_audio("too-short.ogg");
    let request = channels.requests.recv().expect("request");
    let (backend, state) = SpyAudioBackend::new();
    state.borrow().fail_next_play.set(true);
    let mut audio = runtime.take_audio_with_backend(AudioConfig::default(), Box::new(backend))?;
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

#[test]
fn queued_backend_start_failure_preserves_other_candidates() -> Result<()> {
    let mut runtime = host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let channels = assets.load_channels().expect("channels");
    let sound = assets.load_audio("shared.ogg");
    let request = channels.requests.recv().expect("request");
    let (backend, state) = SpyAudioBackend::new();
    state.borrow().fail_next_play.set(true);
    let mut audio = runtime.take_audio_with_backend(AudioConfig::default(), Box::new(backend))?;
    audio.play(sound, PlayParams::default().volume(0.25))?;
    audio.play(sound, PlayParams::default().volume(0.75))?;

    channels.completions.send(CompletedLoad {
        id: request.id,
        result: Ok(LoadedAsset::Sound(SoundData::encoded(
            vec![1, 2, 3],
            "audio/ogg",
        )?)),
    })?;
    assets.prepare()?;
    assets.prepare_audio(&mut audio)?;

    let error = audio.prepare().expect_err("first candidate should fail");
    assert!(error.to_string().contains("spy backend rejected playback"));
    audio.prepare()?;

    let state = state.borrow();
    assert_eq!(state.play_params.len(), 2);
    assert_eq!(state.play_params[0].volume, 0.25);
    assert_eq!(state.play_params[1].volume, 0.75);
    Ok(())
}

#[test]
fn stopped_queued_playbacks_do_not_start_when_sound_becomes_ready() -> Result<()> {
    let mut runtime = host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let channels = assets.load_channels().expect("channels");
    let sound = assets.load_audio("shared.ogg");
    let request = channels.requests.recv().expect("request");
    let (backend, state) = SpyAudioBackend::new();
    let mut audio = runtime.take_audio_with_backend(AudioConfig::default(), Box::new(backend))?;
    let stopped = audio.play(sound, PlayParams::default().volume(0.25))?;
    audio.play(sound, PlayParams::default().volume(0.75))?;
    audio.stop(stopped);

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
    audio.prepare()?;

    let state = state.borrow();
    assert_eq!(state.play_params.len(), 1);
    assert_eq!(state.play_params[0].volume, 0.75);
    Ok(())
}

#[test]
fn failed_loading_sound_removes_waiting_playbacks() -> Result<()> {
    let mut runtime = host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let channels = assets.load_channels().expect("channels");
    let sound = assets.load_audio("missing.ogg");
    let request = channels.requests.recv().expect("request");
    let (backend, state) = SpyAudioBackend::new();
    let mut audio = runtime.take_audio_with_backend(AudioConfig::default(), Box::new(backend))?;

    audio.play(sound, PlayParams::default().volume(0.25))?;
    audio.play(sound, PlayParams::default().volume(0.75))?;
    assert_eq!(audio.playback_count(), 2);

    channels
        .completions
        .send(CompletedLoad::failed(&request, "missing"))?;
    assets.prepare()?;
    assets.prepare_audio(&mut audio)?;
    audio.prepare()?;

    assert_eq!(audio.playback_count(), 0);
    assert!(state.borrow().play_params.is_empty());
    Ok(())
}

#[test]
fn active_pause_resume_are_idempotent_backend_requests() -> Result<()> {
    let (backend, state) = SpyAudioBackend::new();
    let mut audio = test_audio_with_backend(AudioConfig::default(), Box::new(backend))?;
    let sound = audio.create_sound(SoundPayload::Pcm(DecodedPcm::new(48_000, 1, vec![0; 16])?))?;
    let handle = audio.play(sound, PlayParams::default().looped())?;

    audio.pause(handle)?;
    audio.pause(handle)?;
    audio.set_params(handle, PlayParams::default().volume(0.25).looped())?;
    audio.resume(handle)?;
    audio.resume(handle)?;
    audio.stop(handle);
    audio.resume(handle)?;

    let state = state.borrow();
    assert_eq!(state.play_params.len(), 1);
    assert_eq!(state.pause_ids.len(), 1);
    assert_eq!(state.resume_ids.len(), 1);
    assert_eq!(state.set_params.len(), 1);
    assert_eq!(state.set_params[0].volume, 0.25);
    assert_eq!(state.stop_ids.len(), 1);
    Ok(())
}

#[test]
fn failed_pause_and_resume_leave_lifecycle_retryable() -> Result<()> {
    let (backend, state) = SpyAudioBackend::new();
    let mut audio = test_audio_with_backend(AudioConfig::default(), Box::new(backend))?;
    let sound = audio.create_sound(SoundPayload::Pcm(DecodedPcm::new(48_000, 1, vec![0; 16])?))?;
    let handle = audio.play(sound, PlayParams::default())?;

    state.borrow().fail_next_pause.set(true);
    assert!(audio.pause(handle).is_err());
    audio.pause(handle)?;
    state.borrow().fail_next_resume.set(true);
    assert!(audio.resume(handle).is_err());
    audio.resume(handle)?;

    let state = state.borrow();
    assert_eq!(state.pause_ids.len(), 2);
    assert_eq!(state.resume_ids.len(), 2);
    Ok(())
}

#[test]
fn queued_pause_gates_start_until_resume_with_latest_params() -> Result<()> {
    let mut runtime = host::RuntimeBuilder::new()?;
    let mut assets = runtime.take_assets()?;
    let channels = assets.load_channels().expect("channels");
    let sound = assets.load_audio("bgm.ogg");
    let request = channels.requests.recv().expect("request");
    let (backend, state) = SpyAudioBackend::new();
    let mut audio = runtime.take_audio_with_backend(AudioConfig::default(), Box::new(backend))?;
    let handle = audio.play(sound, PlayParams::default().volume(0.5))?;

    audio.pause(handle)?;
    audio.resume(handle)?;
    audio.resume(handle)?;
    audio.pause(handle)?;
    audio.set_params(handle, PlayParams::default().volume(0.25).looped())?;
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
    assert_eq!(state.borrow().play_params.len(), 0);

    audio.resume(handle)?;
    let state = state.borrow();
    assert_eq!(state.play_params.len(), 1);
    assert_eq!(state.play_params[0].volume, 0.25);
    assert!(state.play_params[0].looping);
    Ok(())
}

#[test]
fn backend_start_gate_suppresses_submitted_playback_without_resume_revival() -> Result<()> {
    let (backend, state) = SpyAudioBackend::new();
    state.borrow().start_gate.set(BackendStartGate::Suppress);
    let mut audio = test_audio_with_backend(AudioConfig::default(), Box::new(backend))?;
    let sound = audio.create_sound(SoundPayload::Pcm(DecodedPcm::new(48_000, 1, vec![0; 16])?))?;
    let handle = audio.play(sound, PlayParams::default())?;

    state.borrow().start_gate.set(BackendStartGate::Open);
    audio.pause(handle)?;
    audio.resume(handle)?;
    audio.prepare()?;

    let state = state.borrow();
    assert_eq!(state.play_params.len(), 0);
    assert_eq!(state.pause_ids.len(), 0);
    assert_eq!(state.resume_ids.len(), 0);
    Ok(())
}

#[test]
fn pending_resume_events_resolve_without_scanning_or_duplicate_requests() -> Result<()> {
    let (backend, state) = SpyAudioBackend::new();
    state.borrow().resume_result.set(BackendResume::Pending);
    let mut audio = test_audio_with_backend(AudioConfig::default(), Box::new(backend))?;
    let sound = audio.create_sound(SoundPayload::Pcm(DecodedPcm::new(48_000, 1, vec![0; 16])?))?;
    let handle = audio.play(sound, PlayParams::default())?;

    audio.pause(handle)?;
    audio.resume(handle)?;
    audio.resume(handle)?;
    let backend_playback = state.borrow().resume_ids[0];
    state
        .borrow_mut()
        .playback_events
        .push((backend_playback, BackendPlaybackEvent::ResumeCompleted));
    audio.prepare()?;
    audio.resume(handle)?;

    let state = state.borrow();
    assert_eq!(state.resume_ids.len(), 1);
    Ok(())
}

#[test]
fn public_pcm_literals_are_validated_before_backend_install() -> Result<()> {
    let (backend, state) = SpyAudioBackend::new();
    let mut runtime = crate::host::RuntimeBuilder::new()?;
    let mut audio = runtime.take_audio_with_backend(AudioConfig::default(), Box::new(backend))?;
    for pcm in [
        DecodedPcm {
            sample_rate: 0,
            channels: 1,
            samples: vec![1],
        },
        DecodedPcm {
            sample_rate: 48000,
            channels: 0,
            samples: vec![1],
        },
        DecodedPcm {
            sample_rate: 48000,
            channels: 2,
            samples: vec![1],
        },
    ] {
        // A failing backend would consume this flag if the invalid payload reached it.
        state.borrow().fail_next_install.set(true);
        assert!(audio.create_sound(SoundPayload::Pcm(pcm)).is_err());
        assert!(state.borrow().fail_next_install.get());
    }
    let mut assets = runtime.take_assets()?;
    let pending = assets.load_audio("invalid-pcm.wav");
    assert!(audio
        .install_sound(
            pending,
            SoundData::pcm(DecodedPcm {
                sample_rate: 48000,
                channels: 0,
                samples: vec![1],
            })
        )
        .is_err());
    assert!(state.borrow().fail_next_install.get());
    assert_eq!(audio.sound_status(pending)?, ResourceStatus::Loading);
    state.borrow().fail_next_install.set(false);
    let sound = audio.create_sound(SoundPayload::Pcm(DecodedPcm::new(48000, 1, vec![1])?))?;
    assert_eq!(audio.sound_status(sound)?, ResourceStatus::Ready);
    Ok(())
}

#[test]
fn backend_parameter_rejection_preserves_group_and_resume_parameters() -> Result<()> {
    for initially_paused in [false, true] {
        let (backend, state) = SpyAudioBackend::new();
        let mut audio = test_audio_with_backend(AudioConfig::default(), Box::new(backend))?;
        let sound =
            audio.create_sound(SoundPayload::Pcm(DecodedPcm::new(48_000, 1, vec![0; 16])?))?;
        let original_group = audio.create_group()?;
        let rejected_group = audio.create_group()?;
        let original = PlayParams::default()
            .group(original_group)
            .volume(0.5)
            .pitch(1.25)
            .looped();
        let handle = audio.play(sound, original)?;
        if initially_paused {
            audio.pause(handle)?;
        }
        state.borrow().fail_next_set_params.set(true);
        let rejected = PlayParams::default()
            .group(rejected_group)
            .volume(0.9)
            .pitch(0.75);
        assert!(audio.set_params(handle, rejected).is_err());
        assert!(state.borrow().set_params.is_empty());
        audio.destroy_group(rejected_group)?;
        assert!(state.borrow().stop_ids.is_empty());
        audio.pause(handle)?;
        audio.resume(handle)?;
        assert_eq!(state.borrow().resume_params, vec![original]);
        audio.destroy_group(original_group)?;
        assert_eq!(state.borrow().stop_ids.len(), 1);
        assert_eq!(audio.playback_count(), 0);
    }
    Ok(())
}

#[test]
fn a_waiting_sound_that_fits_installs_although_one_before_it_still_waits() {
    let (backend, state) = SpyAudioBackend::new();
    let mut audio = test_audio_with_backend(
        AudioConfig {
            sample_rate: 44_100,
            channels: 2,
        },
        Box::new(backend),
    )
    .unwrap();
    state.borrow().install_room.set(Some(0));
    let encoded = |length| SoundPayload::Encoded {
        bytes: vec![1; length],
        mime: "audio/ogg",
    };
    let large = audio.create_sound(encoded(1_000)).unwrap();
    let small = audio.create_sound(encoded(10)).unwrap();
    assert_eq!(audio.sound_status(large).unwrap(), ResourceStatus::Loading);
    assert_eq!(audio.sound_status(small).unwrap(), ResourceStatus::Loading);

    // Room for the small one only: it does not wait behind the large one.
    state.borrow().install_room.set(Some(100));
    audio.prepare().unwrap();
    assert_eq!(audio.sound_status(small).unwrap(), ResourceStatus::Ready);
    assert_eq!(audio.sound_status(large).unwrap(), ResourceStatus::Loading);

    state.borrow().install_room.set(None);
    audio.prepare().unwrap();
    assert_eq!(audio.sound_status(large).unwrap(), ResourceStatus::Ready);
}

#[test]
fn a_ready_sound_keeps_no_compressed_bytes_the_backend_was_given() {
    let (backend, _state) = SpyAudioBackend::new();
    let mut audio = test_audio_with_backend(
        AudioConfig {
            sample_rate: 44_100,
            channels: 2,
        },
        Box::new(backend),
    )
    .unwrap();
    let sound = audio
        .create_sound(SoundPayload::Encoded {
            bytes: vec![1; 4_096],
            mime: "audio/ogg",
        })
        .unwrap();
    audio.prepare().unwrap();
    assert_eq!(audio.sound_status(sound).unwrap(), ResourceStatus::Ready);
    // The backend decoded or streams its own copy; the facade's is freed.
    let held = audio
        .owner()
        .with_store(|stores| match stores.sound(sound) {
            Some(crate::resources::SoundState::Ready(SoundData {
                payload: SoundPayload::Encoded { bytes, .. },
            })) => bytes.capacity(),
            _ => panic!("the sound is ready with its encoded payload's MIME"),
        });
    assert_eq!(held, 0, "bytes the facade still holds");
}
