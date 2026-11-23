//! Differential tests of the streamed voice: `StreamedPlayback::mix_into`
//! against `mix_into_reference` (the mixer as it was, in `reference.rs`).
//!
//! Each case drives two synthetic playbacks with the same messages: decoded
//! chunks of random lengths (sometimes stale generations, sometimes a format
//! change that fails the stream), ends, loop toggles and parameter changes,
//! between buffers of random length. The ring runs dry and refills, wraps,
//! and ends. After every buffer the buses, the returned flags, the positions,
//! the rings and the consumer states must be identical.

use engine_core::PlayParams;

use super::super::super::mix_test_support::{
    assert_bus_matches_reference, same_position, TestRandom,
};
use super::super::worker::{MAX_STREAM_CHUNK_SAMPLES, STREAM_MESSAGE_CAPACITY};
use super::super::{MixFormat, StreamConsumerState, StreamedPlayback};
use super::synthetic;

const RANDOM_CASES: usize = 1_500;
const STEPS_PER_CASE: usize = 60;
/// The synthetic transport's message queue holds four times the real one.
const QUEUE_CAPACITY: usize = STREAM_MESSAGE_CAPACITY * 4;

fn state_name(playback: &StreamedPlayback) -> &'static str {
    match playback.consumer_state {
        StreamConsumerState::Receiving => "receiving",
        StreamConsumerState::Ended => "ended",
        StreamConsumerState::AwaitingRestart => "awaiting restart",
        StreamConsumerState::Failed(_) => "failed",
    }
}

#[test]
fn production_matches_reference_for_random_streams() {
    let mut random = TestRandom::new(0x5eed_0004);
    for case in 0..RANDOM_CASES {
        let mut params = random.params();
        let (mut production, production_transport) = synthetic(params);
        let (mut reference, reference_transport) = synthetic(params);
        let channels = random.pick(&[1_u16, 2]);
        let sample_rate = random.sample_rate();
        let format = MixFormat {
            sample_rate: if random.one_in(2) {
                sample_rate
            } else {
                random.sample_rate()
            },
            channels: random.pick(&[1, 2, 2, 3]),
        };
        let mut queued = 0;
        for step in 0..STEPS_PER_CASE {
            let chunks = random.pick(&[0, 0, 1, 1, 2, 4]);
            for _ in 0..chunks {
                if queued == QUEUE_CAPACITY {
                    break;
                }
                let frames = match random.below(4) {
                    0 => random.pick(&[0, 1, 2]),
                    1 => random.below(64),
                    _ => random.below(MAX_STREAM_CHUNK_SAMPLES / channels as usize + 1),
                };
                let chunk_channels = if random.one_in(200) {
                    3 - channels
                } else {
                    channels
                };
                let samples = random.samples(frames * chunk_channels as usize);
                if random.one_in(40) {
                    let stale = production.requested_generation.saturating_sub(1);
                    production_transport.chunk_for_generation(
                        stale,
                        sample_rate,
                        chunk_channels,
                        samples.clone(),
                    );
                    reference_transport.chunk_for_generation(
                        stale,
                        sample_rate,
                        chunk_channels,
                        samples,
                    );
                } else {
                    production_transport.chunk(sample_rate, chunk_channels, samples.clone());
                    reference_transport.chunk(sample_rate, chunk_channels, samples);
                }
                queued += 1;
            }
            if queued < QUEUE_CAPACITY && random.one_in(10) {
                production_transport.end();
                reference_transport.end();
                queued += 1;
            }
            if queued < QUEUE_CAPACITY && random.one_in(400) {
                production_transport.error("synthetic failure");
                reference_transport.error("synthetic failure");
                queued += 1;
            }
            if random.one_in(6) {
                params = random.params();
                production.set_params(params);
                reference.set_params(params);
            }
            if random.one_in(8) {
                continue;
            }

            let length = random.buffer_samples(format.channels as usize);
            let bus = random.bus(length);
            let mut production_bus = bus.clone();
            let mut reference_bus = vec![0_i64; bus.len()];
            let context = || {
                format!(
                    "case {case} step {step}: {sample_rate} Hz {channels} ch into {format:?}, {params:?}"
                )
            };
            let production_done = production.mix_into(&mut production_bus, format);
            let reference_done = reference.mix_into_reference(&mut reference_bus, format);
            assert_bus_matches_reference(&bus, &production_bus, &reference_bus, &context);
            assert_eq!(production_done, reference_done, "done; {}", context());
            assert!(
                same_position(production.position_frames, reference.position_frames),
                "position: production {} reference {}; {}",
                production.position_frames,
                reference.position_frames,
                context()
            );
            assert_eq!(
                production.source_samples.cursor(),
                reference.source_samples.cursor(),
                "ring; {}",
                context()
            );
            assert_eq!(
                state_name(&production),
                state_name(&reference),
                "{}",
                context()
            );
            assert_eq!(
                production.messages_drained_last_mix,
                reference.messages_drained_last_mix,
                "{}",
                context()
            );
            queued -= production.messages_drained_last_mix;
            while production_transport.recycled.try_recv().is_ok() {}
            while reference_transport.recycled.try_recv().is_ok() {}
            if production_done {
                break;
            }
        }
    }
}

#[test]
fn streamed_runs_do_not_allocate() {
    let format = MixFormat {
        sample_rate: 48_000,
        channels: 2,
    };
    for (sample_rate, channels, pitch) in [(48_000, 2, 1.0), (44_100, 2, 1.0), (22_050, 1, 1.37)] {
        let (mut playback, transport) = synthetic(PlayParams::default().volume(0.5).pitch(pitch));
        for _ in 0..4 {
            transport.chunk(sample_rate, channels, vec![1_000; MAX_STREAM_CHUNK_SAMPLES]);
        }
        let mut output = vec![0_i32; 1_600];
        let allocations = crate::allocation_counter::count_allocations(|| {
            for _ in 0..4 {
                playback.mix_into(&mut output, format);
            }
        });
        assert_eq!(allocations, 0);
        assert!(output.iter().any(|sample| *sample != 0));
        while transport.recycled.try_recv().is_ok() {}
    }
}
