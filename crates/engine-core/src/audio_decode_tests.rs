//! Focused tests for built-in audio format routing.

use crate::{decode_sound_data, SoundPayload, StreamedAudioSource};

#[cfg(not(target_arch = "wasm32"))]
use crate::audio_decode::{
    route_mp3_with_diagnostics, RESIDENT_MAX_I16_BYTES, RESIDENT_MAX_SECONDS,
};

#[cfg(not(target_arch = "wasm32"))]
mod mp3_damage;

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
fn ogg_routes_by_the_length_its_last_page_reports() {
    let data =
        include_bytes!("../../../examples/assets/kenney-new-platformer-pack/sounds/sfx_jump.ogg");
    let short = decode_sound_data("jump.ogg", data.to_vec()).expect("short ogg routes");
    assert!(matches!(
        short.payload,
        SoundPayload::Encoded {
            mime: "audio/ogg",
            ..
        }
    ));

    // The same stream with its last granule position set to 31 s at 44.1 kHz.
    let mut long = data.to_vec();
    let last_page = long
        .windows(4)
        .rposition(|window| window == b"OggS")
        .expect("fixture has pages");
    long[last_page + 6..last_page + 14].copy_from_slice(&(44_100_u64 * 31).to_le_bytes());
    let long = decode_sound_data("long.ogg", long).expect("long ogg routes");
    assert!(matches!(
        long.payload,
        SoundPayload::Streamed {
            mime: "audio/ogg",
            source: StreamedAudioSource::Bytes(_)
        }
    ));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn first_frame_mp3_estimate_routes_early_without_scanning() {
    let data = include_bytes!("../../../examples/assets/komiku-poupi-adventures/adventure.mp3");
    let (sound, diagnostics) = route_mp3_with_diagnostics("adventure.mp3", data.to_vec())
        .expect("long MP3 should route from the early hint");

    assert!(matches!(sound.payload, SoundPayload::Streamed { .. }));
    assert_eq!(diagnostics.scanned_frames, 0);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn valid_low_first_estimate_mp3_routes_by_its_frame_count() {
    // The first frame's bitrate says about 2 s; the frames hold more than
    // 40 s. Routing counts them and streams without decoding anything.
    let bytes = valid_vbr_equivalent_mp3();
    let original_len = bytes.len();

    let (sound, diagnostics) = route_mp3_with_diagnostics("low-first-estimate-vbr.mp3", bytes)
        .expect("valid over-budget MP3 should route to streaming");
    let SoundPayload::Streamed {
        source: StreamedAudioSource::Bytes(streamed_bytes),
        mime,
    } = sound.payload
    else {
        panic!("expected streamed MP3 payload");
    };

    let sample_limit = (8_000 * RESIDENT_MAX_SECONDS as usize)
        .min(RESIDENT_MAX_I16_BYTES / std::mem::size_of::<i16>());
    let first_frame_estimated_seconds = original_len * 8 / 160_000;
    assert_eq!(mime, "audio/mpeg");
    assert_eq!(streamed_bytes.len(), original_len);
    assert_eq!(std::sync::Arc::strong_count(&streamed_bytes), 1);
    assert!(first_frame_estimated_seconds < RESIDENT_MAX_SECONDS as usize);
    assert!(VBR_EQUIVALENT_FRAME_COUNT * MP3_SAMPLES_PER_FRAME > sample_limit * 4 / 3);
    assert_eq!(diagnostics.scanned_frames, VBR_EQUIVALENT_FRAME_COUNT);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn an_mp3_at_the_resident_budget_stays_resident_and_one_frame_more_streams() {
    // 8 kHz mono, 576 samples a frame: the budget is 240,000 samples.
    let budget_frames = 8_000 * RESIDENT_MAX_SECONDS as usize / MP3_SAMPLES_PER_FRAME;
    let (fits, _) =
        route_mp3_with_diagnostics("fits.mp3", valid_mp3_with_frame_count(budget_frames))
            .expect("MP3 at the budget routes");
    assert!(matches!(
        fits.payload,
        SoundPayload::Encoded {
            mime: "audio/mpeg",
            ..
        }
    ));
    let (over, _) =
        route_mp3_with_diagnostics("over.mp3", valid_mp3_with_frame_count(budget_frames + 1))
            .expect("MP3 over the budget routes");
    assert!(matches!(
        over.payload,
        SoundPayload::Streamed {
            mime: "audio/mpeg",
            ..
        }
    ));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn short_mp3_with_recognized_metadata_stays_resident_without_its_tags() {
    let frame_count = 8;
    let bytes = with_recognized_mp3_metadata(valid_mp3_with_frame_count(frame_count));

    let (sound, diagnostics) = route_mp3_with_diagnostics("tagged-short.mp3", bytes)
        .expect("recognized metadata must not make a short MP3 fail or stream");
    let SoundPayload::Encoded { bytes, .. } = sound.payload else {
        panic!("short tagged MP3 should remain resident");
    };

    assert_eq!(diagnostics.scanned_frames, frame_count);
    assert_eq!(bytes, valid_mp3_with_frame_count(frame_count));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn one_frame_mp3_with_zero_ended_payload_stays_resident() {
    let (sound, diagnostics) =
        route_mp3_with_diagnostics("zero-ended-frame.mp3", valid_mp3_with_frame_count(1))
            .expect("zeros inside the final frame must remain part of that frame");
    let SoundPayload::Encoded { bytes, .. } = sound.payload else {
        panic!("one-frame MP3 should remain resident");
    };

    assert_eq!(diagnostics.scanned_frames, 1);
    assert_eq!(bytes, valid_mp3_with_frame_count(1));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn zero_only_mp3_padding_after_complete_frame_is_accepted() {
    let frame_count = 3;
    let mut bytes = valid_mp3_with_frame_count(frame_count);
    bytes.extend_from_slice(&[0_u8; 64]);

    let (sound, diagnostics) = route_mp3_with_diagnostics("zero-padded.mp3", bytes)
        .expect("zero padding after a complete MP3 frame should be accepted");
    let SoundPayload::Encoded { bytes, .. } = sound.payload else {
        panic!("short zero-padded MP3 should remain resident");
    };

    assert_eq!(diagnostics.scanned_frames, frame_count);
    assert_eq!(bytes, valid_mp3_with_frame_count(frame_count));
    assert!(diagnostics.damage.is_empty());
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn malformed_trailing_mp3_tag_is_a_load_error() {
    let mut bytes = valid_mp3_with_frame_count(3);
    let mut malformed_ape_footer = [0_u8; 32];
    malformed_ape_footer[..8].copy_from_slice(b"APETAGEX");
    malformed_ape_footer[8..12].copy_from_slice(&2_000_u32.to_le_bytes());
    malformed_ape_footer[12..16].copy_from_slice(&1_u32.to_le_bytes());
    bytes.extend_from_slice(&malformed_ape_footer);
    bytes.extend_from_slice(&[0_u8; 64]);

    let error = decode_sound_data("malformed-suffix.mp3", bytes)
        .expect_err("malformed fixed-end APEv2 metadata must fail")
        .to_string();

    assert!(error.contains("malformed-suffix.mp3"));
    assert!(error.contains("invalid trailing APEv2 tag"));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn malformed_mp3_before_routing_boundary_is_a_load_error() {
    let mut truncated_first_frame = valid_vbr_equivalent_mp3();
    truncated_first_frame.truncate(HIGH_BITRATE_FRAME_BYTES - 1);

    let error = decode_sound_data("broken-before-boundary.mp3", truncated_first_frame)
        .expect_err("truncated first frame must fail before streaming is selected")
        .to_string();

    assert!(error.contains("broken-before-boundary.mp3"));
    assert!(error.contains("no MP3 audio frame found"));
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

#[cfg(not(target_arch = "wasm32"))]
const MP3_SAMPLES_PER_FRAME: usize = 576;
#[cfg(not(target_arch = "wasm32"))]
const HIGH_BITRATE_FRAME_BYTES: usize = 1_440;
#[cfg(not(target_arch = "wasm32"))]
const VBR_EQUIVALENT_FRAME_COUNT: usize = 562;
#[cfg(not(target_arch = "wasm32"))]
const LOW_BITRATE_FRAME: [u8; 72] = [
    0xff, 0xe3, 0x18, 0xc4, 0x00, 0x0b, 0xb0, 0x02, 0xc5, 0xb9, 0x43, 0x00, 0x02, 0x40, 0xb8, 0x00,
    0x03, 0x70, 0x01, 0xf0, 0x7c, 0x1f, 0xc4, 0x10, 0x7c, 0x1f, 0x04, 0x01, 0x08, 0x63, 0x07, 0xcf,
    0xe2, 0x00, 0xc7, 0xff, 0xff, 0xff, 0xff, 0xd1, 0xef, 0xe8, 0xc1, 0x00, 0x40, 0x1f, 0x07, 0xc1,
    0xf0, 0x7c, 0x1c, 0x04, 0x01, 0x00, 0x40, 0x10, 0x07, 0xc1, 0xf0, 0x7d, 0x08, 0x40, 0x84, 0x0f,
    0xb3, 0x5a, 0x4e, 0x66, 0xe3, 0xff, 0xf1, 0xff,
];

#[cfg(not(target_arch = "wasm32"))]
fn valid_vbr_equivalent_mp3() -> Vec<u8> {
    valid_mp3_with_frame_count(VBR_EQUIVALENT_FRAME_COUNT)
}

#[cfg(not(target_arch = "wasm32"))]
fn valid_mp3_with_frame_count(frame_count: usize) -> Vec<u8> {
    // One self-contained MPEG-2.5 Layer III mono frame generated by FFmpeg's
    // libmp3lame encoder at 8 kHz / 8 kbps. Repeating that frame is valid; the
    // first copy is expanded with ancillary zero bytes and marked 160 kbps so
    // a first-frame bitrate estimate predicts only ~2 seconds while the 562
    // decoded frames contain more than 40 seconds of audio.
    let mut high_bitrate_frame = vec![0; HIGH_BITRATE_FRAME_BYTES];
    high_bitrate_frame[..LOW_BITRATE_FRAME.len()].copy_from_slice(&LOW_BITRATE_FRAME);
    high_bitrate_frame[2] = 0xe8;

    assert!(frame_count > 0);
    let mut bytes =
        Vec::with_capacity(HIGH_BITRATE_FRAME_BYTES + (frame_count - 1) * LOW_BITRATE_FRAME.len());
    bytes.extend_from_slice(&high_bitrate_frame);
    for _ in 1..frame_count {
        bytes.extend_from_slice(&LOW_BITRATE_FRAME);
    }
    bytes
}

#[cfg(not(target_arch = "wasm32"))]
fn with_recognized_mp3_metadata(audio: Vec<u8>) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"ID3\x04\x00\x00\x00\x00\x00\x04");
    bytes.extend_from_slice(b"test");
    bytes.extend(audio);

    let mut ape_footer = [0_u8; 32];
    ape_footer[..8].copy_from_slice(b"APETAGEX");
    ape_footer[8..12].copy_from_slice(&2_000_u32.to_le_bytes());
    ape_footer[12..16].copy_from_slice(&32_u32.to_le_bytes());
    bytes.extend_from_slice(&ape_footer);

    let mut id3v1 = [b' '; 128];
    id3v1[..3].copy_from_slice(b"TAG");
    id3v1[127] = 1;
    bytes.extend_from_slice(&id3v1);
    bytes.extend_from_slice(&[0_u8; 64]);
    bytes
}

#[test]
fn integer_wav_widths_normalize_to_i16_full_scale() {
    for (bits, values) in [
        (8, vec![-128, 0, 127]),
        (16, vec![-32768, 0, 32512]),
        (24, vec![-8388608, 0, 8323072]),
    ] {
        let mut bytes = std::io::Cursor::new(Vec::new());
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 8000,
            bits_per_sample: bits,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::new(&mut bytes, spec).unwrap();
        for value in values {
            writer.write_sample(value).unwrap();
        }
        writer.finalize().unwrap();
        let sound = decode_sound_data("width.wav", bytes.into_inner()).unwrap();
        let SoundPayload::Pcm(pcm) = sound.payload else {
            panic!("expected PCM")
        };
        assert_eq!(pcm.samples, [-32768, 0, 32512], "{bits}-bit WAV");
    }
}

/// OGG shapes the routing must tell apart, and whether `main` streamed each
/// on the web host (checked by running `main`'s `route_ogg` on them).
fn ogg_shapes() -> Vec<(&'static str, Vec<u8>, bool)> {
    const JUMP: &[u8] =
        include_bytes!("../../../examples/assets/kenney-new-platformer-pack/sounds/sfx_jump.ogg");
    const EXCERPT: &[u8] =
        include_bytes!("../../../examples/assets/audio-formats/komiku-adventure-excerpt.ogg");
    const LONG: &[u8] =
        include_bytes!("../../../examples/assets/audio-formats/komiku-adventure-31s-8000-mono.ogg");
    let text = |bytes: &[u8]| [bytes, &[b'x'; 70 * 1024][..]].concat();
    let mut long_granule = JUMP.to_vec();
    let last_page = long_granule
        .windows(4)
        .rposition(|window| window == b"OggS")
        .unwrap();
    long_granule[last_page + 6..last_page + 14].copy_from_slice(&(44_100_u64 * 31).to_le_bytes());
    let mut chain = Vec::new();
    for link in 0..11_u32 {
        let mut excerpt = EXCERPT.to_vec();
        let mut at = 0;
        while at + 27 <= excerpt.len() && &excerpt[at..at + 4] == b"OggS" {
            excerpt[at + 14..at + 18].copy_from_slice(&(0x5eed_0000 + link).to_le_bytes());
            let segments = usize::from(excerpt[at + 26]);
            let body: usize = excerpt[at + 27..at + 27 + segments]
                .iter()
                .map(|size| usize::from(*size))
                .sum();
            at += 27 + segments + body;
        }
        // Checksums are left stale: routing reads headers only.
        chain.extend_from_slice(&excerpt);
    }
    vec![
        ("jump", JUMP.to_vec(), false),
        ("jump cut short", JUMP[..JUMP.len() - 10].to_vec(), false),
        ("jump with text", text(JUMP), false),
        ("jump twice", [JUMP, JUMP].concat(), false),
        ("jump saying 31 s", long_granule, true),
        ("excerpt", EXCERPT.to_vec(), false),
        ("31 s", LONG.to_vec(), true),
        ("31 s with text", text(LONG), false),
        ("33 s chain", chain, false),
    ]
}

#[test]
fn ogg_routes_on_the_web_host_as_on_main() {
    use crate::audio_decode::{route_ogg_for, OggDecoder};
    for (name, bytes, streamed_on_main) in ogg_shapes() {
        let sound = route_ogg_for(bytes, OggDecoder::Browser).unwrap();
        let streams = matches!(sound.payload, SoundPayload::Streamed { .. });
        assert_eq!(streams, streamed_on_main, "{name}");
    }
}

#[test]
fn ogg_routes_for_the_software_backend_by_what_its_pages_establish() {
    use crate::audio_decode::{route_ogg_for, OggDecoder};
    // Streamed besides what main streamed: the shapes whose length the walk
    // can't establish, and the chain whose links add up past the budget.
    let newly_streamed = ["jump cut short", "31 s with text", "33 s chain"];
    for (name, bytes, streamed_on_main) in ogg_shapes() {
        let sound = route_ogg_for(bytes, OggDecoder::Software).unwrap();
        let streams = matches!(sound.payload, SoundPayload::Streamed { .. });
        assert_eq!(
            streams,
            streamed_on_main || newly_streamed.contains(&name),
            "{name}"
        );
    }
}
