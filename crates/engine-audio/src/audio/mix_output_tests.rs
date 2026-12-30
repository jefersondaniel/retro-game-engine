//! Fake-output integration checks for wide accumulation and chunked fills.
//!
//! Exercise the backend-owned reusable scratch across multiple chunks without
//! opening an OS device; transport worker tests remain in `stream/tests`.

use super::*;
use crate::allocation_counter::count_allocations;

#[test]
fn oversized_fill_preserves_stereo_continuity_without_scratch_growth() -> anyhow::Result<()> {
    let config = AudioConfig {
        sample_rate: 100,
        channels: 2,
    };
    let mut backend = SoftwareAudioBackend::new(config).expect("test backend");
    let samples: Vec<i16> = (0..7)
        .flat_map(|frame| [10 + frame * 100, -10 - frame * 100])
        .collect();
    let BackendInstall::Ready(sound) = backend.install_sound(
        1,
        &SoundPayload::Pcm(DecodedPcm::new(100, 2, samples.clone())?),
    )?
    else {
        panic!("PCM should install immediately");
    };
    backend.play(sound, &PlayParams::default().looped())?;

    // Advance by three source frames before the measured multi-chunk call.
    let mut warm = [0; 6];
    backend.fill(&mut warm);

    let capacity = backend.mixer.as_ref().unwrap().scratch.capacity();
    let scratch_len = backend.mixer.as_ref().unwrap().scratch.len();
    let mut output = vec![0; scratch_len * 3 + 8];
    let allocations = count_allocations(|| backend.fill(&mut output));
    assert_eq!(allocations, 0);
    assert_eq!(backend.mixer.as_ref().unwrap().scratch.capacity(), capacity);
    assert_eq!(backend.mixer.as_ref().unwrap().scratch.len(), scratch_len);
    for (index, sample) in output.iter().enumerate() {
        assert_eq!(
            *sample,
            samples[(index + warm.len()) % samples.len()],
            "sample {index}"
        );
    }
    Ok(())
}

/// Mono `samples` at `source_rate`, played into a mono mixer at `output_rate`.
fn mono_output(
    source_rate: u32,
    output_rate: u32,
    samples: Vec<i16>,
    params: PlayParams,
    frames: usize,
) -> anyhow::Result<Vec<i16>> {
    let config = AudioConfig {
        sample_rate: output_rate,
        channels: 1,
    };
    let mut backend = SoftwareAudioBackend::new(config).expect("test backend");
    let BackendInstall::Ready(sound) = backend.install_sound(
        1,
        &SoundPayload::Pcm(DecodedPcm::new(source_rate, 1, samples)?),
    )?
    else {
        panic!("PCM should install immediately");
    };
    backend.play(sound, &params)?;
    let mut output = vec![0; frames];
    backend.fill(&mut output);
    Ok(output)
}

#[test]
fn upsampled_voices_interpolate_between_source_frames() -> anyhow::Result<()> {
    // Twice the rate: every other output sample is a midpoint, and a one-shot
    // holds its last frame instead of blending past its end.
    assert_eq!(
        mono_output(2, 4, vec![0, 100], PlayParams::default(), 5)?,
        vec![0, 50, 100, 100, 0]
    );
    // A looping sound blends its last frame back toward its first.
    assert_eq!(
        mono_output(2, 4, vec![0, 100], PlayParams::default().looped(), 5)?,
        vec![0, 50, 100, 50, 0]
    );
    // Equal rates stay sample for sample.
    assert_eq!(
        mono_output(4, 4, vec![7, -7, 9, -9], PlayParams::default(), 4)?,
        vec![7, -7, 9, -9]
    );
    Ok(())
}

#[test]
fn resident_loop_regions_play_the_intro_once_then_repeat_the_region() -> anyhow::Result<()> {
    use engine_core::LoopRegion;

    let samples = vec![1, 2, 3, 4];
    let region = |region| PlayParams::default().loop_region(region);
    assert_eq!(
        mono_output(4, 4, samples.clone(), region(LoopRegion::frames(1..3)?), 8)?,
        vec![1, 2, 3, 2, 3, 2, 3, 2]
    );
    // An open end loops through the end of the sound.
    assert_eq!(
        mono_output(4, 4, samples.clone(), region(LoopRegion::frames(2..)?), 8)?,
        vec![1, 2, 3, 4, 3, 4, 3, 4]
    );
    // Seconds resolve at the sound's rate: 0.25 s is frame 1 at 4 Hz.
    assert_eq!(
        mono_output(
            4,
            4,
            samples.clone(),
            region(LoopRegion::seconds(0.25..)?),
            6
        )?,
        vec![1, 2, 3, 4, 2, 3]
    );
    assert!(mono_output(4, 4, samples, region(LoopRegion::frames(1..5)?), 1).is_err());
    Ok(())
}

#[test]
fn pcm_streams_play_what_the_game_pushes() -> anyhow::Result<()> {
    use engine_core::PcmStreamConfig;

    let mut backend = SoftwareAudioBackend::new(AudioConfig {
        sample_rate: 8,
        channels: 1,
    })?;
    let config = PcmStreamConfig::new(8, 1).buffer_frames(4);
    let BackendInstall::Ready(stream) =
        backend.install_sound(1, &SoundPayload::PcmStream(config))?
    else {
        panic!("PCM streams install immediately");
    };
    assert_eq!(backend.push_pcm(stream, &[1, 2, 3, 4, 5])?, 4);
    assert_eq!(backend.pcm_stream_free_frames(stream), 0);
    backend.play(stream, &PlayParams::default())?;

    let mut output = [0; 6];
    backend.fill(&mut output);
    assert_eq!(output, [1, 2, 3, 4, 0, 0]);
    assert_eq!(backend.pcm_stream_free_frames(stream), 4);
    // An empty stream keeps its voice: nothing finished.
    assert!(backend.poll_playback_events().is_empty());
    assert!(backend.push_pcm(BackendSoundId::new(99), &[0]).is_err());
    Ok(())
}

/// Every inner loop (each fixed layout and the run-time one, exact and
/// general gains, equal rates and resampled, resident and pushed voices)
/// mixes without allocating once the voices play.
#[test]
fn every_mix_path_runs_without_allocating() -> anyhow::Result<()> {
    use engine_core::PcmStreamConfig;

    for channels in [1, 2, 6] {
        let mut backend = SoftwareAudioBackend::new(AudioConfig {
            sample_rate: 48_000,
            channels,
        })?;
        let mut streams = Vec::new();
        for (sound_id, (rate, source_channels)) in [
            (48_000, 1),
            (48_000, 2),
            (22_050, 1),
            (44_100, 2),
            (48_000, 3),
            // Steps of 1/2, 1/4 and 1/8: the upsampling block.
            (24_000, 1),
            (12_000, 2),
            (6_000, 1),
            // More channels than a block takes: the one-pass loops.
            (24_000, 9),
            (22_050, 9),
        ]
        .into_iter()
        .enumerate()
        {
            let samples = (0..4_800 * source_channels as usize)
                .map(|index| (index * 37 % 2_000) as i16 - 1_000)
                .collect();
            let BackendInstall::Ready(sound) = backend.install_sound(
                sound_id as u64,
                &SoundPayload::Pcm(DecodedPcm::new(rate, source_channels, samples)?),
            )?
            else {
                panic!("PCM should install immediately");
            };
            for params in [
                PlayParams::default().looped(),
                PlayParams::default().looped().volume(0.5).pan(-0.25),
                // Outside the near-unity range: `VoiceGains::Exact`.
                PlayParams::default().looped().volume(3.0).pan(0.5),
                PlayParams::default().looped().volume(1e10).pitch(1.37),
            ] {
                backend.play(sound, &params)?;
            }
        }
        for (stream_id, (rate, stream_channels)) in
            [(48_000, 1), (22_050, 2)].into_iter().enumerate()
        {
            let config = PcmStreamConfig::new(rate, stream_channels).buffer_frames(4_096);
            let BackendInstall::Ready(stream) =
                backend.install_sound(100 + stream_id as u64, &SoundPayload::PcmStream(config))?
            else {
                panic!("PCM streams install immediately");
            };
            backend.play(stream, &PlayParams::default().volume(0.7))?;
            streams.push((stream, stream_channels));
        }
        let pushed = vec![300_i16; 1_600];
        let mut output = vec![0; 800 * channels as usize];
        backend.fill(&mut output);
        let allocations = count_allocations(|| {
            for _ in 0..8 {
                for (stream, stream_channels) in &streams {
                    backend
                        .push_pcm(*stream, &pushed[..800 * *stream_channels as usize])
                        .expect("stream exists");
                }
                backend.fill(&mut output);
            }
        });
        assert_eq!(allocations, 0, "{channels} output channels");
        assert!(output.iter().any(|sample| *sample != 0));
    }
    Ok(())
}

/// With nothing audible `fill` takes its shortcut: silence over whatever the
/// buffer held, no events, and paused voices keep their place.
#[test]
fn fills_with_every_voice_paused_write_silence_and_keep_voices() -> anyhow::Result<()> {
    let mut backend = SoftwareAudioBackend::new(AudioConfig {
        sample_rate: 4,
        channels: 2,
    })?;
    let mut output = [123_i16; 6];
    backend.fill(&mut output);
    assert_eq!(output, [0; 6]);

    let BackendInstall::Ready(sound) = backend.install_sound(
        1,
        &SoundPayload::Pcm(DecodedPcm::new(4, 1, vec![10, 20, 30, 40])?),
    )?
    else {
        panic!("PCM should install immediately");
    };
    let BackendPlay::Started(playback) = backend.play(sound, &PlayParams::default())? else {
        panic!("the voice should start");
    };
    backend.fill(&mut output[..2]);
    assert_eq!(output[..2], [10, 10]);
    backend.pause(playback)?;
    output.fill(-5);
    backend.fill(&mut output);
    assert_eq!(output, [0; 6]);
    assert!(backend.poll_playback_events().is_empty());
    backend.resume(playback, &PlayParams::default())?;
    backend.fill(&mut output);
    assert_eq!(output, [20, 20, 30, 30, 40, 40]);
    Ok(())
}
