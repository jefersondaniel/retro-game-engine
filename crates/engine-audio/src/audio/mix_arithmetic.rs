//! Per-sample arithmetic of the software mixer, without library calls.
//!
//! Every function here returns exactly what the mixer's first arithmetic
//! returned (kept as the reference in `mixer/reference.rs`) for every input
//! the mixer can give it, and says why; `mix_arithmetic/tests.rs` checks each
//! claim against the reference over every sample and a large set of gains, and
//! the rounding over every `f32` an interpolation can produce.
//!
//! The reason for this file is 32-bit ARM. ARMv7 has no instruction that
//! rounds a float to an integer, and no conversion from `f64` to a 64-bit
//! integer, so `f32::round`, `f64::round` and `f64 as i64` are calls into the
//! runtime there (`roundf`, `round`, `__aeabi_d2lz`): three calls for every
//! mixed sample. The forms here are a few inline instructions on every target.
//!
//! - [`interpolate`]: linear interpolation between two source samples, in
//!   `f32` as before, rounded half away from zero inline.
//! - [`ExactGain`]: a gain applied to a sample with an integer multiply and an
//!   integer rounding shift.
//! - [`UnityGain`]: a gain of exactly 1.
//! - [`NearUnityGain`]: the same as `ExactGain`, with a constant shift, for
//!   the gains from `2^-7` up to 2 that games use, in a form that vectorises
//!   in 32-bit lanes.
//! - [`FloatGain`]: the old expression, for the gains `ExactGain` does not
//!   cover (magnitudes of 2^23 and above, and infinities).
//! - [`VoiceGains`]: one voice's gains for one buffer, in the one form that
//!   covers all of them, chosen before the voice's samples are mixed.

use engine_core::PlayParams;

use super::mixer::stereo_gains;

/// The largest `f32` below one half: `0.5 - 2^-25`.
///
/// `trunc(value + copysign(ROUNDING_OFFSET, value))` is `value` rounded half
/// away from zero, as `f32::round` rounds, for every `f32` (it is the formula
/// of the `roundf` that Rust links on targets without a rounding instruction,
/// compiler-builtins' `libm/src/math/generic/round.rs`). Why the offset is
/// just under a half: with exactly a half, `0.49999997 + 0.5` rounds up to
/// `1.0` and would truncate to 1 instead of 0. With it, a value whose fraction
/// is below a half stays below the next integer once the offset is added,
/// and a value whose fraction is a half or more comes within `2^-25` of the
/// next integer, and the sum rounds to it (for 0.5 the sum is a tie between
/// `1 - 2^-24` and 1, which rounds to the even one, 1).
const ROUNDING_OFFSET: f32 = 0.5 - 0.25 * f32::EPSILON;

/// Blends `from` toward `to` by `fraction`, exactly as the reference
/// `lerp_sample` does, for `fraction` in `0.0..=1.0` or NaN (the only
/// fractions the mixer computes: the distance of a position from the frame
/// below it, or NaN when the position itself is NaN).
///
/// Why it is equal:
/// - The blend is the same `f32` expression, so `value` is the same `f32`.
/// - With `fraction` in `0.0..=1.0`, `value` lies between `from` and `to`
///   (each `f32` operation rounds monotonically and `from`, `to` and their
///   difference are exact), so it is in `-32768.0..=32767.0`. Rounding it
///   half away from zero gives an integer in the same range, so the
///   truncating `as i32 as i16` gives what the saturating `round() as i16`
///   gave. A NaN `value` gives 0 both ways.
/// - The reference returns `from` itself when `fraction` is zero. Here the
///   blend is then `from + 0.0` or `from + -0.0`, which is `from`, and
///   rounding an integer returns it.
#[inline(always)]
pub(super) fn interpolate(from: i16, to: i16, fraction: f32) -> i16 {
    let value = from as f32 + (to as f32 - from as f32) * fraction;
    round_sample(value)
}

/// `value.round() as i16` for every `value` in `-32768.0..=32767.0` and NaN.
#[inline(always)]
pub(super) fn round_sample(value: f32) -> i16 {
    (value + ROUNDING_OFFSET.copysign(value)) as i32 as i16
}

/// How a gain is applied to one sample: the reference's contribution
/// `(sample as f64 * gain as f64).round() as i64`, clamped to `i32` for the
/// `i32` mix bus (see the bus's bound in `mod.rs`).
pub(super) trait Gain {
    /// The contribution, in the form cheapest one sample at a time.
    fn apply(&self, sample: i16) -> i32;

    /// The same value, in the form cheapest in a loop the compiler
    /// vectorises.
    #[inline(always)]
    fn apply_in_lanes(&self, sample: i16) -> i32 {
        self.apply(sample)
    }
}

/// Bits of an `f32`'s stored mantissa.
const F32_MANTISSA_BITS: u32 = 23;
/// An `f32`'s exponent field for infinities and NaNs.
const F32_EXPONENT_SPECIAL: u32 = 0xff;
/// Exponent bias plus mantissa bits: a normal `f32` with exponent field `e`
/// and 24-bit significand `m` is `m * 2^(e - SIGNIFICAND_SHIFT_BASE)`.
const SIGNIFICAND_SHIFT_BASE: i32 = 127 + F32_MANTISSA_BITS as i32;
/// `|sample * significand|` is at most `2^15 * (2^24 - 1)`, below `2^39`: from
/// a shift of 40 the rounded result is 0 for every sample.
const FIRST_SHIFT_ROUNDING_TO_ZERO: i32 = 40;

/// A gain as an integer multiplier and a right shift: `gain` is exactly
/// `multiplier * 2^-shift`, with `shift` in `1..=39`.
///
/// Why this gives the reference's result: an `f32` is a 24-bit significand
/// times a power of two, so `sample * gain` needs at most 16 + 24 = 40 bits
/// of significand and the reference's `f64` product is exact; the product
/// `sample * multiplier` here is the same number times `2^shift`, exact in
/// `i64`. What is left is rounding `product / 2^shift` half away from zero:
/// for a non-negative product, adding half of `2^shift` and shifting right
/// (a floor division) rounds halves up; for a negative one, adding one less
/// rounds halves down, away from zero, because the shift floors toward
/// negative infinity. The result is below `2^39` in magnitude, so the
/// reference's saturating `as i64` never saturated it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ExactGain {
    multiplier: i32,
    shift: u32,
    /// Half of `2^shift`, added before the shift.
    rounding: i64,
}

impl ExactGain {
    /// A gain whose every contribution rounds to zero: zero itself, NaN
    /// (`sample * NaN` is NaN, which the reference converted to 0), and
    /// magnitudes below `2^-16`.
    const SILENT: Self = Self {
        multiplier: 0,
        shift: 1,
        rounding: 1,
    };

    /// The exact form of `gain`, or `None` for the gains it cannot express:
    /// infinities, whose products saturate, and magnitudes of `2^23` and
    /// above, whose shift would not be positive (`FloatGain` applies those).
    pub(super) fn new(gain: f32) -> Option<Self> {
        let bits = gain.to_bits();
        let exponent = (bits >> F32_MANTISSA_BITS) & F32_EXPONENT_SPECIAL;
        let stored_mantissa = bits & ((1 << F32_MANTISSA_BITS) - 1);
        if exponent == F32_EXPONENT_SPECIAL {
            return if stored_mantissa == 0 {
                None
            } else {
                Some(Self::SILENT)
            };
        }
        // Zeros and subnormals: below 2^-126, every contribution is 0.
        if exponent == 0 {
            return Some(Self::SILENT);
        }
        let shift = SIGNIFICAND_SHIFT_BASE - exponent as i32;
        if shift <= 0 {
            return None;
        }
        if shift >= FIRST_SHIFT_ROUNDING_TO_ZERO {
            return Some(Self::SILENT);
        }
        let significand = (stored_mantissa | (1 << F32_MANTISSA_BITS)) as i32;
        let multiplier = if gain.is_sign_negative() {
            -significand
        } else {
            significand
        };
        let shift = shift as u32;
        Some(Self {
            multiplier,
            shift,
            rounding: 1 << (shift - 1),
        })
    }
}

impl Gain for ExactGain {
    #[inline(always)]
    fn apply(&self, sample: i16) -> i32 {
        let product = sample as i64 * self.multiplier as i64;
        // `product >> 63` is -1 for a negative product and 0 otherwise.
        let rounded = (product + self.rounding + (product >> 63)) >> self.shift;
        rounded.clamp(i32::MIN as i64, i32::MAX as i64) as i32
    }
}

/// The fixed right shift of [`NearUnityGain`].
const NEAR_UNITY_SHIFT: u32 = 30;
/// `ExactGain` shifts from 23 (gains in `1.0..2.0`) to 30 (gains in
/// `2^-7..2^-6`) fit a 24-bit significand scaled to `NEAR_UNITY_SHIFT` in an
/// `i32`: the significand is below `2^24` and is shifted left by at most 7.
const NEAR_UNITY_SHIFTS: std::ops::RangeInclusive<u32> = 23..=NEAR_UNITY_SHIFT;

/// An `ExactGain` from `2^-7` up to (not including) 2, about -42 dB to +6 dB:
/// the volumes and pans games use. Its multiplier is scaled to a fixed shift
/// of 30, so the rounding constant and the shift are constants in the mixing
/// loop: on 32-bit ARM a 64-bit shift by a variable amount is about a dozen
/// instructions with conditional execution, by a constant one about three.
///
/// Why it equals `ExactGain`: `multiplier * 2^-30` is the same number as the
/// exact form's `significand * 2^-shift` (the significand shifted left by
/// `30 - shift`, losing no bit), and the rounding is the same half away from
/// zero of the same rational number. Zero contributions (`ExactGain::SILENT`)
/// keep a multiplier of 0, which rounds to 0 at any shift.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct NearUnityGain {
    multiplier: i32,
}

impl NearUnityGain {
    pub(super) fn new(exact: ExactGain) -> Option<Self> {
        if exact.multiplier == 0 {
            return Some(Self { multiplier: 0 });
        }
        NEAR_UNITY_SHIFTS.contains(&exact.shift).then(|| Self {
            multiplier: exact.multiplier << (NEAR_UNITY_SHIFT - exact.shift),
        })
    }
}

/// Whether `NearUnityGain` uses its form in 32-bit lanes (`apply_in_i32`)
/// rather than its 64-bit product (`apply_in_i64`) in vectorised loops. Both
/// give the same value for every sample and multiplier; which is faster
/// depends on the target:
/// the 32-bit form vectorises four samples at a time on 32-bit NEON (where
/// LLVM does not vectorise the 64-bit product: it moves each lane out to a
/// scalar multiply) and on x86-64; without NEON on 32-bit ARM the 64-bit
/// product is one `smull` and the fewest instructions, and on AArch64 it
/// vectorises with widening multiplies. `build.rs` sets `mix_on_arm_neon`,
/// because stable Rust does not expose NEON to `cfg(target_feature)` on
/// 32-bit ARM.
const NEAR_UNITY_IN_I32: bool = cfg!(any(
    mix_on_arm_neon,
    target_arch = "x86_64",
    target_arch = "x86",
    all(target_arch = "wasm32", target_feature = "simd128")
));

impl NearUnityGain {
    const ROUNDING: i64 = 1 << (NEAR_UNITY_SHIFT - 1);

    /// The rounding of `sample * multiplier / 2^30` half away from zero,
    /// with a 64-bit product.
    #[inline(always)]
    pub(super) fn apply_in_i64(&self, sample: i16) -> i32 {
        let product = sample as i64 * self.multiplier as i64;
        // Below 2 in gain, the result is at most 2^16 in magnitude: no clamp.
        ((product + Self::ROUNDING + (product >> 63)) >> NEAR_UNITY_SHIFT) as i32
    }

    /// The same value with 32-bit products only, for every `i16` sample
    /// and every `i32` multiplier.
    ///
    /// Why it is equal. Split the multiplier at bit 16: `m = h * 2^16 + l`
    /// with `h = m >> 16` in `-2^15..2^15` and `l` in `0..2^16`. Then
    /// `a = s * h` is at most `2^30` and `b = s * l` lies strictly inside
    /// `±2^31`, so neither overflows, and `s * m = a * 2^16 + b`. Carry the
    /// high part of `b` into `a`: with `c = a + (b >> 16)` (which fits:
    /// `|b >> 16| <= 2^15`) and `b_low = b & 0xffff`, `s * m = c * 2^16 +
    /// b_low` with `b_low` in `0..2^16`, so `s * m` is negative exactly when
    /// `c` is. Split `c` at bit 14: `c = (c >> 14) * 2^14 + c_low`. Then
    /// `s * m + 2^29 - [s * m < 0] = (c >> 14) * 2^30 + d` with `d = c_low *
    /// 2^16 + b_low + 2^29 - [c < 0]`, and `d` lies in
    /// `2^29 - 1 .. 2^30 + 2^29`, inside `i32`. Floor-dividing by `2^30`
    /// (which is what `apply_in_i64`'s shift does) gives `(c >> 14) + (d >>
    /// 30)`. `mix_arithmetic/tests.rs` checks it against `apply_in_i64` for
    /// every sample and a large set of multipliers, random ones included.
    #[inline(always)]
    pub(super) fn apply_in_i32(&self, sample: i16) -> i32 {
        const LOW_BITS: i32 = 16;
        const LOW_MASK: i32 = (1 << LOW_BITS) - 1;
        const CARRY_BITS: i32 = NEAR_UNITY_SHIFT as i32 - LOW_BITS;
        const CARRY_MASK: i32 = (1 << CARRY_BITS) - 1;
        let sample = sample as i32;
        let high = sample * (self.multiplier >> LOW_BITS);
        let low = sample * (self.multiplier & LOW_MASK);
        let carried = high + (low >> LOW_BITS);
        let remainder = ((carried & CARRY_MASK) << LOW_BITS)
            + (low & LOW_MASK)
            + Self::ROUNDING as i32
            + (carried >> 31);
        (carried >> CARRY_BITS) + (remainder >> NEAR_UNITY_SHIFT)
    }
}

impl Gain for NearUnityGain {
    #[inline(always)]
    fn apply(&self, sample: i16) -> i32 {
        self.apply_in_i64(sample)
    }

    #[inline(always)]
    fn apply_in_lanes(&self, sample: i16) -> i32 {
        if NEAR_UNITY_IN_I32 {
            self.apply_in_i32(sample)
        } else {
            self.apply_in_i64(sample)
        }
    }
}

/// A gain of exactly 1: the sample itself, which is what the reference's
/// `(sample as f64 * 1.0).round()` gives. No multiply, so its loops are the
/// cheapest; a centred voice at volume 1 has gain 1 on both channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct UnityGain;

impl Gain for UnityGain {
    #[inline(always)]
    fn apply(&self, sample: i16) -> i32 {
        sample as i32
    }
}

/// The reference expression, for the gains `ExactGain` does not cover.
#[derive(Debug, Clone, Copy)]
pub(super) struct FloatGain {
    gain: f64,
}

impl FloatGain {
    fn new(gain: f32) -> Self {
        Self {
            // Exact: every f32 is an f64.
            gain: gain as f64,
        }
    }
}

impl Gain for FloatGain {
    #[inline(always)]
    fn apply(&self, sample: i16) -> i32 {
        // `as i32` saturates at the `i32` limits (NaN gives 0), which is the
        // reference's saturating `as i64` clamped to `i32`, without the call
        // `as i64` is on 32-bit ARM.
        (sample as f64 * self.gain).round() as i32
    }
}

/// The gain of each output channel of one voice: channel 0, channel 1, and
/// every channel after them. A mono output uses only `first`.
#[derive(Debug, Clone, Copy)]
pub(super) struct ChannelGains<G> {
    pub(super) first: G,
    pub(super) second: G,
    pub(super) rest: G,
}

impl<G> ChannelGains<G> {
    #[inline(always)]
    pub(super) fn channel(&self, channel: usize) -> &G {
        match channel {
            0 => &self.first,
            1 => &self.second,
            _ => &self.rest,
        }
    }
}

/// One voice's gains for one buffer, in one form for all channels, so that
/// the form is chosen once and not per sample.
#[derive(Debug, Clone, Copy)]
pub(super) enum VoiceGains {
    Unity(ChannelGains<UnityGain>),
    NearUnity(ChannelGains<NearUnityGain>),
    Exact(ChannelGains<ExactGain>),
    Float(ChannelGains<FloatGain>),
}

impl VoiceGains {
    /// The gains the reference applied: the volume on a mono output; the
    /// panned left and right gains on channels 0 and 1 of a wider output and
    /// the volume on the channels after them.
    pub(super) fn new(params: PlayParams, output_channels: usize) -> Self {
        let (left, right) = stereo_gains(params);
        let (first, second) = if output_channels == 1 {
            (params.volume, params.volume)
        } else {
            (left, right)
        };
        let rest = params.volume;
        if [first, second, rest] == [1.0; 3] {
            return Self::Unity(ChannelGains {
                first: UnityGain,
                second: UnityGain,
                rest: UnityGain,
            });
        }
        let (Some(exact_first), Some(exact_second), Some(exact_rest)) = (
            ExactGain::new(first),
            ExactGain::new(second),
            ExactGain::new(rest),
        ) else {
            return Self::Float(ChannelGains {
                first: FloatGain::new(first),
                second: FloatGain::new(second),
                rest: FloatGain::new(rest),
            });
        };
        match (
            NearUnityGain::new(exact_first),
            NearUnityGain::new(exact_second),
            NearUnityGain::new(exact_rest),
        ) {
            (Some(first), Some(second), Some(rest)) => Self::NearUnity(ChannelGains {
                first,
                second,
                rest,
            }),
            _ => Self::Exact(ChannelGains {
                first: exact_first,
                second: exact_second,
                rest: exact_rest,
            }),
        }
    }
}

#[cfg(test)]
mod tests;
