//! The start of a streamed sound: the first fill that finds audio must not
//! play a first short chunk and then fall silent until the decoder's next
//! chunk arrives a fill later.
//!
//! The streams here follow what the workers send (measured with the
//! `chunks` bench): an OGG stream starts with 128 then 576 frames (the
//! short block before the first long one), an MP3 stream with 47 (the first
//! frame after the decoder delay is trimmed); later chunks are 1,024 or
//! 1,152 frames. Fills are a host frame of 800 frames at 48 kHz.

use std::sync::Arc;

use engine_core::{
    AudioBackend, AudioConfig, BackendPlaybackEvent, BackendPlaybackId, BackendSoundId, PlayParams,
};

use super::super::worker::{MAX_STREAM_CHUNK_SAMPLES, MAX_STREAM_MESSAGES_PER_MIX};
use super::super::{MixFormat, StreamedPlayback, StreamedSound};
use super::synthetic;
use crate::audio::{SoftwareAudioBackend, SoftwarePlayback, SoftwareSound};
use crate::diagnostics::StreamDiagnosticsRecorder;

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

#[test]
fn a_stream_whose_first_chunks_are_all_short_sounds_without_a_gap() {
    // OGG short blocks: three 128-frame chunks by each of the first two
    // fills, 384 frames where a fill reads 736, then long chunks.
    let short: &[usize] = &[128, 128, 128];
    let (mut playback, transport) = synthetic(PlayParams::default());
    let left = play(
        &mut playback,
        &transport,
        &[short, short, &[1_024, 1_024]],
        FILLS_IN_A_SECOND,
    );
    assert_eq!(gaps_after_the_first_sound(&left), []);
    // It waited for two fills' chunks (768 frames), then began.
    let first = left.iter().position(|sample| *sample != 0);
    assert_eq!(first, Some(FILL_FRAMES));
}

/// Mixes one buffer of `frames` stereo frames; returns whether the voice
/// finished and how many frames sounded.
fn mix(playback: &mut StreamedPlayback, frames: usize) -> (bool, usize) {
    let mut output = vec![0_i32; frames * 2];
    let finished = playback.mix_into(&mut output, FORMAT);
    let audible = output.chunks_exact(2).filter(|frame| frame[0] != 0).count();
    (finished, audible)
}

#[test]
fn a_stream_shorter_than_a_fill_plays_once_it_ends() {
    // All of it and its end by the first fill: it plays at once.
    let (mut playback, transport) = synthetic(PlayParams::default());
    transport.chunk(SOURCE_RATE, 2, audible(300, 0));
    transport.end();
    let (finished, audible_frames) = mix(&mut playback, FILL_FRAMES);
    assert!(finished);
    assert_eq!(audible_frames, 327);

    // Its end a fill later: the first fill waits, the second plays it all
    // and finishes, the buffer on which the stream finished before.
    let (mut playback, transport) = synthetic(PlayParams::default());
    transport.chunk(SOURCE_RATE, 2, audible(300, 0));
    assert_eq!(mix(&mut playback, FILL_FRAMES), (false, 0));
    transport.end();
    assert_eq!(mix(&mut playback, FILL_FRAMES), (true, 327));
}

#[test]
fn a_fill_larger_than_the_ring_starts_once_the_ring_is_full() {
    // 12,000 frames at 48 kHz read 11,026 source frames; the ring holds
    // eight chunks of 1,152, 9,216 frames, and a mix drains four messages.
    let fill = 12_000;
    let chunk_frames = MAX_STREAM_CHUNK_SAMPLES / 2;
    let (mut playback, transport) = synthetic(PlayParams::default());
    for index in 0..2 * MAX_STREAM_MESSAGES_PER_MIX {
        transport.chunk(SOURCE_RATE, 2, audible(chunk_frames, index * chunk_frames));
    }
    assert_eq!(mix(&mut playback, fill), (false, 0));
    let (finished, audible_frames) = mix(&mut playback, fill);
    assert!(!finished);
    // The whole ring plays (the last frame held until more arrives).
    assert!(audible_frames > 9_216 * 48_000 / SOURCE_RATE as usize);
}

fn backend_with_synthetic_stream() -> (
    SoftwareAudioBackend,
    BackendPlaybackId,
    super::super::worker::SyntheticStreamTransport,
) {
    let mut backend = SoftwareAudioBackend::new(AudioConfig {
        sample_rate: FORMAT.sample_rate,
        channels: FORMAT.channels,
    })
    .expect("test backend");
    backend.sounds.insert(
        BackendSoundId::new(1),
        SoftwareSound::Streamed(StreamedSound::mp3(
            Arc::from([]),
            StreamDiagnosticsRecorder::default(),
        )),
    );
    let playback_id = BackendPlaybackId::new(7);
    let (playback, transport) = synthetic(PlayParams::default());
    backend.reserve_playback_scratch();
    backend
        .playbacks
        .insert(playback_id, SoftwarePlayback::Streamed(playback));
    (backend, playback_id, transport)
}

/// Fills one host frame; returns the left samples.
fn fill(backend: &mut SoftwareAudioBackend) -> Vec<i16> {
    let mut output = vec![0_i16; FILL_FRAMES * 2];
    backend.fill(&mut output);
    output.chunks_exact(2).map(|frame| frame[0]).collect()
}

#[test]
fn a_voice_paused_or_changed_while_waiting_starts_when_resumed_without_a_gap() {
    let (mut backend, playback_id, transport) = backend_with_synthetic_stream();
    transport.chunk(SOURCE_RATE, 2, audible(128, 0));
    assert!(fill(&mut backend).iter().all(|sample| *sample == 0));

    // Paused before its first audible frame: not mixed, nothing drained.
    backend.pause(playback_id).expect("pause");
    transport.chunk(SOURCE_RATE, 2, audible(576, 128));
    transport.chunk(SOURCE_RATE, 2, audible(1_024, 704));
    for _ in 0..3 {
        assert!(fill(&mut backend).iter().all(|sample| *sample == 0));
    }
    backend
        .set_params(playback_id, &PlayParams::default().volume(0.5))
        .expect("set params");
    backend
        .resume(playback_id, &PlayParams::default().volume(0.5))
        .expect("resume");

    let mut left = fill(&mut backend);
    for index in 0..10 {
        transport.chunk(SOURCE_RATE, 2, audible(1_024, 1_728 + index * 1_024));
        left.extend(fill(&mut backend));
        while transport.recycled.try_recv().is_ok() {}
    }
    let left: Vec<i32> = left.into_iter().map(i32::from).collect();
    assert_ne!(left[0], 0, "sounds on the first fill after the resume");
    assert_eq!(gaps_after_the_first_sound(&left), []);
    // At volume 0.5: the first frame is half the first source sample.
    assert_eq!(left[0], 500);
}

#[test]
fn a_short_streams_finished_event_arrives_after_the_buffer_that_plays_its_end() {
    let (mut backend, playback_id, transport) = backend_with_synthetic_stream();
    transport.chunk(SOURCE_RATE, 2, audible(300, 0));
    assert!(fill(&mut backend).iter().all(|sample| *sample == 0));
    assert!(backend.playback_events.is_empty());

    transport.end();
    let left = fill(&mut backend);
    assert_eq!(left.iter().filter(|sample| **sample != 0).count(), 327);
    assert_eq!(
        backend.playback_events.iter().collect::<Vec<_>>(),
        [&(playback_id, BackendPlaybackEvent::Finished)]
    );
    assert!(backend.playbacks.is_empty());
}

#[test]
fn the_threshold_follows_a_pitch_change_and_ignores_empty_buffers() {
    let (mut playback, transport) = synthetic(PlayParams::default());
    transport.chunk(SOURCE_RATE, 2, audible(1_024, 0));
    // An empty buffer mixes nothing and does not begin the voice.
    assert!(!playback.mix_into(&mut [], FORMAT));
    // At pitch 2 a fill reads 1,471 frames: 1,024 are not enough.
    playback.set_params(PlayParams::default().pitch(2.0));
    assert_eq!(mix(&mut playback, FILL_FRAMES), (false, 0));
    transport.chunk(SOURCE_RATE, 2, audible(1_024, 1_024));
    assert_eq!(mix(&mut playback, FILL_FRAMES), (false, FILL_FRAMES));
    // Begun, it does not wait again: 578 frames are left and a fill at
    // pitch 1 reads 736, so it plays them and holds the last frame, as an
    // underrun did before.
    playback.set_params(PlayParams::default());
    let (finished, audible_frames) = mix(&mut playback, FILL_FRAMES);
    assert!(!finished);
    assert!(audible_frames > 578 && audible_frames < FILL_FRAMES);
}
