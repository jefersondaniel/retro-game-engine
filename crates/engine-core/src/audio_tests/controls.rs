//! Whole-mix controls: group volume, stop-all, and playback before a host
//! unlocks its audio output.

use super::*;

fn ready_sound(audio: &mut Audio) -> Result<Sound> {
    audio.create_sound(SoundPayload::Pcm(DecodedPcm::new(48_000, 1, vec![0; 16])?))
}

#[test]
fn group_volume_scales_every_voice_in_the_group() -> Result<()> {
    let (backend, state) = SpyAudioBackend::new();
    let mut audio = test_audio_with_backend(AudioConfig::default(), Box::new(backend))?;
    let sound = ready_sound(&mut audio)?;
    let music = audio.create_group()?;
    assert_eq!(audio.group_volume(music)?, 1.0);

    audio.set_group_volume(music, 0.5)?;
    let grouped = audio.play(sound, PlayParams::default().volume(0.8).group(music))?;
    audio.play(sound, PlayParams::default().volume(0.8))?;
    assert_eq!(state.borrow().play_params[0].volume, 0.4);
    assert_eq!(state.borrow().play_params[1].volume, 0.8);

    // A live change reaches only the group's voices.
    audio.set_group_volume(music, 0.25)?;
    assert_eq!(state.borrow().set_params.len(), 1);
    assert_eq!(state.borrow().set_params[0].volume, 0.2);

    // Per-voice updates and resumes keep the group's scale.
    audio.set_params(grouped, PlayParams::default().volume(1.0).group(music))?;
    assert_eq!(state.borrow().set_params[1].volume, 0.25);
    audio.pause(grouped)?;
    audio.resume(grouped)?;
    assert_eq!(state.borrow().resume_params[0].volume, 0.25);
    assert_eq!(audio.group_volume(music)?, 0.25);
    Ok(())
}

#[test]
fn group_volume_rejects_destroyed_groups() -> Result<()> {
    let mut audio =
        test_audio_with_backend(AudioConfig::default(), Box::new(SpyAudioBackend::default()))?;
    let group = audio.create_group()?;
    audio.destroy_group(group)?;
    assert!(audio.set_group_volume(group, 0.5).is_err());
    assert!(audio.group_volume(group).is_err());
    Ok(())
}

#[test]
fn stop_all_stops_playing_and_paused_voices() -> Result<()> {
    let (backend, state) = SpyAudioBackend::new();
    let mut audio = test_audio_with_backend(AudioConfig::default(), Box::new(backend))?;
    let sound = ready_sound(&mut audio)?;
    let playing = audio.play(sound, PlayParams::default())?;
    let paused = audio.play(sound, PlayParams::default().looped())?;
    audio.pause(paused)?;

    audio.stop_all();

    assert_eq!(audio.playback_status(playing), PlaybackStatus::Stopped);
    assert_eq!(audio.playback_status(paused), PlaybackStatus::Stopped);
    assert_eq!(state.borrow().stop_ids.len(), 2);
    assert_eq!(audio.playback_count(), 0);
    Ok(())
}

#[test]
fn locked_output_queues_looping_voices_and_drops_one_shots() -> Result<()> {
    let (backend, state) = SpyAudioBackend::new();
    state.borrow().start_gate.set(BackendStartGate::Suppress);
    state.borrow().unlocked.set(false);
    let mut audio = test_audio_with_backend(AudioConfig::default(), Box::new(backend))?;
    let sound = ready_sound(&mut audio)?;

    let music = audio.play(sound, PlayParams::default().looped())?;
    let effect = audio.play(sound, PlayParams::default())?;
    audio.prepare()?;
    assert!(!audio.is_unlocked());
    assert_eq!(audio.playback_status(music), PlaybackStatus::Queued);
    assert_eq!(audio.playback_status(effect), PlaybackStatus::Stopped);
    assert!(state.borrow().play_params.is_empty());

    state.borrow().start_gate.set(BackendStartGate::Open);
    state.borrow().unlocked.set(true);
    audio.prepare()?;
    assert!(audio.is_unlocked());
    assert_eq!(audio.playback_status(music), PlaybackStatus::Playing);
    assert_eq!(state.borrow().play_params.len(), 1);
    assert!(state.borrow().play_params[0].looping);
    Ok(())
}

#[test]
fn stop_all_cancels_voices_waiting_for_unlock() -> Result<()> {
    let (backend, state) = SpyAudioBackend::new();
    state.borrow().start_gate.set(BackendStartGate::Suppress);
    state.borrow().unlocked.set(false);
    let mut audio = test_audio_with_backend(AudioConfig::default(), Box::new(backend))?;
    let sound = ready_sound(&mut audio)?;
    let music = audio.play(sound, PlayParams::default().looped())?;

    audio.stop_all();
    state.borrow().start_gate.set(BackendStartGate::Open);
    state.borrow().unlocked.set(true);
    audio.prepare()?;

    assert_eq!(audio.playback_status(music), PlaybackStatus::Stopped);
    assert!(state.borrow().play_params.is_empty());
    Ok(())
}
