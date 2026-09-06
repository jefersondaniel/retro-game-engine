//! Native transport integration with the shared software backend.

use super::*;
use engine_audio::SoftwareAudioBackend;
use engine_core::{
    AudioBackend, AudioConfig, BackendInstall, DecodedPcm, PlayParams, SoundPayload,
};

#[test]
fn backend_fill_reaches_fake_output_callback_with_non_zero_samples() {
    let config = AudioConfig {
        sample_rate: 48_000,
        channels: 2,
    };
    let mut backend = SoftwareAudioBackend::new(config).unwrap();
    let (mut output, mut output_consumer) = NativeAudioOutput::new_for_test(512);
    let pcm = DecodedPcm::new(48_000, 2, vec![i16::MAX / 4; 512]).unwrap();
    let install = backend
        .install_sound(7, &SoundPayload::Pcm(pcm))
        .expect("test PCM should install");
    let BackendInstall::Ready(sound_id) = install else {
        panic!("test PCM should install synchronously");
    };
    backend
        .play(sound_id, &PlayParams::default())
        .expect("installed test sound should play");

    let mut mix_buffer = vec![0; 128];
    backend.fill(&mut mix_buffer);
    output.push_samples(&mix_buffer);

    let mut device_buffer = [0.0_f32; 128];
    output.drain_for_test(&mut device_buffer, &mut output_consumer);

    assert!(device_buffer.iter().any(|sample| sample.abs() > 0.01));
    let (callbacks, drained, underrun, non_zero, dropped, stream_errors) =
        output.diagnostic_counts_for_test();
    assert_eq!(callbacks, 1);
    assert_eq!(drained, 128);
    assert_eq!(underrun, 0);
    assert!(non_zero > 0);
    assert_eq!(dropped, 0);
    assert_eq!(stream_errors, 0);
}
