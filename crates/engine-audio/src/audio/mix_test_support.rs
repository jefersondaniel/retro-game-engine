//! Shared fixtures for the mixer's differential tests.
//!
//! The differential tests (`mixer/differential_tests.rs`,
//! `pcm_stream/differential_tests.rs`, `stream/tests/differential.rs`) mix the
//! same random voices through the production mixer and through the reference
//! copy of the mixer as it was before it was rewritten into runs, and require
//! equal samples and equal positions. This module holds what they share: a
//! small deterministic random source (the crate takes no random-number
//! dependency for tests), the edge values each parameter is drawn from, and
//! the comparisons.

use engine_core::PlayParams;

/// SplitMix64: small, fast, and good enough to spread test inputs; every run
/// of a test draws the same sequence from the same seed.
pub(super) struct TestRandom {
    state: u64,
}

impl TestRandom {
    pub(super) fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub(super) fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut value = self.state;
        value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        value ^ (value >> 31)
    }

    /// A value in `0..bound`; `bound` must be non-zero.
    pub(super) fn below(&mut self, bound: usize) -> usize {
        (self.next_u64() % bound as u64) as usize
    }

    /// True about once in `one_in` draws.
    pub(super) fn one_in(&mut self, one_in: usize) -> bool {
        self.below(one_in) == 0
    }

    pub(super) fn pick<T: Copy>(&mut self, values: &[T]) -> T {
        values[self.below(values.len())]
    }

    /// A value in `0.0..1.0`.
    pub(super) fn unit(&mut self) -> f32 {
        // 24 random bits: every value is an exact f32.
        (self.next_u64() >> 40) as f32 / (1_u64 << 24) as f32
    }

    /// Any `f32` bit pattern, NaNs and infinities included.
    pub(super) fn any_f32(&mut self) -> f32 {
        f32::from_bits(self.next_u64() as u32)
    }

    /// A sample: mostly anywhere in range, sometimes at the extremes, the
    /// values next to zero, or a repeat of `previous` (flat stretches).
    pub(super) fn sample(&mut self, previous: i16) -> i16 {
        match self.below(10) {
            0 => self.pick(&[i16::MIN, i16::MAX, i16::MIN + 1, i16::MAX - 1, 0, 1, -1]),
            1 => previous,
            2 => previous.saturating_add(self.below(9) as i16 - 4),
            _ => self.next_u64() as i16,
        }
    }

    pub(super) fn samples(&mut self, count: usize) -> Vec<i16> {
        let mut previous = 0;
        (0..count)
            .map(|_| {
                previous = self.sample(previous);
                previous
            })
            .collect()
    }

    /// A volume or a pan factor: the values that pick each gain form
    /// (unity, exact integer, the general expression), the edges of each,
    /// and random values.
    pub(super) fn volume(&mut self) -> f32 {
        match self.below(4) {
            0 => self.pick(EDGE_VOLUMES),
            1 => self.unit(),
            2 => self.unit() * 4.0 - 2.0,
            _ => {
                if self.one_in(3) {
                    self.any_f32()
                } else {
                    self.pick(&[1.0, 0.5, 0.35, 0.75])
                }
            }
        }
    }

    pub(super) fn pan(&mut self) -> f32 {
        match self.below(4) {
            0 => self.pick(EDGE_PANS),
            1 => self.unit() * 2.0 - 1.0,
            2 => 0.0,
            _ => {
                if self.one_in(4) {
                    self.any_f32()
                } else {
                    self.unit() * 6.0 - 3.0
                }
            }
        }
    }

    pub(super) fn pitch(&mut self) -> f32 {
        match self.below(5) {
            0 => self.pick(EDGE_PITCHES),
            1 => 1.0,
            2 => self.unit() * 6.0,
            3 => self.pick(&[1.37, 0.5, 2.0, 0.999_999_94, 1.000_000_1]),
            _ => {
                if self.one_in(8) {
                    self.any_f32()
                } else {
                    self.unit() * 2.0
                }
            }
        }
    }

    pub(super) fn sample_rate(&mut self) -> u32 {
        self.pick(SAMPLE_RATES)
    }

    /// Parameters for a voice, without a loop region (the caller adds one).
    pub(super) fn params(&mut self) -> PlayParams {
        let mut params = PlayParams::default();
        if !self.one_in(4) {
            params = params.volume(self.volume());
        }
        if !self.one_in(3) {
            params = params.pan(self.pan());
        }
        if !self.one_in(3) {
            params = params.pitch(self.pitch());
        }
        params.looping = self.one_in(2);
        params
    }

    /// A buffer length in samples: frame multiples and partial frames,
    /// empty and one-sample buffers, and host-sized ones.
    pub(super) fn buffer_samples(&mut self, output_channels: usize) -> usize {
        match self.below(6) {
            0 => self.pick(&[0, 1, 2, 3]),
            1 => output_channels * self.below(4),
            2 => output_channels * self.below(64) + self.below(output_channels.max(1)),
            3 => output_channels * self.pick(&[735, 800]),
            _ => self.below(300),
        }
    }

    /// The bus a voice is mixed into: silence, other voices' moderate sums,
    /// or values next to the `i32` limits so that saturation is exercised.
    pub(super) fn bus(&mut self, samples: usize) -> Vec<i32> {
        let kind = self.below(6);
        (0..samples)
            .map(|_| match kind {
                0 | 1 => 0,
                2 => self.next_u64() as i16 as i32 * 3,
                3 => i32::MAX - self.below(1 << 16) as i32,
                4 => i32::MIN + self.below(1 << 16) as i32,
                _ => self.next_u64() as i32,
            })
            .collect()
    }
}

pub(super) const EDGE_VOLUMES: &[f32] = &[
    0.0,
    -0.0,
    1.0,
    -1.0,
    0.5,
    0.999_999_94,
    1.000_000_1,
    2.0,
    3.7,
    1e-3,
    1e-8,
    f32::MIN_POSITIVE,
    1e-40,
    -1e-40,
    8_388_607.5,
    8_388_608.0,
    1e10,
    f32::MAX,
    f32::INFINITY,
    f32::NEG_INFINITY,
    f32::NAN,
];

pub(super) const EDGE_PANS: &[f32] = &[
    0.0,
    -0.0,
    1.0,
    -1.0,
    0.5,
    -0.5,
    2.0,
    -3.0,
    1e-7,
    -1e-7,
    f32::NAN,
    f32::INFINITY,
    f32::NEG_INFINITY,
];

pub(super) const EDGE_PITCHES: &[f32] = &[
    0.0,
    -1.0,
    1e-7,
    1e-3,
    0.5,
    1.0,
    1.37,
    2.0,
    5.0,
    1000.0,
    1e30,
    f32::NAN,
    f32::INFINITY,
    f32::NEG_INFINITY,
];

pub(super) const SAMPLE_RATES: &[u32] = &[1, 7, 10, 8_000, 11_025, 22_050, 44_100, 48_000, 96_000];

/// Positions compare equal when their bits do, or when both are NaN (a NaN
/// position plays silence whatever its payload).
pub(super) fn same_position(left: f64, right: f64) -> bool {
    left.to_bits() == right.to_bits() || (left.is_nan() && right.is_nan())
}

/// Checks one voice mixed into the `i32` bus `initial` (giving `production`)
/// against the reference's `i64` mix of the same voice into a silent bus
/// (`contributions`, what the reference added to each sample).
///
/// Inside the `i32` bus's bound (the contribution and the sum fit `i32`, see
/// `mix_scratch` in `mod.rs`) the sample must be the reference's wide sum;
/// outside it, the saturating sum of the contribution clamped to `i32`.
pub(super) fn assert_bus_matches_reference(
    initial: &[i32],
    production: &[i32],
    contributions: &[i64],
    context: &dyn Fn() -> String,
) {
    assert_eq!(production.len(), initial.len(), "{}", context());
    assert_eq!(contributions.len(), initial.len(), "{}", context());
    for (index, ((&initial, &production), &contribution)) in initial
        .iter()
        .zip(production)
        .zip(contributions)
        .enumerate()
    {
        let wide = (initial as i64).saturating_add(contribution);
        let expected = match (i32::try_from(contribution), i32::try_from(wide)) {
            (Ok(_), Ok(wide)) => wide,
            _ => {
                initial.saturating_add(contribution.clamp(i32::MIN as i64, i32::MAX as i64) as i32)
            }
        };
        if production != expected {
            panic!(
                "sample {index} differs: production {production}, expected {expected} \
                 (bus {initial} + reference contribution {contribution}); {}",
                context()
            );
        }
    }
}
