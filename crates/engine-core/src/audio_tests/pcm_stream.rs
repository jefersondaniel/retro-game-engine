//! Game-fed PCM stream rules enforced by the `Audio` facade.

use super::*;

fn silent_audio() -> Result<Audio> {
    host::RuntimeBuilder::new()?.take_audio(AudioConfig::default())
}

#[test]
fn pcm_stream_configs_validate_format_and_buffer() {
    let valid = PcmStreamConfig::new(32_000, 2);
    assert_eq!(valid.buffer_frames, 8_000);
    assert!(valid.validate().is_ok());
    assert_eq!(valid.buffer_seconds(0.1).buffer_frames, 3_200);
    assert_eq!(valid.buffer_frames(512).buffer_frames, 512);
    assert!(PcmStreamConfig::new(0, 2).validate().is_err());
    assert!(PcmStreamConfig::new(32_000, 3).validate().is_err());
    assert!(valid.buffer_frames(0).validate().is_err());
    assert!(valid.buffer_seconds(4.5).validate().is_err());
}

#[test]
fn pcm_streams_take_whole_frames_and_report_free_space() -> Result<()> {
    let mut audio = silent_audio()?;
    let stream = audio.create_pcm_stream(PcmStreamConfig::new(8_000, 2).buffer_frames(4))?;
    assert_eq!(audio.sound_status(stream)?, ResourceStatus::Ready);
    assert_eq!(audio.pcm_stream_free_frames(stream)?, 4);
    assert_eq!(audio.push_pcm(stream, &[1, 2, 3, 4])?, 2);
    assert!(audio.push_pcm(stream, &[1, 2, 3]).is_err());

    let resident = audio.create_sound(SoundPayload::Pcm(DecodedPcm::new(8_000, 1, vec![0; 4])?))?;
    assert!(audio.push_pcm(resident, &[0]).is_err());
    assert!(audio.pcm_stream_free_frames(resident).is_err());

    audio.unload_sound(stream)?;
    assert!(audio.push_pcm(stream, &[1, 2]).is_err());
    assert!(audio
        .create_pcm_stream(PcmStreamConfig::new(8_000, 5))
        .is_err());
    Ok(())
}

#[test]
fn pcm_streams_play_one_voice_without_loop_regions() -> Result<()> {
    let mut audio = silent_audio()?;
    let stream = audio.create_pcm_stream(PcmStreamConfig::new(8_000, 1))?;
    let region = LoopRegion::frames(0..10)?;
    assert!(audio
        .play(stream, PlayParams::default().loop_region(region))
        .is_err());

    let voice = audio.play(stream, PlayParams::default())?;
    assert_eq!(audio.playback_status(voice), PlaybackStatus::Playing);
    assert!(audio.play(stream, PlayParams::default()).is_err());
    audio.stop(voice);
    let again = audio.play(stream, PlayParams::default())?;
    assert_eq!(audio.playback_status(again), PlaybackStatus::Playing);
    Ok(())
}

#[test]
fn pcm_stream_voices_wait_for_unlock_like_music() -> Result<()> {
    let (backend, state) = SpyAudioBackend::new();
    state.borrow().start_gate.set(BackendStartGate::Suppress);
    state.borrow().unlocked.set(false);
    let mut audio = test_audio_with_backend(AudioConfig::default(), Box::new(backend))?;
    let stream = audio.create_pcm_stream(PcmStreamConfig::new(8_000, 1))?;

    let voice = audio.play(stream, PlayParams::default())?;
    assert_eq!(audio.playback_status(voice), PlaybackStatus::Queued);
    state.borrow().start_gate.set(BackendStartGate::Open);
    state.borrow().unlocked.set(true);
    audio.prepare()?;
    assert_eq!(audio.playback_status(voice), PlaybackStatus::Playing);
    Ok(())
}
