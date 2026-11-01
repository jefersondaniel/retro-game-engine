//! End-to-end post-routing corruption regression for the bounded MP3 worker.
//!
//! The fixture crosses core's resident budget before the damaged packets. A
//! clean prefix first proves that the worker can decode up to them. A pass
//! skips a few packets that fail to decode, so the damage runs longer than
//! `MAX_CONSECUTIVE_MP3_DECODE_ERRORS`.

use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use engine_core::{BackendSoundId, PlayParams, SoundPayload, StreamedAudioSource};

use super::super::{MixFormat, StreamWorkerReaper, StreamedSound};
use super::retirement;
use crate::diagnostics::StreamDiagnosticsRecorder;

#[test]
fn streamed_corruption_surfaces_as_worker_diagnostic() {
    let mut bytes = valid_vbr_equivalent_mp3();
    let corrupt_frame = 500;
    assert!(corrupt_frame * 576 > 8_000 * 30);
    let corrupt_offset = HIGH_BITRATE_FRAME_BYTES + (corrupt_frame - 1) * LOW_BITRATE_FRAME.len();
    assert_eq!(
        decode_stream(Arc::from(&bytes[..corrupt_offset])),
        (None, 0)
    );

    // Damage every frame's data after its header, past the skip limit.
    for frame in 0..40 {
        let frame_offset = corrupt_offset + frame * LOW_BITRATE_FRAME.len();
        bytes[frame_offset + 4..frame_offset + LOW_BITRATE_FRAME.len()].fill(0xff);
    }
    let routed = engine_core::decode_sound_data("post-boundary-corruption.mp3", bytes)
        .expect("routing must stop before the post-budget corruption");
    let SoundPayload::Streamed {
        source: StreamedAudioSource::Bytes(bytes),
        mime: "audio/mpeg",
    } = routed.payload
    else {
        panic!("over-budget MP3 must route to streaming");
    };
    let (error, errors) = decode_stream(bytes);
    assert!(error.unwrap().contains("streamed MP3 packets in a row"));
    assert_eq!(errors, 1);
}

fn decode_stream(bytes: Arc<[u8]>) -> (Option<String>, u64) {
    let diagnostics = StreamDiagnosticsRecorder::default();
    let reader = diagnostics.reader();
    let sound = StreamedSound::mp3(bytes, diagnostics);
    let mut playback = sound
        .play(BackendSoundId::new(2), PlayParams::default(), 0)
        .unwrap();
    let format = MixFormat {
        sample_rate: 8_000,
        channels: 1,
    };
    let mut output = [0; 4_096];
    let deadline = Instant::now() + Duration::from_secs(5);
    while !playback.mix_into(&mut output, format) {
        assert!(Instant::now() < deadline, "stream did not finish");
        thread::yield_now();
    }
    let error = playback.failure_message().map(str::to_owned);
    let mut reaper = StreamWorkerReaper::start().unwrap();
    assert!(reaper.retire_blocking(retirement(playback)).is_ok());
    reaper.shutdown();
    (error, reader.snapshot().stream_errors)
}

const HIGH_BITRATE_FRAME_BYTES: usize = 1_440;
const LOW_BITRATE_FRAME: [u8; 72] = [
    0xff, 0xe3, 0x18, 0xc4, 0x00, 0x0b, 0xb0, 0x02, 0xc5, 0xb9, 0x43, 0x00, 0x02, 0x40, 0xb8, 0x00,
    0x03, 0x70, 0x01, 0xf0, 0x7c, 0x1f, 0xc4, 0x10, 0x7c, 0x1f, 0x04, 0x01, 0x08, 0x63, 0x07, 0xcf,
    0xe2, 0x00, 0xc7, 0xff, 0xff, 0xff, 0xff, 0xd1, 0xef, 0xe8, 0xc1, 0x00, 0x40, 0x1f, 0x07, 0xc1,
    0xf0, 0x7c, 0x1c, 0x04, 0x01, 0x00, 0x40, 0x10, 0x07, 0xc1, 0xf0, 0x7d, 0x08, 0x40, 0x84, 0x0f,
    0xb3, 0x5a, 0x4e, 0x66, 0xe3, 0xff, 0xf1, 0xff,
];

fn valid_vbr_equivalent_mp3() -> Vec<u8> {
    let mut bytes = vec![0; HIGH_BITRATE_FRAME_BYTES];
    bytes[..LOW_BITRATE_FRAME.len()].copy_from_slice(&LOW_BITRATE_FRAME);
    bytes[2] = 0xe8;
    for _ in 1..562 {
        bytes.extend_from_slice(&LOW_BITRATE_FRAME);
    }
    bytes
}
