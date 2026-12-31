//! The two halves of the backend on two threads, and what each may do.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use engine_core::{
    AudioBackend, AudioConfig, BackendInstall, BackendPlay, BackendPlaybackEvent,
    BackendPlaybackId, BackendSoundId, DecodedPcm, PcmStreamConfig, PlayParams, SoundPayload,
    StreamedAudioSource,
};

use super::{SoftwareAudioBackend, SoftwareMixer, SoundThread};
use crate::allocation_counter::count_allocations_and_frees;

const MONO: AudioConfig = AudioConfig {
    sample_rate: 8,
    channels: 1,
};
const DEADLINE: Duration = Duration::from_secs(10);

fn install(backend: &mut SoftwareAudioBackend, id: u64, payload: SoundPayload) -> BackendSoundId {
    match backend.install_sound(id, &payload).unwrap() {
        BackendInstall::Ready(sound) => sound,
        _ => panic!("sound {id} should be ready at once"),
    }
}

fn pcm(samples: &[i16]) -> SoundPayload {
    SoundPayload::Pcm(DecodedPcm::new(8, 1, samples.to_vec()).unwrap())
}

fn music() -> SoundPayload {
    let bytes = include_bytes!("../../../../examples/assets/komiku-poupi-adventures/adventure.mp3");
    SoundPayload::Streamed {
        source: StreamedAudioSource::Bytes(bytes[..].into()),
        mime: "audio/mpeg",
    }
}

fn play(
    backend: &mut SoftwareAudioBackend,
    sound: BackendSoundId,
    params: PlayParams,
) -> BackendPlaybackId {
    match backend.play(sound, &params).unwrap() {
        BackendPlay::Started(playback) => playback,
        other => panic!("the voice should start: {other:?}"),
    }
}

fn mixed(mixer: &mut SoftwareMixer, samples: usize) -> Vec<i16> {
    let mut buffer = vec![-1; samples];
    mixer.fill(&mut buffer);
    buffer
}

#[test]
fn the_mixer_does_what_the_game_asked_in_that_order() {
    let (mut backend, mut mixer) = SoftwareAudioBackend::split(MONO).unwrap();
    let sound = install(&mut backend, 1, pcm(&[10, 20, 30, 40]));
    let first = play(&mut backend, sound, PlayParams::default());
    assert_eq!(mixed(&mut mixer, 2), [10, 20]);

    backend.pause(first).unwrap();
    backend
        .set_params(first, &PlayParams::default().volume(2.0))
        .unwrap();
    assert_eq!(mixed(&mut mixer, 1), [0]);
    backend.resume(first, &PlayParams::default()).unwrap();
    let second = play(&mut backend, sound, PlayParams::default());
    assert_eq!(mixed(&mut mixer, 1), [30 * 2 + 10]);
    backend.stop(second);
    assert_eq!(mixed(&mut mixer, 2), [80, 0]);

    let ended = [(first, BackendPlaybackEvent::Finished)];
    assert_eq!(
        backend.poll_playback_events(),
        ended,
        "a stopped voice is no news"
    );
    // The sound can go while the mixer still has a voice of it.
    play(&mut backend, sound, PlayParams::default());
    assert_eq!(mixed(&mut mixer, 1), [10]);
    backend.drop_sound(sound);
    assert_eq!(mixed(&mut mixer, 1), [0]);
}

/// A game that loads asks for more than the queues hold before anything mixes.
#[test]
fn nothing_gets_lost_when_the_queues_are_full() {
    const VOICES: usize = 2_000;
    let (mut backend, mut mixer) = SoftwareAudioBackend::split(MONO).unwrap();
    let sound = install(&mut backend, 1, pcm(&[1]));
    for _ in 0..VOICES {
        let playback = play(&mut backend, sound, PlayParams::default());
        backend.pause(playback).unwrap();
        backend.resume(playback, &PlayParams::default()).unwrap();
    }
    let (mut heard, mut ended) = (0, 0);
    let deadline = Instant::now() + DEADLINE;
    while ended < VOICES {
        assert!(Instant::now() < deadline, "{ended} ended");
        heard += mixed(&mut mixer, 1)[0] as usize;
        ended += backend.poll_playback_events().len();
    }
    assert_eq!((heard, ended), (VOICES, VOICES));
}

/// Mixing may not wait for the allocator, which the game's threads share.
#[test]
fn the_mixer_neither_allocates_nor_frees() {
    let (mut backend, mut mixer) = SoftwareAudioBackend::split(MONO).unwrap();
    let effect = install(&mut backend, 1, pcm(&[5; 8]));
    let fed = SoundPayload::PcmStream(PcmStreamConfig::new(8, 1).buffer_frames(8));
    let mut buffer = [0; 4];
    for round in 0..20 {
        let stream = install(&mut backend, 10 + round, fed.clone());
        play(&mut backend, stream, PlayParams::default());
        backend.push_pcm(stream, &[1; 8]).unwrap();
        // More than the lists of a new mixer hold; some end, some are stopped.
        let voices: Vec<_> = (0..200)
            .map(|_| play(&mut backend, effect, PlayParams::default()))
            .collect();
        for _ in 0..2 {
            let counted = count_allocations_and_frees(|| mixer.fill(&mut buffer));
            assert_eq!(counted, (0, 0), "round {round}");
        }
        for voice in &voices[..50] {
            backend.stop(*voice);
        }
        if round % 2 == 0 {
            backend.drop_sound(stream);
        }
        for _ in 0..3 {
            let counted = count_allocations_and_frees(|| mixer.fill(&mut buffer));
            assert_eq!(counted, (0, 0), "round {round}");
            backend.poll_playback_events();
        }
    }
    assert_eq!(backend.mixed_voices, 10, "the streams that were kept");
}

/// Plays on a thread into a channel, faster than sound.
fn start(mixer: SoftwareMixer) -> (SoundThread, mpsc::Receiver<Vec<i16>>) {
    let (sender, played) = mpsc::sync_channel(4);
    let thread = SoundThread::start(mixer, move |mixer| {
        while mixer.wanted() {
            let _ = sender.try_send(mixed(mixer, 480));
            mixer.rest(Duration::from_millis(1));
        }
    })
    .unwrap();
    (thread, played)
}

fn wait_for_sound(played: &mpsc::Receiver<Vec<i16>>) {
    let deadline = Instant::now() + DEADLINE;
    while !played
        .recv_timeout(DEADLINE)
        .unwrap()
        .iter()
        .any(|sample| sample.unsigned_abs() > 100)
    {
        assert!(Instant::now() < deadline, "no sound");
    }
}

/// Whichever half goes first, the decoders of the music end with the backend,
/// which checks that in its drop.
#[test]
fn music_plays_on_the_thread_and_either_half_may_end_first() {
    let config = AudioConfig {
        sample_rate: 48_000,
        channels: 2,
    };
    for backend_first in [false, true] {
        let (mut backend, mixer) = SoftwareAudioBackend::split(config).unwrap();
        let sound = install(&mut backend, 1, music());
        play(&mut backend, sound, PlayParams::default().looped());
        let (thread, played) = start(mixer);
        wait_for_sound(&played);
        // One that the mixer may not have yet.
        play(&mut backend, sound, PlayParams::default());
        let started = Instant::now();
        if backend_first {
            drop(backend);
            drop(thread);
        } else {
            drop(thread);
            drop(backend);
        }
        assert!(started.elapsed() < Duration::from_secs(1));
    }
}

#[test]
fn a_paused_thread_mixes_nothing_and_goes_on_or_ends() {
    let (mut backend, mixer) = SoftwareAudioBackend::split(MONO).unwrap();
    let sound = install(&mut backend, 1, pcm(&[500; 8]));
    play(&mut backend, sound, PlayParams::default().looped());
    let (thread, played) = start(mixer);
    wait_for_sound(&played);
    thread.set_paused(true);
    std::thread::sleep(Duration::from_millis(50));
    while played.try_recv().is_ok() {}
    std::thread::sleep(Duration::from_millis(50));
    assert!(played.try_recv().is_err(), "it mixes while paused");
    thread.set_paused(false);
    wait_for_sound(&played);
    thread.set_paused(true);
    std::thread::sleep(Duration::from_millis(50));
    let started = Instant::now();
    drop(backend);
    drop(thread);
    assert!(started.elapsed() < Duration::from_secs(1));
}

/// The output may fail for good: the sounds of the game still have to end.
#[test]
fn the_backend_mixes_again_when_the_thread_has_ended() {
    let (mut backend, mixer) = SoftwareAudioBackend::split(MONO).unwrap();
    let sound = install(&mut backend, 1, pcm(&[10, 20, 30]));
    let playback = play(&mut backend, sound, PlayParams::default());
    let mut buffer = [-1; 2];
    backend.fill(&mut buffer);
    assert_eq!(buffer, [0; 2], "the mixer is away");
    let thread = SoundThread::start(mixer, |mixer| assert_eq!(mixed(mixer, 1), [10])).unwrap();
    let deadline = Instant::now() + DEADLINE;
    while thread.is_playing() {
        assert!(Instant::now() < deadline);
        std::thread::yield_now();
    }
    backend.fill(&mut buffer);
    assert_eq!(buffer, [20, 30]);
    backend.fill(&mut buffer);
    assert_eq!(
        backend.poll_playback_events(),
        [(playback, BackendPlaybackEvent::Finished)]
    );
}

#[test]
fn a_game_feeds_a_stream_while_the_thread_plays_it() {
    let (mut backend, mut mixer) = SoftwareAudioBackend::split(MONO).unwrap();
    let config = PcmStreamConfig::new(8, 1).buffer_frames(64);
    let stream = install(&mut backend, 1, SoundPayload::PcmStream(config));
    play(&mut backend, stream, PlayParams::default());
    const SAMPLES: i16 = 20_000;
    let listener = std::thread::Builder::new().spawn(move || {
        let mut expected = 1;
        let deadline = Instant::now() + DEADLINE;
        while expected <= SAMPLES {
            assert!(Instant::now() < deadline, "{expected} is missing");
            for sample in mixed(&mut mixer, 7) {
                // Silence while the game is late, never a wrong sample.
                if sample != 0 {
                    assert_eq!(sample, expected);
                    expected += 1;
                }
            }
        }
        mixer
    });
    let listener = listener.unwrap();
    let samples: Vec<i16> = (1..=SAMPLES).collect();
    let mut pushed = 0;
    while pushed < samples.len() {
        let next = &samples[pushed..samples.len().min(pushed + 50)];
        pushed += backend.push_pcm(stream, next).unwrap();
        assert!(!listener.is_finished() || pushed == samples.len());
    }
    drop(listener.join().unwrap());
}
