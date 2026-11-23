//! Consumer-state, bounded-ring, remix, and stale-output regressions.
//!
//! These tests drive synthetic bounded transport deterministically. Worker
//! scheduling and retirement mechanics belong in the sibling test modules.

use engine_core::PlayParams;

use super::super::worker::{
    MAX_STREAM_CHUNK_SAMPLES, MAX_STREAM_MESSAGES_PER_MIX, STREAM_RING_CHUNKS,
};
use super::super::{PcmRing, StreamConsumerState};
use super::{synthetic, MONO_FORMAT};

#[test]
fn late_loop_end_with_buffered_tail_restarts_the_same_playback() {
    let (mut playback, transport) = synthetic(PlayParams::default());
    transport.chunk(48_000, 1, vec![1, 2, 3, 4]);
    transport.end();
    let mut first = [0; 2];

    assert!(!playback.mix_into(&mut first, MONO_FORMAT));
    assert_eq!(first, [1, 2]);
    assert!(matches!(
        playback.consumer_state,
        StreamConsumerState::Ended
    ));

    playback.set_params(PlayParams::default().looped());
    assert!(matches!(
        playback.consumer_state,
        StreamConsumerState::AwaitingRestart
    ));
    assert!(transport.looping());
    transport.chunk(48_000, 1, vec![9, 10]);

    let mut restarted = [0; 4];
    assert!(!playback.mix_into(&mut restarted, MONO_FORMAT));
    assert_eq!(restarted, [3, 4, 9, 10]);
    assert!(matches!(
        playback.consumer_state,
        StreamConsumerState::Receiving
    ));
}

#[test]
fn late_loop_suppresses_a_subsequent_end_until_restarted_pcm_arrives() {
    let (mut playback, transport) = synthetic(PlayParams::default());
    transport.chunk(48_000, 1, vec![1]);
    transport.end();
    let mut tail = [0; 1];
    assert!(playback.mix_into(&mut tail, MONO_FORMAT));

    playback.set_params(PlayParams::default().looped());
    transport.end();
    let mut silence = [0; 2];
    assert!(!playback.mix_into(&mut silence, MONO_FORMAT));
    assert!(matches!(
        playback.consumer_state,
        StreamConsumerState::AwaitingRestart
    ));

    transport.chunk(48_000, 1, vec![7]);
    assert!(!playback.mix_into(&mut silence, MONO_FORMAT));
    assert_eq!(silence[0], 7);
}

#[test]
fn late_loop_enable_then_disable_before_restart_does_not_hang_consumer() {
    let (mut playback, transport) = synthetic(PlayParams::default());
    transport.chunk(48_000, 1, vec![1, 2]);
    transport.end();
    let mut first = [0; 1];
    assert!(!playback.mix_into(&mut first, MONO_FORMAT));
    assert!(matches!(
        playback.consumer_state,
        StreamConsumerState::Ended
    ));

    playback.set_params(PlayParams::default().looped());
    assert!(matches!(
        playback.consumer_state,
        StreamConsumerState::AwaitingRestart
    ));
    playback.set_params(PlayParams::default());
    assert!(matches!(
        playback.consumer_state,
        StreamConsumerState::Ended
    ));
    let mut tail = [0; 1];
    assert!(playback.mix_into(&mut tail, MONO_FORMAT));
    assert_eq!(tail, [2]);
}

#[test]
fn stream_state_non_looping_end_finishes_only_after_buffered_tail() {
    let (mut playback, transport) = synthetic(PlayParams::default());
    transport.chunk(48_000, 1, vec![11, 12, 13]);
    transport.end();

    let mut first = [0; 2];
    assert!(!playback.mix_into(&mut first, MONO_FORMAT));
    assert_eq!(first, [11, 12]);
    let mut final_tail = [0; 2];
    assert!(playback.mix_into(&mut final_tail, MONO_FORMAT));
    assert_eq!(final_tail, [13, 0]);
}

#[test]
fn stream_state_worker_error_is_terminal_even_with_buffered_pcm() {
    let (mut playback, transport) = synthetic(PlayParams::default().looped());
    transport.chunk(48_000, 1, vec![1, 2]);
    transport.error("synthetic decode failure");

    let mut output = [0; 2];
    assert!(playback.mix_into(&mut output, MONO_FORMAT));
    assert_eq!(playback.failure_message(), Some("synthetic decode failure"));
}

#[test]
fn stream_state_drains_at_most_four_messages_per_mix() {
    let (mut playback, transport) = synthetic(PlayParams::default());
    for sample in 1..=MAX_STREAM_MESSAGES_PER_MIX + 2 {
        transport.chunk(48_000, 1, vec![sample as i16]);
    }

    playback.mix_into(&mut [], MONO_FORMAT);
    assert_eq!(
        playback.messages_drained_last_mix,
        MAX_STREAM_MESSAGES_PER_MIX
    );
    assert_eq!(playback.source_samples.len(), MAX_STREAM_MESSAGES_PER_MIX);

    playback.mix_into(&mut [], MONO_FORMAT);
    assert_eq!(playback.messages_drained_last_mix, 2);
}

#[test]
fn stream_state_ring_high_water_never_exceeds_eight_maximum_chunks() {
    let (mut playback, transport) = synthetic(PlayParams::default());
    for _ in 0..STREAM_RING_CHUNKS {
        transport.chunk(48_000, 1, vec![1; MAX_STREAM_CHUNK_SAMPLES]);
    }

    playback.mix_into(&mut [], MONO_FORMAT);
    playback.mix_into(&mut [], MONO_FORMAT);
    playback.mix_into(&mut [], MONO_FORMAT);

    assert_eq!(
        playback.ring_high_water,
        MAX_STREAM_CHUNK_SAMPLES * STREAM_RING_CHUNKS
    );
    assert_eq!(playback.source_samples.remaining(), 0);
    assert!(playback.messages_drained_last_mix <= MAX_STREAM_MESSAGES_PER_MIX);
}

#[test]
fn stream_state_ring_preserves_order_across_repeated_wraps_without_rotation() {
    let mut ring = PcmRing::new(8);
    ring.push(&[1, 2, 3, 4, 5, 6]);
    let mut expected = vec![1, 2, 3, 4, 5, 6];
    let mut next = 7_i16;

    for _ in 0..32 {
        ring.consume(4);
        expected.drain(..4);
        let incoming = [next, next + 1, next + 2, next + 3];
        next += 4;
        ring.push(&incoming);
        expected.extend_from_slice(&incoming);
        assert_eq!(ring.len(), expected.len());
        for (index, expected_sample) in expected.iter().enumerate() {
            assert_eq!(ring.get(index), *expected_sample);
        }
    }
}

#[test]
fn stream_state_producer_faster_than_consumer_stays_bounded_without_stale_output() {
    for generation in 1..=32_i16 {
        let (mut playback, transport) = synthetic(PlayParams::default());
        for _ in 0..8 {
            transport.chunk(48_000, 1, vec![generation; 16]);
        }
        transport.end();

        let mut output = [0; 128];
        loop {
            output.fill(0);
            let finished = playback.mix_into(&mut output, MONO_FORMAT);
            assert!(playback.source_samples.len() <= MAX_STREAM_CHUNK_SAMPLES * STREAM_RING_CHUNKS);
            assert!(output
                .iter()
                .all(|sample| *sample == 0 || *sample == generation as i32));
            if finished {
                break;
            }
        }
    }
}

#[test]
fn streamed_stereo_to_mono_uses_shared_remix_helper() {
    let (mut playback, transport) = synthetic(PlayParams::default());
    transport.chunk(48_000, 2, vec![0, 20_000, -20_000, 19_999]);
    transport.end();
    let mut output = [0; 3];

    assert!(playback.mix_into(&mut output, MONO_FORMAT));
    assert_eq!(output, [10_000, 0, 0]);
}

#[test]
fn streamed_playback_applies_volume_and_pan() {
    let (mut playback, transport) = synthetic(PlayParams::default().volume(0.5).pan(1.0));
    transport.chunk(48_000, 1, vec![1000; 8]);
    let mut output = [0; 8];
    let format = super::super::MixFormat {
        sample_rate: 48_000,
        channels: 2,
    };
    assert!(!playback.mix_into(&mut output, format));
    assert_eq!(output, [0, 500, 0, 500, 0, 500, 0, 500]);
}

#[test]
fn streamed_and_resident_voices_share_unclipped_accumulation() -> anyhow::Result<()> {
    use super::super::super::mixer::{output_sample, Playback, ResidentSound};
    use engine_core::{BackendSoundId, DecodedPcm};

    let (mut streamed, transport) = synthetic(PlayParams::default());
    transport.chunk(48_000, 1, vec![30_000]);
    transport.end();
    let positive = ResidentSound::from_pcm(DecodedPcm::new(48_000, 1, vec![30_000])?);
    let negative = ResidentSound::from_pcm(DecodedPcm::new(48_000, 1, vec![-30_000])?);
    let mut first = Playback::new(BackendSoundId::new(2), &positive, PlayParams::default())?;
    let mut last = Playback::new(BackendSoundId::new(3), &negative, PlayParams::default())?;
    let mut accumulator = [0];
    streamed.mix_into(&mut accumulator, MONO_FORMAT);
    first.mix_into(&mut accumulator, &positive, MONO_FORMAT);
    assert_eq!(accumulator, [60_000]);
    last.mix_into(&mut accumulator, &negative, MONO_FORMAT);
    assert_eq!(output_sample(accumulator[0]), 30_000);
    Ok(())
}
