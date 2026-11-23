//! Differential tests of the resident voice: `Playback::mix_into` against
//! `Playback::mix_into_reference` (the mixer as it was, in `reference.rs`).
//!
//! Each case builds one random sound and two voices on it with the same
//! parameters, then mixes both through the same sequence of buffers (random
//! lengths, partial frames included, into buses that already hold other
//! voices' sums or values next to the `i64` limits), with parameter changes
//! and pauses between buffers. After every buffer the two buses, the finished
//! flags and the positions must be identical.

use engine_core::{BackendSoundId, DecodedPcm, LoopRegion, PlayParams};

use super::super::mix_test_support::{assert_bus_matches_reference, same_position, TestRandom};
use super::{MixFormat, Playback, ResidentSound};

const RANDOM_CASES: usize = 6_000;
const BUFFERS_PER_CASE: usize = 24;

struct Voices {
    production: Playback,
    reference: Playback,
}

impl Voices {
    fn new(sound: &ResidentSound, params: PlayParams) -> Self {
        let voice = || Playback::new(BackendSoundId::new(1), sound, params).expect("valid region");
        Self {
            production: voice(),
            reference: voice(),
        }
    }

    fn set_params(&mut self, params: PlayParams) {
        self.production.params = params;
        self.reference.params = params;
    }

    /// Mixes one buffer through both and compares; returns whether the voice
    /// finished.
    fn mix(
        &mut self,
        bus: Vec<i32>,
        sound: &ResidentSound,
        format: MixFormat,
        context: &dyn Fn() -> String,
    ) -> bool {
        let mut production_bus = bus.clone();
        let mut reference_bus = vec![0_i64; bus.len()];
        let production_finished = self.production.mix_into(&mut production_bus, sound, format);
        let reference_finished =
            self.reference
                .mix_into_reference(&mut reference_bus, sound, format);
        assert_bus_matches_reference(&bus, &production_bus, &reference_bus, context);
        assert_eq!(
            production_finished,
            reference_finished,
            "finished flag; {}",
            context()
        );
        assert!(
            same_position(
                self.production.position_frames,
                self.reference.position_frames
            ),
            "position: production {} reference {}; {}",
            self.production.position_frames,
            self.reference.position_frames,
            context()
        );
        production_finished
    }
}

fn random_sound(random: &mut TestRandom) -> ResidentSound {
    // Nine channels is more than a block takes (`MAX_BLOCK_CHANNELS`): the
    // one-pass loops, which x86-64 and NEON builds use only there.
    let channels = random.pick(&[1, 1, 2, 2, 3, 9]);
    let frames = match random.below(6) {
        0 => random.pick(&[0, 1, 2, 3]),
        1 => 4 + random.below(8),
        2 | 3 => 4 + random.below(64),
        4 => 64 + random.below(600),
        _ => 600 + random.below(3_000),
    };
    let samples = random.samples(frames * channels as usize);
    ResidentSound::from_pcm(
        DecodedPcm::new(random.sample_rate(), channels, samples).expect("valid PCM"),
    )
}

/// A loop region that fits `frames`: narrow, one frame, ending at the end of
/// the sound, open-ended, or anywhere.
fn random_region(random: &mut TestRandom, frames: usize) -> LoopRegion {
    let frames = frames as u64;
    let start = random.below(frames as usize) as u64;
    let region = match random.below(5) {
        0 => LoopRegion::frames(start..start + 1),
        1 => LoopRegion::frames(start..frames),
        2 => LoopRegion::frames(start..),
        3 => LoopRegion::frames(start..(start + 2).min(frames)),
        _ => LoopRegion::frames(start..start + 1 + random.below((frames - start) as usize) as u64),
    };
    region.expect("valid region")
}

fn random_format(random: &mut TestRandom, sound: &ResidentSound) -> MixFormat {
    MixFormat {
        // Equal rates often, so that pitch 1 takes the equal-rate path.
        sample_rate: if random.one_in(2) {
            sound.sample_rate
        } else {
            random.sample_rate()
        },
        channels: random.pick(&[1, 2, 2, 2, 3, 6]),
    }
}

fn changed_params(random: &mut TestRandom, params: PlayParams) -> PlayParams {
    let mut changed = random.params();
    // A loop region is captured when the voice starts; the rest may change.
    changed.loop_region = params.loop_region;
    if params.loop_region.is_some() && random.one_in(2) {
        changed.looping = true;
    }
    changed
}

#[test]
fn production_matches_reference_for_random_voices() {
    let mut random = TestRandom::new(0x5eed_0001);
    for case in 0..RANDOM_CASES {
        let sound = random_sound(&mut random);
        let mut params = random.params();
        if sound.frames > 0 && random.one_in(3) {
            params = params.loop_region(random_region(&mut random, sound.frames));
        }
        let format = random_format(&mut random, &sound);
        let mut voices = Voices::new(&sound, params);
        for buffer in 0..BUFFERS_PER_CASE {
            if random.one_in(6) {
                params = changed_params(&mut random, params);
                voices.set_params(params);
            }
            // A paused voice is not mixed at all.
            if random.one_in(8) {
                continue;
            }
            let length = random.buffer_samples(format.channels as usize);
            let bus = random.bus(length);
            let context = || {
                format!(
                    "case {case} buffer {buffer}: {} Hz {} ch {} frames into {format:?}, {params:?}, regions {:?}..{:?}",
                    sound.sample_rate,
                    sound.channels,
                    sound.frames,
                    voices.reference.loop_start_frame,
                    voices.reference.loop_end_frame,
                )
            };
            let context = context();
            if voices.mix(bus, &sound, format, &|| context.clone()) {
                break;
            }
        }
    }
}

/// Long plays at the rates games use: positions must stay bit for bit equal
/// after hundreds of buffers of mixed sizes, looping and pitched.
#[test]
fn long_plays_keep_identical_positions() {
    let mut random = TestRandom::new(0x5eed_0002);
    let cases: &[(u32, u16, u32, u16, f32)] = &[
        (22_050, 1, 48_000, 2, 1.0),
        (44_100, 2, 48_000, 2, 1.0),
        (48_000, 1, 48_000, 2, 1.0),
        (44_100, 2, 44_100, 2, 1.0),
        (22_050, 1, 48_000, 2, 1.37),
        (11_025, 2, 44_100, 1, 0.77),
        (48_000, 2, 48_000, 2, 5.0),
        (44_100, 1, 48_000, 6, 1.0),
    ];
    for &(source_rate, source_channels, mix_rate, output_channels, pitch) in cases {
        let frames = 1_000 + random.below(5_000);
        let samples = random.samples(frames * source_channels as usize);
        let sound = ResidentSound::from_pcm(
            DecodedPcm::new(source_rate, source_channels, samples).expect("valid PCM"),
        );
        let format = MixFormat {
            sample_rate: mix_rate,
            channels: output_channels,
        };
        for region in [None, Some(random_region(&mut random, frames))] {
            let mut params = PlayParams::default()
                .looped()
                .pitch(pitch)
                .volume(random.unit())
                .pan(random.unit() * 2.0 - 1.0);
            if let Some(region) = region {
                params = params.loop_region(region);
            }
            let mut voices = Voices::new(&sound, params);
            for buffer in 0..400 {
                let length = output_channels as usize * random.pick(&[1, 7, 735, 800, 1_000]);
                let context = format!(
                    "buffer {buffer}: {source_rate} Hz {source_channels} ch into {format:?}, {params:?}"
                );
                assert!(!voices.mix(vec![0; length], &sound, format, &|| context.clone()));
            }
        }
    }
}

/// Power-of-two upsampling (steps of 1/2, 1/4 and 1/8 source frame, at the
/// rates games mix effects at or through the pitch) runs through its own
/// two-pass loop from positions on its grid. Voices start on the grid and
/// leave it when their pitch changes; buffers split a source frame's
/// output frames anywhere; loop regions, looping and one-shot ends and
/// every layout are covered.
#[test]
fn power_of_two_steps_match_the_reference() {
    let mut random = TestRandom::new(0x5eed_0003);
    let rates: &[(u32, u32, f32)] = &[
        (22_050, 44_100, 1.0),
        (11_025, 44_100, 1.0),
        (24_000, 48_000, 1.0),
        (6_000, 48_000, 1.0),
        (44_100, 44_100, 0.5),
        (44_100, 44_100, 0.25),
        (48_000, 48_000, 0.125),
        (22_050, 44_100, 0.5),
    ];
    for case in 0..1_500 {
        let (source_rate, mix_rate, pitch) = random.pick(rates);
        let source_channels = random.pick(&[1, 1, 2, 2, 3, 9]);
        let frames = match random.below(4) {
            0 => 1 + random.below(4),
            1 => 4 + random.below(40),
            _ => 40 + random.below(2_000),
        };
        let samples = random.samples(frames * source_channels as usize);
        let sound = ResidentSound::from_pcm(
            DecodedPcm::new(source_rate, source_channels, samples).expect("valid PCM"),
        );
        let format = MixFormat {
            sample_rate: mix_rate,
            channels: random.pick(&[1, 2, 2, 2, 6]),
        };
        let mut params = PlayParams::default()
            .pitch(pitch)
            .volume(random.volume())
            .pan(random.pan());
        params.looping = random.one_in(2);
        if random.one_in(3) {
            params = params.loop_region(random_region(&mut random, frames));
        }
        let mut voices = Voices::new(&sound, params);
        for buffer in 0..40 {
            // Off the grid for a buffer, then back to the power-of-two step.
            if random.one_in(10) {
                voices.set_params(params.pitch(pitch * random.pick(&[1.37, 0.77, 3.0])));
            } else {
                voices.set_params(params);
            }
            let length = match random.below(3) {
                0 => random.buffer_samples(format.channels as usize),
                1 => format.channels as usize * random.pick(&[1, 2, 3, 5, 7, 9]),
                _ => format.channels as usize * random.pick(&[512, 735, 800, 1_024, 1_500]),
            };
            let bus = random.bus(length);
            let context = format!(
                "case {case} buffer {buffer}: {source_rate} Hz {source_channels} ch {frames} frames into {format:?}, {params:?}, regions {:?}..{:?}, position {}",
                voices.reference.loop_start_frame,
                voices.reference.loop_end_frame,
                voices.reference.position_frames,
            );
            if voices.mix(bus, &sound, format, &|| context.clone()) {
                break;
            }
        }
    }
}
