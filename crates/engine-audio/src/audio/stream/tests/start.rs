//! The start of a streamed sound: the first fill that finds audio must not
//! play a first short chunk and then fall silent until the decoder's next
//! chunk arrives a fill later.
//!
//! The streams here follow what the workers send (measured with the
//! `chunks` bench): an OGG stream starts with 128 then 576 frames (the
//! short block before the first long one), an MP3 stream with 47 (the first
//! frame after the decoder delay is trimmed); later chunks are 1,024 or
//! 1,152 frames. Fills are a host frame of 800 frames at 48 kHz.

use engine_core::PlayParams;

use super::super::{MixFormat, StreamedPlayback};
use super::synthetic;

const FORMAT: MixFormat = MixFormat {
    sample_rate: 48_000,
    channels: 2,
};
const SOURCE_RATE: u32 = 44_100;
const FILL_FRAMES: usize = 800;
/// One second of fills at 60 a second.
const FILLS_IN_A_SECOND: usize = 60;
const LONG_CHUNK_FRAMES: usize = 1_024;

/// Stereo frames that are never silent.
fn audible(frames: usize, offset: usize) -> Vec<i16> {
    (0..frames * 2)
        .map(|index| 1_000 + ((offset * 2 + index) % 997) as i16)
        .collect()
}

/// Mixes `fills` host frames, sending the chunks `arrivals` gives for each
/// fill before it (and long chunks to keep the stream ahead once they run
/// out), and returns the output frames as left samples.
fn play(
    playback: &mut StreamedPlayback,
    transport: &super::super::worker::SyntheticStreamTransport,
    arrivals: &[&[usize]],
    fills: usize,
) -> Vec<i32> {
    let mut sent = 0;
    let mut left = Vec::with_capacity(fills * FILL_FRAMES);
    for fill in 0..fills {
        match arrivals.get(fill) {
            Some(chunks) => {
                for &frames in *chunks {
                    transport.chunk(SOURCE_RATE, 2, audible(frames, sent));
                    sent += frames;
                }
            }
            // Keep about two fills queued, as a decoder ahead of playback.
            None if playback.available_frames() < 2 * FILL_FRAMES => {
                transport.chunk(SOURCE_RATE, 2, audible(LONG_CHUNK_FRAMES, sent));
                sent += LONG_CHUNK_FRAMES;
            }
            None => {}
        }
        let mut output = vec![0_i32; FILL_FRAMES * 2];
        playback.mix_into(&mut output, FORMAT);
        left.extend(output.chunks_exact(2).map(|frame| frame[0]));
        while transport.recycled.try_recv().is_ok() {}
    }
    left
}

/// The silent frames after the first audible one, as (first frame, length)
/// runs.
fn gaps_after_the_first_sound(left: &[i32]) -> Vec<(usize, usize)> {
    let Some(first) = left.iter().position(|sample| *sample != 0) else {
        return vec![(0, left.len())];
    };
    let mut gaps = Vec::new();
    let mut index = first;
    while index < left.len() {
        if left[index] == 0 {
            let start = index;
            while index < left.len() && left[index] == 0 {
                index += 1;
            }
            gaps.push((start, index - start));
        } else {
            index += 1;
        }
    }
    gaps
}

#[test]
fn a_stream_whose_first_chunk_is_short_sounds_without_a_gap() {
    let mut gapped = Vec::new();
    for (name, arrivals) in [
        // OGG: 128 frames by the first fill, the next two by the second.
        ("ogg", &[&[128][..], &[576, 1_024]][..]),
        // OGG: the first two chunks (704 frames) by the first fill.
        ("ogg, two chunks", &[&[128, 576][..], &[1_024]][..]),
        // MP3: 47 frames by the first fill.
        ("mp3", &[&[47][..], &[1_152]][..]),
    ] {
        let (mut playback, transport) = synthetic(PlayParams::default());
        let left = play(&mut playback, &transport, arrivals, FILLS_IN_A_SECOND);
        let gaps = gaps_after_the_first_sound(&left);
        if !gaps.is_empty() {
            gapped.push((name, gaps));
        }
    }
    assert_eq!(
        gapped,
        [],
        "silent runs (first frame, frames) after the first sound"
    );
}
