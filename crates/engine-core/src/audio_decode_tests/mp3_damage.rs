//! Damaged MP3 files that players play through, and the damage that still
//! fails a load. See `audio_decode/mp3_frames.rs` for the rules.

use super::{
    valid_mp3_with_frame_count, HIGH_BITRATE_FRAME_BYTES, LOW_BITRATE_FRAME, MP3_SAMPLES_PER_FRAME,
};
use crate::audio_decode::{decode_or_stream_mp3_with_diagnostics, Mp3Damage};
use crate::{decode_sound_data, DecodedPcm, SoundPayload};

/// Decodes a short MP3 that must stay resident.
fn decode_resident(name: &str, bytes: Vec<u8>) -> (DecodedPcm, usize, Mp3Damage) {
    let (sound, diagnostics) = decode_or_stream_mp3_with_diagnostics(name, bytes)
        .unwrap_or_else(|error| panic!("{name} should decode: {error:#}"));
    let SoundPayload::Pcm(pcm) = sound.payload else {
        panic!("{name} should stay resident");
    };
    (pcm, diagnostics.decoded_frames, diagnostics.damage)
}

fn low_bitrate_frames(count: usize) -> Vec<u8> {
    LOW_BITRATE_FRAME.repeat(count)
}

#[test]
fn trailing_text_after_the_last_frame_is_ignored() {
    let text = b"<br />\n<b>Warning</b>: text appended by a download<br />\n";
    let mut bytes = valid_mp3_with_frame_count(3);
    bytes.extend_from_slice(text);

    let (pcm, decoded_frames, damage) = decode_resident("trailing-text.mp3", bytes);

    assert_eq!(decoded_frames, 3);
    assert_eq!(pcm.samples.len(), 3 * MP3_SAMPLES_PER_FRAME);
    assert_eq!(
        damage,
        Mp3Damage {
            trailing_bytes: text.len(),
            ..Mp3Damage::default()
        }
    );
}

#[test]
fn a_final_frame_cut_short_is_dropped() {
    let mut bytes = valid_mp3_with_frame_count(3);
    bytes.extend_from_slice(&LOW_BITRATE_FRAME[..36]);

    let (pcm, decoded_frames, damage) = decode_resident("cut-short.mp3", bytes);

    assert_eq!(decoded_frames, 3);
    assert_eq!(pcm.samples.len(), 3 * MP3_SAMPLES_PER_FRAME);
    assert_eq!(damage.trailing_bytes, 36);
}

#[test]
fn bytes_between_frames_are_skipped() {
    let mut bytes = valid_mp3_with_frame_count(12);
    let corruption_offset = HIGH_BITRATE_FRAME_BYTES + 4 * LOW_BITRATE_FRAME.len();
    bytes.splice(corruption_offset..corruption_offset, [0x01, 0x02, 0x03]);

    let (pcm, decoded_frames, damage) = decode_resident("middle-corruption.mp3", bytes);

    assert_eq!(decoded_frames, 12);
    assert_eq!(pcm.samples.len(), 12 * MP3_SAMPLES_PER_FRAME);
    assert_eq!(damage.skipped_bytes, 3);
}

#[test]
fn a_false_sync_word_in_junk_is_skipped() {
    // A valid header whose next header, 72 bytes on, isn't there.
    let mut junk = b"junk".to_vec();
    junk.extend_from_slice(&LOW_BITRATE_FRAME[..4]);
    junk.extend_from_slice(b"more junk!");
    let mut bytes = valid_mp3_with_frame_count(3);
    bytes.extend_from_slice(&junk);
    bytes.extend_from_slice(&low_bitrate_frames(4));

    let (_pcm, decoded_frames, damage) = decode_resident("false-sync.mp3", bytes);

    assert_eq!(decoded_frames, 7);
    assert_eq!(damage.skipped_bytes, junk.len());
}

#[test]
fn a_layer_two_header_in_junk_is_skipped() {
    let junk = [
        b'j', b'u', b'n', b'k', 0xff, 0xfd, 0x90, 0x00, b'j', b'u', b'n', b'k',
    ];
    let mut bytes = valid_mp3_with_frame_count(3);
    bytes.extend_from_slice(&junk);
    bytes.extend_from_slice(&low_bitrate_frames(4));

    let (_pcm, decoded_frames, damage) = decode_resident("layer-two-junk.mp3", bytes);

    assert_eq!(decoded_frames, 7);
    assert_eq!(damage.skipped_bytes, junk.len());
}

#[test]
fn an_id3v2_tag_inside_the_stream_is_skipped() {
    let mut bytes = valid_mp3_with_frame_count(3);
    bytes.extend_from_slice(b"ID3\x04\x00\x00\x00\x00\x00\x04test");
    bytes.extend_from_slice(&low_bitrate_frames(4));

    let (_pcm, decoded_frames, damage) = decode_resident("mid-stream-tag.mp3", bytes);

    assert_eq!(decoded_frames, 7);
    assert!(damage.is_empty());
}

#[test]
fn an_info_header_frame_is_not_decoded() {
    let mut info_frame = valid_mp3_with_frame_count(1);
    // MPEG-2.5 mono: 4 header bytes, 9 side info bytes, then the tag.
    info_frame[13..17].copy_from_slice(b"Info");
    let mut bytes = info_frame;
    bytes.extend_from_slice(&valid_mp3_with_frame_count(3));

    let (pcm, decoded_frames, damage) = decode_resident("info-frame.mp3", bytes);

    assert_eq!(decoded_frames, 3);
    assert_eq!(pcm.samples.len(), 3 * MP3_SAMPLES_PER_FRAME);
    assert!(damage.is_empty());
}

#[test]
fn a_frame_without_its_bit_reservoir_decodes_as_silence() {
    // main_data_begin points 5 bytes before the first frame, as in a file
    // cut from a longer stream. `puremp3` panics on this by itself.
    let mut bytes = valid_mp3_with_frame_count(3);
    bytes[4] = 5;

    let (pcm, decoded_frames, damage) = decode_resident("cut-from-stream.mp3", bytes);

    assert_eq!(decoded_frames, 3);
    assert_eq!(damage.muted_frames, 1);
    assert!(pcm.samples[..MP3_SAMPLES_PER_FRAME]
        .iter()
        .all(|sample| *sample == 0));
}

#[test]
fn a_sample_rate_change_between_frames_is_a_load_error() {
    // The same frame relabelled 11,025 Hz, which makes it 52 bytes long.
    let mut other_rate_frame = LOW_BITRATE_FRAME[..52].to_vec();
    other_rate_frame[2] = 0x10;
    let mut bytes = valid_mp3_with_frame_count(3);
    for _ in 0..4 {
        bytes.extend_from_slice(&other_rate_frame);
    }

    let error = decode_sound_data("rate-change.mp3", bytes)
        .expect_err("a format change between frames must fail")
        .to_string();

    assert!(error.contains("rate-change.mp3"));
    assert!(error.contains("audio format changed between frames"));
}

#[test]
fn bytes_without_a_frame_are_a_load_error() {
    let error = decode_sound_data("not-audio.mp3", b"this is not an MP3 file".to_vec())
        .expect_err("a file without frames must fail")
        .to_string();

    assert!(error.contains("not-audio.mp3"));
    assert!(error.contains("no MP3 audio frame found"));
}
