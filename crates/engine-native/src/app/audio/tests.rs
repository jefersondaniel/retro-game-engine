//! Native transport integration with the shared software backend.

use std::thread;
use std::time::{Duration, Instant};

use super::*;
use engine_audio::SoftwareAudioBackend;
use engine_core::{
    AudioBackend, AudioConfig, BackendInstall, DecodedPcm, PlayParams, SoundPayload,
};
use ringbuf::traits::{Consumer, Observer};

/// The game does nothing here after it asked for the sound.
#[test]
fn the_thread_keeps_the_device_supplied() {
    const TARGET: usize = 4_800;
    let config = AudioConfig {
        sample_rate: 48_000,
        channels: 2,
    };
    let (mut backend, mixer) = SoftwareAudioBackend::split(config).unwrap();
    let (mut output, mut device) = NativeAudioOutput::new_for_test(TARGET * 4);
    let pcm = DecodedPcm::new(48_000, 2, vec![i16::MAX / 4; TARGET * 6]).unwrap();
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
        while device.occupied_len() < TARGET {
            assert!(Instant::now() < deadline, "the queue stays short");
            thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(device.occupied_len(), TARGET, "and it never gets longer");
        let mut buffer = [0.0_f32; TARGET];
        output.drain_for_test(&mut buffer, &mut device);
        assert!(buffer.iter().all(|sample| *sample > 0.1));
        let (callbacks, drained, underrun, non_zero, dropped, stream_errors) =
            output.diagnostic_counts_for_test();
        let samples = taken * TARGET as u64;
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
