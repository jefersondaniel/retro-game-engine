//! Proofs of the integer interpolation against the reference's float one.
//!
//! The interpolation depends on `from` and `to - from` only through
//! `from * 2^shift + (to - from) * phase`; the tests check every difference
//! `to - from` with a dense set of `from` (both ends of its range, zero, and
//! a stride through it) for every phase of every step, and one test, ignored
//! by default for its length, checks every pair. The argument in
//! `interpolate_at_phase` covers the pairs between: no step of the float
//! computation rounds, so nothing depends on the value of `from` beyond
//! that sum.

use super::super::mixer::reference::lerp_sample;
use super::{interpolate_at_phase, PowerOfTwoStep, LARGEST_STEP_SHIFT};

/// The reference's fraction at `phase` output frames after a source frame,
/// for a step of `2^-shift`: the position's distance from its frame, exact.
fn fraction(phase: usize, shift: u32) -> f32 {
    (phase as f64 / (1_u32 << shift) as f64) as f32
}

fn check(from: i16, to: i16) {
    for shift in 1..=LARGEST_STEP_SHIFT {
        for phase in 0..1 << shift {
            assert_eq!(
                interpolate_at_phase(from, to, phase, shift),
                lerp_sample(from, to, fraction(phase, shift)),
                "from {from} to {to} phase {phase}/{}",
                1 << shift
            );
        }
    }
}

#[test]
fn interpolation_at_a_phase_matches_the_reference_for_every_difference() {
    let stride = if cfg!(debug_assertions) { 4_093 } else { 251 };
    for difference in -(u16::MAX as i32)..=u16::MAX as i32 {
        let lowest = (i16::MIN as i32).max(i16::MIN as i32 - difference);
        let highest = (i16::MAX as i32).min(i16::MAX as i32 - difference);
        let edges = [lowest, lowest + 1, highest - 1, highest, 0, -1, 1];
        let strided = (lowest..=highest).step_by(stride);
        for from in edges.into_iter().chain(strided) {
            if (lowest..=highest).contains(&from) {
                check(from as i16, (from + difference) as i16);
            }
        }
    }
}

#[test]
#[ignore = "every pair of samples: about a minute in release"]
fn interpolation_at_a_phase_matches_the_reference_for_every_pair() {
    for from in i16::MIN..=i16::MAX {
        for to in i16::MIN..=i16::MAX {
            check(from, to);
        }
    }
}

#[test]
fn only_exact_power_of_two_steps_are_recognised() {
    for (step, frames) in [(0.5, Some(2)), (0.25, Some(4)), (0.125, Some(8))] {
        assert_eq!(
            PowerOfTwoStep::new(step).map(PowerOfTwoStep::frames_per_source_frame),
            frames
        );
    }
    for step in [
        1.0,
        2.0,
        0.0625,
        0.5 + f64::EPSILON,
        0.25 - f64::EPSILON / 4.0,
        0.3,
        f64::NAN,
    ] {
        assert_eq!(PowerOfTwoStep::new(step), None, "{step}");
    }
}
