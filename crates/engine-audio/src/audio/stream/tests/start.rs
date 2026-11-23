//! The start of a streamed sound: the first fill that finds audio must not
//! play a first short chunk and then fall silent until the decoder's next
//! chunk arrives a fill later.
//!
//! The streams here follow what the workers send (measured with the
//! `chunks` bench): an OGG stream starts with 128 then 576 frames (the
//! short block before the first long one), an MP3 stream with 47 (the first
//! frame after the decoder delay is trimmed); later chunks are 1,024 or
//! 1,152 frames. Fills are a host frame of 800 frames at 48 kHz.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use engine_core::{
    AudioBackend, AudioConfig, BackendPlaybackEvent, BackendPlaybackId, BackendSoundId, PlayParams,
};

use super::super::worker::{
    DecodePass, DecodePassOutcome, StreamWorker, StreamWorkerReaper, MAX_STREAM_CHUNK_SAMPLES,
    MAX_STREAM_MESSAGES_PER_MIX, STREAM_MESSAGE_CAPACITY,
};
use super::super::{MixFormat, StreamedPlayback, StreamedSound, MAX_START_WAIT_FILLS};
use super::{emit_driver_chunk, retirement, synthetic, MONO_FORMAT};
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
/// How long a test waits for a worker thread before it fails, far longer
/// than any scheduler holds a runnable thread back.
const WORKER_DEADLINE: Duration = Duration::from_secs(10);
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

#[test]
fn an_exact_fit_plays_at_once_and_a_fractional_end_waits_for_its_neighbour() {
    // Equal rates at pitch 1: an 800-frame fill reads frames 0 to 799 and
    // no neighbour after the last; 800 queued frames are enough.
    let (mut playback, transport) = synthetic(PlayParams::default());
    transport.chunk(FORMAT.sample_rate, 2, audible(FILL_FRAMES, 0));
    assert_eq!(mix(&mut playback, FILL_FRAMES), (false, FILL_FRAMES));

    // 44.1 kHz into 48 kHz: the last output frame lies at 734.08 and blends
    // frames 734 and 735, so 735 frames wait and 736 play.
    let (mut playback, transport) = synthetic(PlayParams::default());
    transport.chunk(SOURCE_RATE, 2, audible(735, 0));
    assert_eq!(mix(&mut playback, FILL_FRAMES), (false, 0));
    transport.chunk(SOURCE_RATE, 2, audible(1, 735));
    assert_eq!(mix(&mut playback, FILL_FRAMES), (false, FILL_FRAMES));

    // Pitch 2 at equal rates: the last of 800 frames reads 1,598 exactly,
    // so 1,598 frames wait and 1,599 play (the frame the last step passes
    // stays in the position until it arrives).
    let (mut playback, transport) = synthetic(PlayParams::default().pitch(2.0));
    transport.chunk(FORMAT.sample_rate, 2, audible(1_152, 0));
    transport.chunk(FORMAT.sample_rate, 2, audible(446, 1_152));
    assert_eq!(mix(&mut playback, FILL_FRAMES), (false, 0));
    transport.chunk(FORMAT.sample_rate, 2, audible(1, 1_598));
    assert_eq!(mix(&mut playback, FILL_FRAMES).1, FILL_FRAMES);
}

/// A looping stream on a real worker thread whose every pass sends
/// `chunks_per_pass` chunks of `samples` (mono) and restarts at once, with
/// no end message (a loop region of that many frames), and the number of
/// chunks the worker has sent so far.
fn looping_worker_stream(
    samples: Vec<i16>,
    chunks_per_pass: usize,
) -> (StreamedPlayback, Arc<AtomicUsize>) {
    let sent = Arc::new(AtomicUsize::new(0));
    let sent_by_the_driver = Arc::clone(&sent);
    let driver = Arc::new(move |pass: &DecodePass<'_>| {
        let mut outcome = Ok(DecodePassOutcome::Cancelled);
        for _ in 0..chunks_per_pass {
            outcome = emit_driver_chunk(
                pass.generation,
                pass.cancelled,
                pass.messages,
                pass.recycle,
                &samples,
            );
            if !matches!(outcome, Ok(DecodePassOutcome::EndOfFile { .. })) {
                return outcome;
            }
            sent_by_the_driver.fetch_add(1, Ordering::Release);
        }
        outcome
    });
    let worker = StreamWorker::start_with_driver(
        Arc::from([]),
        true,
        None,
        StreamDiagnosticsRecorder::default(),
        driver,
    )
    .expect("injected stream worker should start");
    let playback = StreamedPlayback::with_worker(
        BackendSoundId::new(1),
        PlayParams::default().looped(),
        0,
        worker,
    );
    (playback, sent)
}

/// Waits until the worker has filled its channel: `drained` messages taken
/// so far and `STREAM_MESSAGE_CAPACITY` more queued, so that each fill sees
/// a worker that is never behind whatever the scheduler did.
fn wait_for_a_full_channel(sent: &AtomicUsize, drained: usize) {
    let deadline = Instant::now() + WORKER_DEADLINE;
    while sent.load(Ordering::Acquire) < drained + STREAM_MESSAGE_CAPACITY {
        assert!(
            Instant::now() < deadline,
            "the worker sent nothing for 10 s"
        );
        thread::yield_now();
    }
}

/// Mono fills of `fill_frames` frames from a stream made by
/// `looping_worker_stream`, each mixed once the worker's channel is full,
/// concatenated; stops after the first audible fill when `until_audible`.
fn fills_of_a_looping_worker_stream(
    samples: Vec<i16>,
    chunks_per_pass: usize,
    fill_frames: usize,
    until_audible: bool,
) -> Vec<Vec<i32>> {
    let (mut playback, sent) = looping_worker_stream(samples, chunks_per_pass);
    let mut drained = 0;
    let mut fills = Vec::new();
    for _ in 0..FILLS_IN_A_SECOND {
        wait_for_a_full_channel(&sent, drained);
        let mut output = vec![0_i32; fill_frames];
        playback.mix_into(&mut output, MONO_FORMAT);
        drained += playback.messages_drained_last_mix;
        let audible = output.iter().any(|sample| *sample != 0);
        fills.push(output);
        if until_audible && audible {
            break;
        }
    }
    let mut reaper = StreamWorkerReaper::start().expect("stream reaper should start");
    assert!(reaper.retire_blocking(retirement(playback)).is_ok());
    reaper.shutdown();
    fills
}

/// The fill on which a looping stream whose passes are one chunk of
/// `frames_per_pass` frames first sounds, with a worker never behind.
fn first_audible_fill_of_short_passes(frames_per_pass: usize) -> Option<usize> {
    let fills =
        fills_of_a_looping_worker_stream(vec![1_000_i16; frames_per_pass], 1, FILL_FRAMES, true);
    fills
        .iter()
        .position(|output| output.iter().any(|sample| *sample != 0))
}

#[test]
fn a_loop_of_a_few_frames_sounds_within_a_few_fills() {
    // A fill drains at most four messages: one-frame passes never fill the
    // ring with a fill's worth (800 frames: 200 fills), so the voice must
    // stop waiting for one after a couple of fills (each fill is mixed
    // once the worker has filled its channel).
    const MOST_FILLS_BEFORE_THE_FIRST_SOUND: usize = MAX_START_WAIT_FILLS;
    for frames_per_pass in [1, 16] {
        let first = first_audible_fill_of_short_passes(frames_per_pass);
        assert!(
            first.is_some_and(|fill| fill <= MOST_FILLS_BEFORE_THE_FIRST_SOUND),
            "{frames_per_pass}-frame passes first sounded on fill {first:?}"
        );
    }
}

#[test]
fn a_withheld_start_moves_the_finished_event_to_the_fill_with_the_last_sample() {
    // Equal rates: 704 frames by fill 1, 256 and the end by fill 2. Without
    // the wait the voice played 704 then 256 and finished on fill 2; with
    // it, fill 1 waits, fill 2 plays 800, fill 3 plays the last 160 and
    // finishes there.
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
    let audible_in = |left: Vec<i16>| left.iter().filter(|sample| **sample != 0).count();

    transport.chunk(FORMAT.sample_rate, 2, audible(704, 0));
    assert_eq!(audible_in(fill(&mut backend)), 0);
    transport.chunk(FORMAT.sample_rate, 2, audible(256, 704));
    transport.end();
    assert_eq!(audible_in(fill(&mut backend)), FILL_FRAMES);
    assert!(backend.playback_events.is_empty());
    assert_eq!(audible_in(fill(&mut backend)), 160);
    assert_eq!(
        backend.playback_events.iter().collect::<Vec<_>>(),
        [&(playback_id, BackendPlaybackEvent::Finished)]
    );
}

/// A looping stream whose passes are four 128-frame chunks, from a real
/// worker that is never behind (each fill waits for a full channel), mixed
/// in 480-frame fills: each mix drains four messages, 512 frames, so no
/// fill may fall short, at the first loop boundary or later.
#[test]
fn a_looping_stream_keeps_four_chunks_a_mix_across_its_first_loop() {
    const CHUNKS_PER_PASS: usize = 4;
    const PASS_CHUNK_FRAMES: usize = 128;
    const LOOP_FILL_FRAMES: usize = 480;
    let samples: Vec<i16> = (0..PASS_CHUNK_FRAMES)
        .map(|index| 1_000 + index as i16)
        .collect();
    let fills = fills_of_a_looping_worker_stream(samples, CHUNKS_PER_PASS, LOOP_FILL_FRAMES, false);
    assert_eq!(gaps_after_the_first_sound(&fills.concat()), []);
}

#[test]
fn a_one_frame_loop_enabled_after_the_end_sounds_within_a_few_fills() {
    // The first pass queues a frame and its end; looping is switched on
    // before the first mix and the restarted passes send a frame each.
    let (mut playback, transport) = synthetic(PlayParams::default());
    transport.chunk(FORMAT.sample_rate, 2, audible(1, 0));
    transport.end();
    playback.set_params(PlayParams::default().looped());
    let mut first_audible = None;
    for fill in 0..FILLS_IN_A_SECOND {
        for _ in 0..MAX_STREAM_MESSAGES_PER_MIX {
            transport.chunk(FORMAT.sample_rate, 2, audible(1, 0));
        }
        if mix(&mut playback, FILL_FRAMES).1 > 0 {
            first_audible = Some(fill);
            break;
        }
        while transport.recycled.try_recv().is_ok() {}
    }
    assert!(
        first_audible.is_some_and(|fill| fill <= 2),
        "first sounded on fill {first_audible:?}"
    );
}

/// The left sample `audible` puts at source frame `frame`.
fn audible_left(frame: usize) -> i32 {
    audible(1, frame)[0] as i32
}

#[test]
fn a_start_at_pitch_two_leaves_the_next_fill_on_the_right_frame() {
    // An 800-frame fill at pitch 2 reads frames 0, 2, ... 1,598 and
    // steps to 1,600: with 1,599 frames it begins at once, and the frame
    // its last step passes beyond the ring stays in the position.
    let (mut playback, transport) = synthetic(PlayParams::default().pitch(2.0));
    transport.chunk(FORMAT.sample_rate, 2, audible(1_152, 0));
    transport.chunk(FORMAT.sample_rate, 2, audible(447, 1_152));
    let mut fills = Vec::new();
    for fill in 0..3 {
        if fill == 1 {
            transport.chunk(FORMAT.sample_rate, 2, audible(1_152, 1_599));
            transport.chunk(FORMAT.sample_rate, 2, audible(1_152, 2_751));
        }
        let mut output = vec![0_i32; FILL_FRAMES * 2];
        playback.mix_into(&mut output, FORMAT);
        fills.push(output);
    }
    let first = fills
        .iter()
        .position(|output| output[0] != 0)
        .expect("sounds");
    assert_eq!(fills[first][0], audible_left(0));
    assert_eq!(
        fills[first + 1][0],
        audible_left(2 * FILL_FRAMES),
        "fill after the first"
    );
}

/// What a fill of `output_frames` frames needs before a voice may begin,
/// found by mixing: the fewest queued frames for which the fill is the one
/// a ring with far more frames gives (same samples, and the same place in
/// the source after it: frames consumed plus position). Source frames alternate between two levels,
/// so a blend toward a missing neighbour shows. (A blend whose fraction is
/// too small to move a sample would not show; the rule counts its
/// neighbour as read, and none of these cases has one.)
struct Case {
    source_rate: u32,
    pitch: f32,
    output_frames: usize,
}

const PLENTY_OF_FRAMES: usize = 8_000;

fn alternating(frames: usize) -> Vec<i16> {
    (0..frames)
        .map(|frame| if frame % 2 == 0 { 30_000 } else { -30_000 })
        .collect()
}

/// A voice with `frames` mono frames queued, begun as if the rule had let
/// it, mixed for one fill: (output, ring samples left, position).
fn mix_begun(case: &Case, frames: usize) -> (Vec<i32>, usize, f64) {
    let (mut playback, transport) = synthetic(PlayParams::default().pitch(case.pitch));
    let samples = alternating(frames);
    for chunk in samples.chunks(MAX_STREAM_CHUNK_SAMPLES) {
        transport.chunk(case.source_rate, 1, chunk.to_vec());
        // An empty mix drains messages and mixes nothing.
        playback.mix_into(&mut [], FORMAT);
        while transport.recycled.try_recv().is_ok() {}
    }
    assert_eq!(playback.available_frames(), frames);
    playback.sounding = true;
    let mut output = vec![0_i32; case.output_frames * 2];
    playback.mix_into(&mut output, FORMAT);
    (
        output,
        playback.source_samples.len(),
        playback.position_frames,
    )
}

/// Whether the rule lets a fresh voice with `frames` queued begin.
fn rule_begins(case: &Case, frames: usize) -> bool {
    let (mut playback, transport) = synthetic(PlayParams::default().pitch(case.pitch));
    let samples = alternating(frames);
    for chunk in samples.chunks(MAX_STREAM_CHUNK_SAMPLES) {
        transport.chunk(case.source_rate, 1, chunk.to_vec());
        playback.mix_into(&mut [], FORMAT);
        while transport.recycled.try_recv().is_ok() {}
    }
    let step = (case.source_rate as f64 / FORMAT.sample_rate as f64) * case.pitch as f64;
    !playback.holds_start(case.output_frames, step)
}

/// Whether `frames` queued frames give the fill that plenty of frames give.
fn whole_fill(case: &Case, frames: usize) -> bool {
    let (plenty_output, plenty_left, plenty_position) = mix_begun(case, PLENTY_OF_FRAMES);
    let (output, left, position) = mix_begun(case, frames);
    let place = (frames - left) as f64 + position;
    let plenty_place = (PLENTY_OF_FRAMES - plenty_left) as f64 + plenty_position;
    output == plenty_output && place.to_bits() == plenty_place.to_bits()
}

#[test]
fn the_rule_begins_exactly_when_the_fill_would_be_whole() {
    let mut cases = vec![
        // 800 x 0.14 is 112.00000000000001; the mixer lands on 112.
        Case {
            source_rate: 6_720,
            pitch: 1.0,
            output_frames: 801,
        },
        // Into 48 kHz from 52,245 Hz (the reverse of 48 kHz into 44.1 kHz).
        Case {
            source_rate: 52_245,
            pitch: 1.0,
            output_frames: 1_030,
        },
        Case {
            source_rate: 48_000,
            pitch: 1.0,
            output_frames: FILL_FRAMES,
        },
        Case {
            source_rate: 48_000,
            pitch: 2.0,
            output_frames: FILL_FRAMES,
        },
        Case {
            source_rate: 44_100,
            pitch: 1.0,
            output_frames: FILL_FRAMES,
        },
        Case {
            source_rate: 22_050,
            pitch: 1.37,
            output_frames: FILL_FRAMES,
        },
        Case {
            source_rate: 11_025,
            pitch: 1.0,
            output_frames: FILL_FRAMES,
        },
    ];
    let mut random = super::super::super::mix_test_support::TestRandom::new(0x5eed_0007);
    for _ in 0..40 {
        cases.push(Case {
            source_rate: random.pick(&[6_720, 8_000, 11_025, 22_050, 32_000, 44_100, 48_000]),
            pitch: random.pick(&[1.0, 0.5, 0.77, 1.37, 2.0, 3.0]),
            output_frames: 1 + random.below(1_200),
        });
    }
    for case in cases {
        let needed = (1..=PLENTY_OF_FRAMES)
            .find(|&frames| whole_fill(&case, frames))
            .expect("plenty of frames is whole");
        let context = format!(
            "{} Hz at pitch {} for {} frames: whole from {needed} frames",
            case.source_rate, case.pitch, case.output_frames
        );
        assert!(rule_begins(&case, needed), "rule waits; {context}");
        assert!(
            !rule_begins(&case, needed - 1),
            "rule begins short; {context}"
        );
    }
}

#[test]
fn a_stream_whose_end_comes_after_its_last_frame_finishes_on_the_next_fill() {
    // Exactly a fill's worth at equal rates, its end a fill later: the
    // first fill plays all of it, the second is silent and finishes.
    let (mut playback, transport) = synthetic(PlayParams::default());
    transport.chunk(FORMAT.sample_rate, 2, audible(FILL_FRAMES, 0));
    assert_eq!(mix(&mut playback, FILL_FRAMES), (false, FILL_FRAMES));
    transport.end();
    assert_eq!(mix(&mut playback, FILL_FRAMES), (true, 0));
}

/// Stereo frames from `offset`, each its own magnitude and alternately
/// positive and negative: a frame off by one changes every later sample.
fn alternating_audible(frames: usize, offset: usize) -> Vec<i16> {
    (offset..offset + frames)
        .flat_map(|frame| {
            let magnitude = 1_000 + (frame % 997) as i16;
            let sample = if frame % 2 == 0 {
                magnitude
            } else {
                -magnitude
            };
            [sample, sample]
        })
        .collect()
}

/// Queues `samples` (stereo at `rate`) as chunks of at most the chunk bound.
fn deliver(transport: &super::super::worker::SyntheticStreamTransport, rate: u32, samples: &[i16]) {
    for chunk in samples.chunks(MAX_STREAM_CHUNK_SAMPLES) {
        transport.chunk(rate, 2, chunk.to_vec());
    }
}

/// One fill's left samples.
fn left_of_a_fill(playback: &mut StreamedPlayback) -> Vec<i32> {
    let mut output = vec![0_i32; FILL_FRAMES * 2];
    playback.mix_into(&mut output, FORMAT);
    output.iter().step_by(2).copied().collect()
}

#[test]
fn a_start_forced_at_pitch_two_keeps_the_frame_it_steps_over() {
    // 1,599 frames for a fill at pitch 2 that reads 0, 2, ... 1,598 and
    // steps to 1,600; nothing more arrives until the voice has begun. Then
    // the next fill must start on frame 1,600, not on 1,599.
    let (mut playback, transport) = synthetic(PlayParams::default().pitch(2.0));
    deliver(
        &transport,
        FORMAT.sample_rate,
        &alternating_audible(1_599, 0),
    );
    let begun = (0..=MAX_START_WAIT_FILLS)
        .map(|_| left_of_a_fill(&mut playback))
        .find(|left| left[0] != 0)
        .expect("the voice begins within the wait");
    assert_eq!(
        begun[FILL_FRAMES - 1],
        alternating_audible(1, 1_598)[0] as i32
    );
    deliver(
        &transport,
        FORMAT.sample_rate,
        &alternating_audible(1_602, 1_599),
    );
    let next = left_of_a_fill(&mut playback);
    assert_eq!(
        next[0],
        alternating_audible(1, 1_600)[0] as i32,
        "first sample after the refill"
    );
    assert_eq!(next[1], alternating_audible(1, 1_602)[0] as i32);
}

/// The left samples a voice at `pitch` from a `rate` source plays in four
/// fills when its first `first_frames` frames run out during the second
/// fill and the rest arrive before the third, with the silence left out;
/// and those an uninterrupted voice plays.
fn played_around_an_underrun(rate: u32, pitch: f32, first_frames: usize) -> (Vec<i32>, Vec<i32>) {
    const FILLS: usize = 4;
    const TOTAL_FRAMES: usize = 7_000;
    let source = audible(TOTAL_FRAMES, 0);
    let played = |schedule: &[&[i16]]| {
        let (mut playback, transport) = synthetic(PlayParams::default().pitch(pitch));
        let mut left = Vec::new();
        for fill in 0..FILLS {
            if let Some(samples) = schedule.get(fill) {
                deliver(&transport, rate, samples);
            }
            left.extend(
                left_of_a_fill(&mut playback)
                    .into_iter()
                    .filter(|sample| *sample != 0),
            );
            while transport.recycled.try_recv().is_ok() {}
        }
        left
    };
    let (first, rest) = source.split_at(first_frames * 2);
    let uninterrupted = played(&[first, rest]);
    let interrupted = played(&[first, &[], rest]);
    (interrupted, uninterrupted)
}

#[test]
fn a_voice_that_runs_dry_at_a_step_above_one_resumes_where_it_would_have_been() {
    // At pitch 2, and at 44.1 kHz at pitch 1.5 (a step of 1.378...), the
    // first frames run out within the second fill; the last frame before
    // the silence holds its missing neighbour, and every later sample must
    // be the one an uninterrupted voice plays.
    let mut resumed_elsewhere = Vec::new();
    for (rate, pitch, first_frames) in [
        (FORMAT.sample_rate, 2.0, 2_001..2_011),
        (SOURCE_RATE, 1.5, 1_701..1_721),
    ] {
        for first_frames in first_frames {
            let (interrupted, uninterrupted) = played_around_an_underrun(rate, pitch, first_frames);
            let last_before_the_silence = interrupted
                .len()
                .checked_sub(2 * FILL_FRAMES + 1)
                .expect("plays two fills after the refill");
            let first_wrong = interrupted.iter().zip(&uninterrupted).enumerate().position(
                |(index, (sample, expected))| {
                    index != last_before_the_silence && sample != expected
                },
            );
            if let Some(index) = first_wrong {
                resumed_elsewhere.push(format!(
                    "{rate} Hz at pitch {pitch} from {first_frames} frames: played frame {index}"
                ));
            }
        }
    }
    assert_eq!(resumed_elsewhere, Vec::<String>::new());
}
