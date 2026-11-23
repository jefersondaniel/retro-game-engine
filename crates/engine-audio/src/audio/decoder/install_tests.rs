//! Many resident OGG and MP3 sounds installed at once, through the audio
//! facade and the software backend: the decode worker holds a bounded number
//! of jobs, and a sound that finds it full waits for a place instead of
//! failing.

use std::time::{Duration, Instant};

use engine_core::host::RuntimeBuilder;
use engine_core::{Audio, AudioConfig, ResourceStatus, Sound, SoundPayload};

use super::mp3_tests::{undecodable_mp3, valid_mp3_with_frame_count};
use super::{MAX_PENDING_DECODE_BYTES, MAX_PENDING_DECODE_JOBS};
use crate::SoftwareAudioBackend;

const JUMP_OGG: &[u8] =
    include_bytes!("../../../../../examples/assets/kenney-new-platformer-pack/sounds/sfx_jump.ogg");
/// How long the decodes of a batch may take on a slow test machine.
const BATCH_DEADLINE: Duration = Duration::from_secs(30);

const CONFIG: AudioConfig = AudioConfig {
    sample_rate: 44_100,
    channels: 2,
};

fn audio() -> Audio {
    RuntimeBuilder::new()
        .unwrap()
        .take_audio_with_backend(CONFIG, Box::new(SoftwareAudioBackend::new(CONFIG).unwrap()))
        .unwrap()
}

/// A distinct short sound of `index`: an MP3 of `index + 1` frames, or the
/// jump OGG.
fn payload(ogg: bool, index: usize) -> SoundPayload {
    if ogg {
        SoundPayload::Encoded {
            bytes: JUMP_OGG.to_vec(),
            mime: "audio/ogg",
        }
    } else {
        SoundPayload::Encoded {
            bytes: valid_mp3_with_frame_count(index + 1),
            mime: "audio/mpeg",
        }
    }
}

/// Prepares until every sound is ready; panics on a failed one.
fn prepare_until_ready(audio: &mut Audio, sounds: &[Sound], label: &str) {
    let deadline = Instant::now() + BATCH_DEADLINE;
    loop {
        audio.prepare().unwrap();
        let mut ready = 0;
        for (index, sound) in sounds.iter().enumerate() {
            match audio.sound_status(*sound).unwrap() {
                ResourceStatus::Ready => ready += 1,
                ResourceStatus::Failed => panic!(
                    "{label}: sound {index} failed: {:?}",
                    audio.sound_error(*sound).unwrap()
                ),
                _ => {}
            }
        }
        if ready == sounds.len() {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "{label}: {ready} of {} ready",
            sounds.len()
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn a_burst_of_short_sounds_loaded_before_one_prepare_all_become_ready() {
    for ogg in [false, true] {
        for count in [MAX_PENDING_DECODE_JOBS + 1, 40] {
            let label = format!("{count} {}", if ogg { "OGG" } else { "MP3" });
            let mut audio = audio();
            let sounds: Vec<Sound> = (0..count)
                .map(|index| {
                    audio
                        .create_sound(payload(ogg, index))
                        .unwrap_or_else(|error| panic!("{label}: sound {index}: {error:#}"))
                })
                .collect();
            prepare_until_ready(&mut audio, &sounds, &label);
        }
    }
}

#[test]
fn an_unloaded_sound_gives_its_place_to_one_that_waits() {
    let mut audio = audio();
    let sounds: Vec<Sound> = (0..MAX_PENDING_DECODE_JOBS + 1)
        .map(|index| audio.create_sound(payload(false, index)).unwrap())
        .collect();
    // The first eight hold the worker's places; unloading them before any
    // prepare cancels their jobs.
    for sound in &sounds[..MAX_PENDING_DECODE_JOBS] {
        audio.unload_sound(*sound).unwrap();
    }
    prepare_until_ready(&mut audio, &sounds[MAX_PENDING_DECODE_JOBS..], "the ninth");
}

#[test]
fn sounds_that_wait_hold_no_place_or_bytes_in_the_worker() {
    use engine_core::{AudioBackend, BackendInstall};
    let mut backend = SoftwareAudioBackend::new(CONFIG).unwrap();
    let mut waiting = 0;
    for index in 0..40 {
        match backend.install_sound(index, &payload(true, 0)).unwrap() {
            BackendInstall::Pending => {}
            BackendInstall::Deferred => waiting += 1,
            BackendInstall::Ready(_) => panic!("sound {index} was ready at once"),
        }
        let (jobs, bytes) = backend.worker.load();
        assert!(jobs <= MAX_PENDING_DECODE_JOBS, "{jobs} jobs");
        assert!(bytes <= MAX_PENDING_DECODE_BYTES, "{bytes} bytes");
    }
    assert_eq!(waiting, 40 - MAX_PENDING_DECODE_JOBS);
}

#[test]
fn a_resident_mp3_of_which_no_packet_decodes_fails() {
    let mut audio = audio();
    let sound = audio
        .create_sound(SoundPayload::Encoded {
            bytes: undecodable_mp3(),
            mime: "audio/mpeg",
        })
        .unwrap();
    let deadline = Instant::now() + BATCH_DEADLINE;
    while matches!(
        audio.sound_status(sound).unwrap(),
        ResourceStatus::Loading | ResourceStatus::Installing
    ) {
        assert!(Instant::now() < deadline, "the install never settled");
        audio.prepare().unwrap();
        std::thread::sleep(Duration::from_millis(1));
    }

    assert_eq!(audio.sound_status(sound).unwrap(), ResourceStatus::Failed);
    let error = audio.sound_error(sound).unwrap().unwrap_or_default();
    assert!(error.contains("decoded no audio"), "{error}");
}
