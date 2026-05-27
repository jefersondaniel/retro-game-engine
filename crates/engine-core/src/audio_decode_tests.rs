//! Focused tests for built-in audio format routing.

use crate::{decode_sound_data, SoundPayload, StreamedAudioSource};

#[test]
fn wav_fixture_decodes_to_resident_pcm() {
    let data = include_bytes!("../../../examples/assets/audio-formats/kenney-sfx-coin.wav");
    let sound = decode_sound_data("kenney-sfx-coin.wav", data.to_vec()).expect("wav decodes");
    let SoundPayload::Pcm(pcm) = sound.payload else {
        panic!("expected resident PCM WAV payload");
    };
    assert_eq!(pcm.sample_rate, 44_100);
    assert_eq!(pcm.channels, 2);
    assert!(!pcm.samples.is_empty());
}

#[test]
fn long_mp3_fixture_routes_to_streamed_payload() {
    let data = include_bytes!("../../../examples/assets/komiku-poupi-adventures/adventure.mp3");
    let sound = decode_sound_data("adventure.mp3", data.to_vec()).expect("mp3 routes");
    let SoundPayload::Streamed { source, mime } = sound.payload else {
        panic!("expected streamed MP3 payload");
    };
    assert_eq!(mime, "audio/mpeg");
    assert!(matches!(source, StreamedAudioSource::Bytes(bytes) if !bytes.is_empty()));
}

#[test]
fn malformed_wav_reports_decode_failure() {
    let error = decode_sound_data("broken.wav", vec![1, 2, 3, 4]).expect_err("wav should fail");
    assert!(error.to_string().contains("failed to read WAV"));
}

#[test]
fn unsupported_audio_extension_lists_default_formats() {
    let error = decode_sound_data("theme.flac", vec![1, 2, 3, 4]).expect_err("flac unsupported");
    let error = error.to_string();
    assert!(error.contains("WAV"));
    assert!(error.contains("OGG"));
    assert!(error.contains("MP3"));
}
