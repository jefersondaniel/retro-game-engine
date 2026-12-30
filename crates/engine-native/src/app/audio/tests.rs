//! Native transport integration with the shared software backend.

use std::thread;
use std::time::{Duration, Instant};

use super::*;
use engine_audio::SoftwareAudioBackend;
use engine_core::{
    AudioBackend, AudioConfig, BackendInstall, BackendPlay, DecodedPcm, PlayParams, SoundPayload,
    StreamedAudioSource,
};
use ringbuf::traits::{Consumer, Observer};

/// The game does nothing here after it asked for the sound.
#[test]
fn the_thread_keeps_the_device_supplied() {
    /// 30 to 50 ms, of which the device takes 15 at a time.
    const LEAST: usize = 2_880;
    const MOST: usize = 4_800;
    const TAKEN: usize = LEAST / 2;
    let config = AudioConfig {
        sample_rate: 48_000,
        channels: 2,
    };
    let (mut backend, mixer) = SoftwareAudioBackend::split(config).unwrap();
    let (mut output, mut device) = NativeAudioOutput::new_for_test(MOST * 2);
    let pcm = DecodedPcm::new(48_000, 2, vec![i16::MAX / 4; MOST * 4]).unwrap();
    let install = backend
        .install_sound(7, &SoundPayload::Pcm(pcm))
        .expect("test PCM should install");
    let BackendInstall::Ready(sound_id) = install else {
        panic!("test PCM should install synchronously");
    };
    backend
        .play(sound_id, &PlayParams::default())
        .expect("installed test sound should play");

    output.start(mixer).unwrap();
    for taken in 1..=4 {
        let deadline = Instant::now() + Duration::from_secs(10);
        while device.occupied_len() < LEAST {
            assert!(Instant::now() < deadline, "the queue stays short");
            thread::sleep(Duration::from_millis(1));
        }
        assert!(device.occupied_len() <= MOST, "the queue gets too long");
        let mut buffer = [0.0_f32; TAKEN];
        output.drain_for_test(&mut buffer, &mut device);
        assert!(buffer.iter().all(|sample| *sample > 0.1));
        let (callbacks, drained, underrun, non_zero, dropped, stream_errors) =
            output.diagnostic_counts_for_test();
        let samples = taken * TAKEN as u64;
        assert_eq!((callbacks, drained, non_zero), (taken, samples, samples));
        assert_eq!((underrun, dropped, stream_errors), (0, 0, 0));
    }

    output.set_paused(true);
    thread::sleep(Duration::from_millis(50));
    device.clear();
    thread::sleep(Duration::from_millis(50));
    assert_eq!(device.occupied_len(), 0, "it mixes while paused");
    assert!(output.is_playing());
}

/// A headset was unplugged: `_device` is never emptied. More changes of music
/// than there are decoders, and a sound that ends by itself.
#[test]
fn the_game_goes_on_without_its_device() {
    const MUSIC: &[u8] =
        include_bytes!("../../../../../examples/assets/komiku-poupi-adventures/adventure.mp3");
    let config = AudioConfig {
        sample_rate: 48_000,
        channels: 2,
    };
    let (mut backend, mixer) = SoftwareAudioBackend::split(config).unwrap();
    let (mut output, _device) = NativeAudioOutput::new_for_test(96_000);
    output.start(mixer).unwrap();
    let mut install = |id, payload| match backend.install_sound(id, &payload).unwrap() {
        BackendInstall::Ready(sound) => sound,
        _ => panic!("sound {id} should install at once"),
    };
    let short = DecodedPcm::new(48_000, 2, vec![1; 48_000]).unwrap();
    let short = install(1, SoundPayload::Pcm(short));
    let music = install(
        2,
        SoundPayload::Streamed {
            source: StreamedAudioSource::Bytes(MUSIC.into()),
            mime: "audio/mpeg",
        },
    );

    backend.play(short, &PlayParams::default()).unwrap();
    let mut ended = 0;
    for change in 1..=24 {
        let play = backend
            .play(music, &PlayParams::default().looped())
            .unwrap();
        let BackendPlay::Started(playback) = play else {
            panic!("music change {change}: {play:?}");
        };
        thread::sleep(Duration::from_millis(80));
        backend.stop(playback);
        ended += backend.poll_playback_events().len();
    }
    let deadline = Instant::now() + Duration::from_secs(10);
    while ended == 0 && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(10));
        ended += backend.poll_playback_events().len();
    }
    assert_eq!(ended, 1, "the short sound");
}
