//! Resident MP3 decodes compared with a reference decoder's output.
//!
//! Each fixture is a short excerpt encoded with LAME (through FFmpeg), so it
//! starts with an Info frame whose LAME extension gives the encoder delay and
//! padding. The reference is FFmpeg 7.1's own decode of the same file
//! (`ffmpeg -i <file>.mp3 -bitexact <file>.ffmpeg.wav`), which drops the
//! delay and padding as gapless players do. A decoder may round its last bit
//! differently, so the samples may differ by at most
//! [`LARGEST_ROUNDING_DIFFERENCE`]; the length and the alignment may not
//! differ at all.

use crate::{decode_sound_data, DecodedPcm, SoundPayload};

/// The largest difference allowed from the reference: one step of the last
/// bit, from rounding where the reference truncates or the other way round.
const LARGEST_ROUNDING_DIFFERENCE: i32 = 1;

/// Decodes `mp3` as the built-in loader does and compares it with `reference`.
fn assert_matches_reference(name: &str, mp3: &[u8], reference: &[u8]) {
    let sound = decode_sound_data(name, mp3.to_vec())
        .unwrap_or_else(|error| panic!("{name} should decode: {error:#}"));
    let SoundPayload::Pcm(decoded) = sound.payload else {
        panic!("{name} should stay resident");
    };
    let expected = read_reference(reference);
    assert_eq!(
        (decoded.sample_rate, decoded.channels),
        (expected.sample_rate, expected.channels),
        "{name}: format"
    );
    let channels = usize::from(expected.channels);
    let differing: Vec<(usize, i32)> = decoded
        .samples
        .iter()
        .zip(&expected.samples)
        .enumerate()
        .map(|(index, (decoded, expected))| (index, (*decoded as i32 - *expected as i32).abs()))
        .filter(|(_, difference)| *difference > LARGEST_ROUNDING_DIFFERENCE)
        .collect();
    let largest = differing.iter().map(|(_, difference)| *difference).max();
    assert_eq!(
        decoded.samples.len() / channels,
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

fn read_reference(bytes: &[u8]) -> DecodedPcm {
    let mut reader = hound::WavReader::new(std::io::Cursor::new(bytes)).expect("reference WAV");
    let spec = reader.spec();
    let samples = reader
        .samples::<i16>()
        .collect::<Result<Vec<_>, _>>()
        .expect("reference samples");
    DecodedPcm::new(spec.sample_rate, spec.channels, samples).expect("reference PCM")
}

#[test]
fn a_joint_stereo_mp3_decodes_as_the_reference_does() {
    assert_matches_reference(
        "komiku-adventure-excerpt-128k.mp3",
        include_bytes!(
            "../../../../examples/assets/audio-formats/komiku-adventure-excerpt-128k.mp3"
        ),
        include_bytes!(
            "../../../../examples/assets/audio-formats/komiku-adventure-excerpt-128k.ffmpeg.wav"
        ),
    );
}

#[test]
fn an_mpeg2_mono_mp3_decodes_as_the_reference_does() {
    assert_matches_reference(
        "komiku-adventure-excerpt-22050-mono.mp3",
        include_bytes!(
            "../../../../examples/assets/audio-formats/komiku-adventure-excerpt-22050-mono.mp3"
        ),
        include_bytes!(
            "../../../../examples/assets/audio-formats/komiku-adventure-excerpt-22050-mono.ffmpeg.wav"
        ),
    );
}
