//! MP3 decodes compared with a reference decoder's output: resident, through
//! the loader's routing and the backend's decode; the streamed passes are
//! compared with the same references in `stream/codecs.rs`.
//!
//! Each fixture is a short excerpt encoded with LAME (through FFmpeg), so it
//! starts with an Info frame whose LAME extension gives the encoder delay and
//! padding. The reference is FFmpeg 7.1's own decode of the same file
//! (`ffmpeg -i <file>.mp3 -bitexact <file>.ffmpeg.wav`), which drops the
//! delay and padding as gapless players do. A decoder may round its last bit
//! differently, so the samples may differ by at most
//! [`LARGEST_ROUNDING_DIFFERENCE`]; the length and the alignment may not
//! differ at all.

use std::sync::atomic::AtomicBool;

use engine_core::{decode_sound_data, SoundPayload};

use super::decode_mp3;

/// The largest difference allowed from the reference: one step of the last
/// bit, from rounding where the reference truncates or the other way round.
const LARGEST_ROUNDING_DIFFERENCE: i32 = 1;

pub(in crate::audio) const JOINT_STEREO_MP3: &[u8] = include_bytes!(
    "../../../../../examples/assets/audio-formats/komiku-adventure-excerpt-128k.mp3"
);
pub(in crate::audio) const JOINT_STEREO_REFERENCE: &[u8] = include_bytes!(
    "../../../../../examples/assets/audio-formats/komiku-adventure-excerpt-128k.ffmpeg.wav"
);
pub(in crate::audio) const MPEG2_MONO_MP3: &[u8] = include_bytes!(
    "../../../../../examples/assets/audio-formats/komiku-adventure-excerpt-22050-mono.mp3"
);
pub(in crate::audio) const MPEG2_MONO_REFERENCE: &[u8] = include_bytes!(
    "../../../../../examples/assets/audio-formats/komiku-adventure-excerpt-22050-mono.ffmpeg.wav"
);

pub(in crate::audio) const UNTAGGED_VBR_MP3: &[u8] = include_bytes!(
    "../../../../../examples/assets/audio-formats/komiku-adventure-excerpt-vbr-untagged.mp3"
);
pub(in crate::audio) const UNTAGGED_VBR_REFERENCE: &[u8] = include_bytes!(
    "../../../../../examples/assets/audio-formats/komiku-adventure-excerpt-vbr-untagged.ffmpeg.wav"
);

/// A 16-bit PCM WAV's sample rate, channels and samples.
pub(in crate::audio) struct Reference {
    pub(in crate::audio) sample_rate: u32,
    pub(in crate::audio) channels: u16,
    pub(in crate::audio) samples: Vec<i16>,
}

/// Reads the `fmt ` and `data` chunks of a 16-bit PCM WAV.
pub(in crate::audio) fn read_reference(bytes: &[u8]) -> Reference {
    assert_eq!(&bytes[..4], b"RIFF");
    assert_eq!(&bytes[8..12], b"WAVE");
    let mut at = 12;
    let mut format = None;
    while at + 8 <= bytes.len() {
        let id = &bytes[at..at + 4];
        let size = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
        let body = &bytes[at + 8..at + 8 + size];
        match id {
            b"fmt " => {
                let channels = u16::from_le_bytes([body[2], body[3]]);
                let sample_rate = u32::from_le_bytes(body[4..8].try_into().unwrap());
                assert_eq!(u16::from_le_bytes([body[14], body[15]]), 16, "16-bit PCM");
                format = Some((sample_rate, channels));
            }
            b"data" => {
                let (sample_rate, channels) = format.expect("fmt before data");
                let samples = body
                    .chunks_exact(2)
                    .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
                    .collect();
                return Reference {
                    sample_rate,
                    channels,
                    samples,
                };
            }
            _ => {}
        }
        at += 8 + size + size % 2;
    }
    panic!("reference WAV has no data chunk");
}

/// Asserts `decoded` has the reference's length, and every sample within
/// [`LARGEST_ROUNDING_DIFFERENCE`] of it.
#[track_caller]
pub(in crate::audio) fn assert_matches_reference(
    name: &str,
    decoded: &[i16],
    channels: u16,
    expected: &Reference,
) {
    assert_eq!(channels, expected.channels, "{name}: channels");
    let channels = usize::from(channels);
    let differing: Vec<(usize, i32)> = decoded
        .iter()
        .zip(&expected.samples)
        .enumerate()
        .map(|(index, (decoded, expected))| (index, (*decoded as i32 - *expected as i32).abs()))
        .filter(|(_, difference)| *difference > LARGEST_ROUNDING_DIFFERENCE)
        .collect();
    let largest = differing.iter().map(|(_, difference)| *difference).max();
    assert_eq!(
        decoded.len() / channels,
        expected.samples.len() / channels,
        "{name}: frames decoded against the reference's (the encoder delay and padding are not \
         part of the sound); {} samples differ by more than {LARGEST_ROUNDING_DIFFERENCE} over \
         the common length, the largest by {largest:?}",
        differing.len()
    );
    assert!(
        differing.is_empty(),
        "{name}: {} of {} samples differ from the reference by more than \
         {LARGEST_ROUNDING_DIFFERENCE}, the largest by {largest:?}, the first at frame {}",
        differing.len(),
        expected.samples.len(),
        differing[0].0 / channels
    );
}

/// Routes `mp3` as the built-in loader does, decodes the resident payload as
/// the backend's decode worker does, and compares it with `reference`.
fn assert_resident_matches_reference(name: &str, mp3: &[u8], reference: &[u8]) {
    let sound = decode_sound_data(name, mp3.to_vec())
        .unwrap_or_else(|error| panic!("{name} should route: {error:#}"));
    let SoundPayload::Encoded {
        bytes,
        mime: "audio/mpeg",
    } = sound.payload
    else {
        panic!("{name} should stay resident");
    };
    let decoded = decode_mp3(bytes, &AtomicBool::new(false))
        .unwrap_or_else(|error| panic!("{name} should decode: {error:#}"));
    let expected = read_reference(reference);
    assert_eq!(decoded.sample_rate, expected.sample_rate, "{name}: rate");
    assert_matches_reference(name, &decoded.samples, decoded.channels, &expected);
}

#[test]
fn a_joint_stereo_mp3_decodes_as_the_reference_does() {
    assert_resident_matches_reference(
        "komiku-adventure-excerpt-128k.mp3",
        JOINT_STEREO_MP3,
        JOINT_STEREO_REFERENCE,
    );
}

#[test]
fn an_mpeg2_mono_mp3_decodes_as_the_reference_does() {
    assert_resident_matches_reference(
        "komiku-adventure-excerpt-22050-mono.mp3",
        MPEG2_MONO_MP3,
        MPEG2_MONO_REFERENCE,
    );
}

#[test]
fn an_mp3_without_a_gapless_header_decodes_every_frame_as_the_reference_does() {
    // No Xing, Info or LAME header: nothing says where the sound ends but
    // its last frame, and the reference decodes all 36 frames.
    assert_resident_matches_reference(
        "komiku-adventure-excerpt-vbr-untagged.mp3",
        UNTAGGED_VBR_MP3,
        UNTAGGED_VBR_REFERENCE,
    );
}

#[test]
fn a_gapless_header_with_a_wrong_frame_count_plays_every_frame() {
    // The excerpt's Info frame says 17 audio frames, as many as it holds; say
    // 14 instead, with the LAME tag's checksum cleared (0 means unchecked)
    // so the decoder still reads its delay and padding.
    /// Where the Info frame's frame count and the LAME tag's checksum sit
    /// in this file (MPEG-1 stereo: 4 header bytes, 32 of side info,
    /// "Info", flags, then the count; the LAME tag at 156).
    const FRAME_COUNT: std::ops::Range<usize> = 44..48;
    const LAME_CHECKSUM: std::ops::Range<usize> = 190..192;
    // Overstated (20) the same: the sound ends at its last frame either way.
    for stated in [14_u32, 20] {
        let mut understated = JOINT_STEREO_MP3.to_vec();
        assert_eq!(&understated[36..40], b"Info");
        assert_eq!(understated[FRAME_COUNT], 17_u32.to_be_bytes());
        understated[FRAME_COUNT].copy_from_slice(&stated.to_be_bytes());
        understated[LAME_CHECKSUM].fill(0);

        let sound = decode_sound_data("understated.mp3", understated).unwrap();
        let SoundPayload::Encoded { bytes, .. } = sound.payload else {
            panic!("the excerpt stays resident");
        };
        let decoded = decode_mp3(bytes, &AtomicBool::new(false)).unwrap();

        // Every frame after the start delay (the tag's 576 plus the decoder's
        // 529): the end padding the tag states can't be trusted once its count
        // is wrong, so the sound plays to the end of its last frame.
        let expected = read_reference(JOINT_STEREO_REFERENCE);
        let frames = decoded.samples.len() / 2;
        assert_eq!(frames, 17 * 1_152 - (576 + 529), "frames decoded");
        let common = expected.samples.len();
        assert_matches_reference(
            "understated",
            &decoded.samples[..common],
            decoded.channels,
            &expected,
        );
    }
}
