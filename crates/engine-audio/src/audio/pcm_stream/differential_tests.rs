//! Differential tests of the pushed-PCM voice: `PcmStreamPlayback::mix_into`
//! against `mix_into_reference` (the mixer as it was, in `reference.rs`).
//!
//! Each case makes two identical streams and voices, then repeats: push a
//! random number of frames into both (often fewer than a buffer needs, so the
//! voice runs dry and waits), sometimes change the parameters, and mix a
//! buffer of random length into the same bus. The buses, positions and rings
//! must stay identical.

use engine_core::{BackendSoundId, PcmStreamConfig};

use super::super::mix_test_support::{assert_bus_matches_reference, same_position, TestRandom};
use super::{pcm_stream, MixFormat, PcmStreamPlayback};

const RANDOM_CASES: usize = 3_000;
const STEPS_PER_CASE: usize = 40;

#[test]
fn production_matches_reference_for_random_streams() {
    let mut random = TestRandom::new(0x5eed_0003);
    for case in 0..RANDOM_CASES {
        let channels = random.pick(&[1, 2]);
        let sample_rate = random.sample_rate();
        let buffer_frames = random.pick(&[1, 2, 3, 8, 64, 1_000, 4_096]);
        let config = PcmStreamConfig::new(sample_rate, channels).buffer_frames(buffer_frames);
        let id = BackendSoundId::new(1);
        let (mut production_writer, mut production_sound) = pcm_stream(id, config);
        let (mut reference_writer, mut reference_sound) = pcm_stream(id, config);
        let mut params = random.params();
        let mut production = PcmStreamPlayback::new(id, params);
        let mut reference = PcmStreamPlayback::new(id, params);
        let format = MixFormat {
            sample_rate: if random.one_in(2) {
                sample_rate
            } else {
                random.sample_rate()
            },
            channels: random.pick(&[1, 2, 2, 3]),
        };
        for step in 0..STEPS_PER_CASE {
            if !random.one_in(3) {
                let frames = random.pick(&[0, 1, 2, 5, 40, 300, 900]);
                let samples = random.samples(frames * channels as usize);
                assert_eq!(
                    production_writer.push(&samples),
                    reference_writer.push(&samples)
                );
            }
            if random.one_in(6) {
                params = random.params();
                production.params = params;
                reference.params = params;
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
                    "case {case} step {step}: {sample_rate} Hz {channels} ch, ring {buffer_frames} frames, into {format:?}, {params:?}"
                )
            };
            assert!(!production.mix_into(&mut production_bus, &mut production_sound, format));
            assert!(!reference.mix_into_reference(
                &mut reference_bus,
                &mut reference_sound,
                format
            ));
            assert_bus_matches_reference(&bus, &production_bus, &reference_bus, &context);
            assert!(
                same_position(production.position_frames, reference.position_frames),
                "position: production {} reference {}; {}",
                production.position_frames,
                reference.position_frames,
                context()
            );
            assert_eq!(
                production_sound.ring.cursor(),
                reference_sound.ring.cursor(),
                "ring; {}",
                context()
            );
        }
    }
}
