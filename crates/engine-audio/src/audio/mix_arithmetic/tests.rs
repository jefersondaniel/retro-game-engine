//! Proofs of the mixer's call-free arithmetic against the reference helpers.
//!
//! The exhaustive checks run in optimized test builds (`cargo test --release`)
//! and are skipped in debug ones, where a denser structured sweep of the same
//! claims runs instead.

use engine_core::PlayParams;

use super::super::mix_test_support::TestRandom;
use super::super::mixer::reference::{lerp_sample, mix_sample, stereo_gains};

/// The reference's contribution of `sample` at `gain`, clamped to the `i32`
/// bus.
fn reference_contribution(sample: i16, gain: f32) -> i32 {
    mix_sample(0, sample, gain).clamp(i32::MIN as i64, i32::MAX as i64) as i32
}
use super::*;

/// Every `f32` from `-32768.0` to `32767.0`: what an interpolation between
/// two `i16` values can produce.
#[test]
#[cfg_attr(debug_assertions, ignore = "exhaustive: run with --release")]
fn rounding_matches_f32_round_for_every_value_in_sample_range() {
    let positive_end = 32_767.0_f32.to_bits();
    let negative_end = (-32_768.0_f32).to_bits();
    for bits in (0..=positive_end).chain(0x8000_0000..=negative_end) {
        let value = f32::from_bits(bits);
        assert_eq!(
            round_sample(value),
            value.round() as i16,
            "{value:?} ({bits:#x})"
        );
    }
    assert_eq!(round_sample(f32::NAN), f32::NAN.round() as i16);
}

/// The values on and next to every integer and every half in sample range,
/// where rounding decides; a debug-speed version of the exhaustive check.
#[test]
fn rounding_matches_f32_round_near_every_integer_and_half() {
    const NEIGHBOURS: u32 = 24;
    for integer in i16::MIN..=i16::MAX {
        for centre in [integer as f32, integer as f32 + 0.5] {
            let bits = centre.to_bits();
            for bits in bits.saturating_sub(NEIGHBOURS)..=bits.saturating_add(NEIGHBOURS) {
                let value = f32::from_bits(bits);
                if (-32_768.0..=32_767.0).contains(&value) {
                    assert_eq!(round_sample(value), value.round() as i16, "{value:?}");
                }
            }
        }
    }
    // A spread of the values below one, where most `f32`s are.
    const BELOW_ONE_STRIDE: usize = 4_093;
    for bits in (0..=1.0_f32.to_bits()).step_by(BELOW_ONE_STRIDE) {
        for value in [f32::from_bits(bits), -f32::from_bits(bits)] {
            assert_eq!(round_sample(value), value.round() as i16, "{value:?}");
        }
    }
    for value in [f32::NAN, -f32::NAN, f32::from_bits(0x7fc0_1234)] {
        assert_eq!(round_sample(value), value.round() as i16);
    }
}

/// The fractions the mixer computes: positions' distances from the frame
/// below them, the edges of `0.0..=1.0`, and NaN.
fn fractions(random: &mut TestRandom) -> Vec<f32> {
    let mut fractions = vec![
        0.0,
        -0.0,
        f32::from_bits(1),
        1e-7,
        0.25,
        0.5,
        0.5 - f32::EPSILON / 4.0,
        0.5 + f32::EPSILON / 2.0,
        1.0 - f32::EPSILON / 2.0,
        1.0,
        f32::NAN,
    ];
    for _ in 0..64 {
        let position = random.next_u64() as u32 as f64 / 1_000.0 * random.unit() as f64;
        fractions.push((position - position.floor()) as f32);
        fractions.push(random.unit());
    }
    fractions
}

#[test]
fn interpolation_matches_the_reference_lerp() {
    let mut random = TestRandom::new(0x5eed_0101);
    let fractions = fractions(&mut random);
    let mut values: Vec<i16> = (i16::MIN..=i16::MAX).step_by(331).collect();
    values.extend([
        i16::MIN,
        i16::MIN + 1,
        -2,
        -1,
        0,
        1,
        2,
        i16::MAX - 1,
        i16::MAX,
    ]);
    for &from in &values {
        for &to in &values {
            for &fraction in &fractions {
                assert_eq!(
                    interpolate(from, to, fraction),
                    lerp_sample(from, to, fraction),
                    "{from} {to} {fraction:?}"
                );
            }
        }
    }
    for _ in 0..1_000_000 {
        let (from, to) = (random.next_u64() as i16, random.next_u64() as i16);
        let fraction = random.pick(&fractions);
        let fraction = if random.one_in(2) {
            fraction
        } else {
            random.unit()
        };
        assert_eq!(
            interpolate(from, to, fraction),
            lerp_sample(from, to, fraction),
            "{from} {to} {fraction:?}"
        );
    }
}

/// Gains for the gain proofs: every power of two an `f32` holds, values next
/// to 1, 0.5, 2 and to the boundaries between the exact forms, subnormals,
/// the gains of panned voices, specials, and random bit patterns.
fn gains(random: &mut TestRandom, random_patterns: usize) -> Vec<f32> {
    let mut gains = Vec::new();
    gains.extend((-149..=127).map(power_of_two));
    for centre in [
        1.0,
        0.5,
        2.0,
        power_of_two(-16),
        power_of_two(-15),
        power_of_two(22),
        power_of_two(23),
    ] {
        let bits = centre.to_bits();
        for bits in bits - 40..=bits + 40 {
            gains.push(f32::from_bits(bits));
        }
    }
    gains.extend([
        0.0,
        f32::from_bits(1),
        f32::from_bits(0x007f_ffff),
        f32::from_bits(0x0040_0000),
        f32::MIN_POSITIVE,
        f32::MAX,
        f32::INFINITY,
        f32::NAN,
        f32::from_bits(0x7f80_0001),
        f32::from_bits(0x7fc0_1234),
        0.35,
        1.0 / 3.0,
        0.1,
        0.999,
        1.37,
        3.7,
        8_388_607.5,
    ]);
    for _ in 0..64 {
        let params = PlayParams::default()
            .volume(random.unit())
            .pan(random.unit() * 2.0 - 1.0);
        let (left, right) = stereo_gains(params);
        gains.extend([left, right, params.volume]);
    }
    for _ in 0..random_patterns {
        gains.push(random.any_f32());
    }
    let negatives: Vec<f32> = gains.iter().map(|gain| -gain).collect();
    gains.extend(negatives);
    gains
}

/// `2^exponent`, built from its bits so that subnormal powers are exact.
fn power_of_two(exponent: i32) -> f32 {
    const MINIMUM_NORMAL_EXPONENT: i32 = -126;
    const SMALLEST_SUBNORMAL_EXPONENT: i32 = -149;
    if exponent < MINIMUM_NORMAL_EXPONENT {
        f32::from_bits(1 << (exponent - SMALLEST_SUBNORMAL_EXPONENT))
    } else {
        f32::from_bits(((exponent + 127) as u32) << 23)
    }
}

/// The exact form covers every finite gain below 2^23 in magnitude (and NaN,
/// as silence); the general expression covers the rest.
const FIRST_GAIN_WITHOUT_EXACT_FORM: f32 = 8_388_608.0;

fn assert_gain_matches_reference(gain: f32, samples: impl Iterator<Item = i16>) {
    let exact = ExactGain::new(gain);
    if exact.is_some() {
        assert!(
            gain.is_nan() || gain.abs() < FIRST_GAIN_WITHOUT_EXACT_FORM,
            "{gain:?}"
        );
    } else {
        assert!(
            gain.abs() >= FIRST_GAIN_WITHOUT_EXACT_FORM,
            "{gain:?} should be exact"
        );
    }
    let near_unity = exact.and_then(NearUnityGain::new);
    if near_unity.is_some() {
        assert!(
            gain.is_nan() || gain.abs() < 2.0,
            "{gain:?} is outside the near-unity range"
        );
    } else if exact.is_some() {
        assert!(
            gain.abs() >= 2.0 || gain.abs() < power_of_two(-7),
            "{gain:?}"
        );
    }
    let float = FloatGain::new(gain);
    for sample in samples {
        let applied = match exact {
            Some(exact) => exact.apply(sample),
            None => float.apply(sample),
        };
        if let Some(near_unity) = near_unity {
            assert_eq!(
                near_unity.apply(sample),
                applied,
                "near-unity form of {gain:?}"
            );
        }
        assert_eq!(
            applied,
            reference_contribution(sample, gain),
            "sample {sample} gain {gain:?} ({:#x})",
            gain.to_bits()
        );
    }
}

#[test]
fn gains_match_the_reference_for_every_sample() {
    let mut random = TestRandom::new(0x5eed_0102);
    let optimized = !cfg!(debug_assertions);
    let structured = gains(&mut random, 0);
    // Every sample for every structured gain in optimized builds; in debug
    // ones, for one gain in eight and a spread of samples for the others.
    for (index, &gain) in structured.iter().enumerate() {
        if optimized || index % 8 == 0 {
            assert_gain_matches_reference(gain, i16::MIN..=i16::MAX);
        } else {
            assert_gain_matches_reference(gain, (i16::MIN..=i16::MAX).step_by(97));
        }
    }
    // Random bit patterns: every sample in optimized builds, a spread of
    // samples (with the extremes and the values next to zero) in debug ones.
    let patterns = if optimized { 20_000 } else { 2_000 };
    for _ in 0..patterns {
        let gain = random.any_f32();
        if optimized {
            assert_gain_matches_reference(gain, i16::MIN..=i16::MAX);
        } else {
            let spread = (i16::MIN..=i16::MAX).step_by(251);
            let edges = [i16::MIN, i16::MIN + 1, -3, -2, -1, 0, 1, 2, 3, i16::MAX];
            assert_gain_matches_reference(gain, spread.chain(edges));
        }
    }
}

/// On the `i32` bus: inside its bound (the sum fits `i32`) the result is the
/// reference's `i64` sum; outside, the addition saturates at the `i32` limits.
#[test]
fn mixing_with_exact_gains_matches_the_wide_sum_inside_the_bound_and_saturates_outside() {
    let mut random = TestRandom::new(0x5eed_0103);
    for gain in gains(&mut random, 200) {
        let Some(exact) = ExactGain::new(gain) else {
            continue;
        };
        for current in [
            i32::MAX,
            i32::MAX - 1,
            i32::MIN,
            i32::MIN + 1,
            0,
            1 << 20,
            -(1 << 20),
        ] {
            for sample in [i16::MIN, -1, 1, i16::MAX] {
                let mixed = current.saturating_add(exact.apply(sample));
                let wide = mix_sample(current as i64, sample, gain);
                let contribution = mix_sample(0, sample, gain);
                if i32::try_from(wide).is_ok() && i32::try_from(contribution).is_ok() {
                    assert_eq!(mixed as i64, wide, "{current} {sample} {gain:?}");
                } else {
                    let clamped = contribution.clamp(i32::MIN as i64, i32::MAX as i64) as i32;
                    assert_eq!(
                        mixed,
                        current.saturating_add(clamped),
                        "{current} {sample} {gain:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn voice_gains_give_each_channel_the_reference_gain() {
    let mut random = TestRandom::new(0x5eed_0104);
    for _ in 0..20_000 {
        let params = PlayParams::default()
            .volume(random.volume())
            .pan(random.pan());
        let (left, right) = stereo_gains(params);
        for output_channels in 1..=4 {
            let gains = VoiceGains::new(params, output_channels);
            for channel in 0..output_channels {
                let reference_gain = if output_channels == 1 {
                    params.volume
                } else if channel == 0 {
                    left
                } else if channel == 1 {
                    right
                } else {
                    params.volume
                };
                for sample in [i16::MIN, -12_345, -1, 0, 1, 777, i16::MAX] {
                    let applied = match &gains {
                        VoiceGains::Unity(gains) => gains.channel(channel).apply(sample),
                        VoiceGains::NearUnity(gains) => gains.channel(channel).apply(sample),
                        VoiceGains::Exact(gains) => gains.channel(channel).apply(sample),
                        VoiceGains::Float(gains) => gains.channel(channel).apply(sample),
                    };
                    assert_eq!(
                        applied,
                        reference_contribution(sample, reference_gain),
                        "{params:?} channel {channel} of {output_channels}"
                    );
                }
            }
        }
    }
}

/// `NearUnityGain`'s two forms agree for every sample and multiplier: the
/// multipliers of every near-unity gain of the gain proofs, the edges of
/// the `i32` range and of the split at bit 16, and random `i32`s (the
/// argument in `apply_in_i32` holds for any `i32` multiplier).
#[test]
fn near_unity_forms_agree_for_every_sample() {
    let mut random = TestRandom::new(0x5eed_0105);
    let mut multipliers: Vec<i32> = gains(&mut random, 0)
        .into_iter()
        .filter_map(|gain| ExactGain::new(gain).and_then(NearUnityGain::new))
        .map(|gain| gain.multiplier)
        .collect();
    multipliers.extend([
        0,
        1,
        -1,
        i32::MAX,
        i32::MIN,
        i32::MIN + 1,
        0xffff,
        0x1_0000,
        -0x1_0000,
        -0xffff,
        0x3fff_ffff,
        0x4000_0000,
        -0x4000_0000,
        0x7fff_0000,
        -0x7fff_0000,
    ]);
    let random_multipliers = if cfg!(debug_assertions) {
        1_000
    } else {
        50_000
    };
    multipliers.extend((0..random_multipliers).map(|_| random.next_u64() as i32));
    for multiplier in multipliers {
        let gain = NearUnityGain { multiplier };
        for sample in i16::MIN..=i16::MAX {
            assert_eq!(
                gain.apply_in_i32(sample),
                gain.apply_in_i64(sample),
                "sample {sample} multiplier {multiplier:#x}"
            );
        }
    }
}

#[test]
fn unity_gain_is_the_reference_at_gain_one() {
    for sample in i16::MIN..=i16::MAX {
        assert_eq!(UnityGain.apply(sample), reference_contribution(sample, 1.0));
    }
    let gains = VoiceGains::new(PlayParams::default(), 2);
    assert!(matches!(gains, VoiceGains::Unity(_)));
    let panned = VoiceGains::new(PlayParams::default().pan(0.5), 2);
    assert!(matches!(panned, VoiceGains::NearUnity(_)));
}
