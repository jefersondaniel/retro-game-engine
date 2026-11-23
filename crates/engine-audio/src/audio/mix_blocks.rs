//! Resampling in two passes through a block on the stack.
//!
//! Interpolating and applying gains in one loop keeps the loop scalar: the
//! interpolation reads source frames at positions that do not advance one
//! frame per output frame, and on 32-bit ARM float arithmetic never
//! vectorises. Split in two, the second pass is the equal-rate loop
//! (`FrameShape::accumulate_aligned`), which does vectorise: the first pass
//! writes the interpolated samples into a block of `i16` frames, and the
//! second adds them to the bus with the voice's gains.
//!
//! The block holds the samples the reference interpolated: the source
//! channels, or for stereo into mono the mean of both channels, which the
//! reference took before interpolating (`FrameShape::block_channels`).
//!
//! The first pass here is power-of-two upsampling: steps of exactly 1/2, 1/4
//! or 1/8 source frames per output frame, from a position on that grid (a
//! 22,050 Hz or 11,025 Hz effect mixed at 44,100 Hz at pitch 1). There every
//! fraction is `k / 2^shift`, and `interpolate_at_phase` computes the
//! reference's interpolation in integers, without a float or a gather.

use super::mix_arithmetic::{interpolate, ChannelGains, Gain};
use super::mix_frames::FrameShape;

/// Samples in a block: 2 KB of stack, about 512 stereo output frames.
const BLOCK_SAMPLES: usize = 1024;

/// The most channels a block takes; layouts with more mix in one pass.
pub(super) const MAX_BLOCK_CHANNELS: usize = 8;

/// Whether resampling a source of `source_channels` channels at other steps
/// also goes through a block (`mix_resampled`), in a layout whose block
/// takes `block_channels` channels.
///
/// - 32-bit ARM with NEON: mono sources only. Measured on devices, 16
///   voices, microseconds per buffer against the one-pass loop: 22,050 Hz
///   mono into 48 kHz 932 against 1,009 on a Cortex-A7 and 513 against 638
///   on a Cortex-A53; but 44.1 kHz stereo into 48 kHz 1,342 against 1,251
///   on the Cortex-A7 (7% slower) and 781 against 802 on the Cortex-A53.
///   Instruction counts favoured stereo too (56 against 71 per frame), so
///   the loss is in the core, not the count. Stereo into mono was not
///   measured and keeps the one-pass loop with the other stereo sources.
/// - x86-64: every layout a block takes; callgrind counts 1,518 against
///   1,668 instructions per frame for 16 stereo voices into 48 kHz and
///   1,260 against 1,300 for mono.
/// - 32-bit ARM without NEON: never. The gather and the block's stores and
///   loads cost what they save (49 against 46 instructions per output frame
///   for mono into mono, 57 against 57 for mono into stereo, 77 against 74
///   for stereo). AArch64 has not been measured and keeps one pass too.
#[inline(always)]
pub(super) fn resample_in_two_passes(source_channels: usize, block_channels: usize) -> bool {
    if cfg!(mix_on_arm_neon) {
        source_channels == 1
    } else if cfg!(any(target_arch = "x86_64", target_arch = "x86")) {
        block_channels <= MAX_BLOCK_CHANNELS
    } else {
        false
    }
}

/// The largest power-of-two step handled: 1/8 source frame per output frame.
const LARGEST_STEP_SHIFT: u32 = 3;

/// A source step of exactly `2^-shift` frames per output frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PowerOfTwoStep {
    shift: u32,
}

impl PowerOfTwoStep {
    /// The step, when `step` is 1/2, 1/4 or 1/8 exactly.
    pub(super) fn new(step: f64) -> Option<Self> {
        (1..=LARGEST_STEP_SHIFT)
            .map(|shift| Self { shift })
            .find(|power| power.step() == step)
    }

    fn step(self) -> f64 {
        1.0 / self.frames_per_source_frame() as f64
    }

    /// Output frames per source frame: `2^shift`.
    pub(super) fn frames_per_source_frame(self) -> usize {
        1 << self.shift
    }

    fn phase_mask(self) -> usize {
        self.frames_per_source_frame() - 1
    }
}

/// The reference's `interpolate(from, to, phase / 2^shift)`, for `shift` in
/// `1..=3` and `phase` in `0..2^shift`, in integers.
///
/// Why it is equal. The reference computes `from + (to - from) * fraction`
/// in `f32` and rounds it half away from zero. With `fraction = phase /
/// 2^shift`, every step of that is exact: `to - from` is an integer below
/// `2^16` in magnitude, its product with `phase / 2^shift` is an integer
/// below `2^19` divided by `2^shift`, and adding `from` gives `blended /
/// 2^shift` with `blended = from * 2^shift + (to - from) * phase`, an integer
/// below `2^19` in magnitude, so below the 24 bits of an `f32` significand.
/// The reference's result is then the exact rounding of `blended / 2^shift`
/// half away from zero, which is `(blended + 2^(shift-1) - [blended < 0]) >>
/// shift` with an arithmetic (flooring) shift. The value lies between `from`
/// and `to`, so it fits `i16`. `mix_blocks/tests.rs` checks every difference
/// `to - from` against a dense set of `from` for every phase.
#[inline(always)]
pub(super) fn interpolate_at_phase(from: i16, to: i16, phase: usize, shift: u32) -> i16 {
    let from = from as i32;
    let blended = (from << shift) + (to as i32 - from) * phase as i32;
    let half = 1 << (shift - 1);
    ((blended + half + (blended >> 31)) >> shift) as i16
}

/// Mixes `frames` output frames of a voice upsampled by `step`, the first
/// one `first_phase` output frames after source frame `first_frame`, in
/// blocks: interpolated into the block, then added with the gains.
///
/// Every source frame read and the one after it must be plain neighbours
/// below the voice's play limit; the caller checks the last one.
#[allow(clippy::too_many_arguments)]
#[inline(always)]
pub(super) fn mix_upsampled<S: FrameShape, G: Gain>(
    shape: S,
    gains: &ChannelGains<G>,
    step: PowerOfTwoStep,
    source: &[i16],
    first_frame: usize,
    first_phase: usize,
    frames: usize,
    output: &mut [i32],
) {
    let block_channels = shape.block_channels();
    let output_channels = shape.output_channels();
    let block_frames = BLOCK_SAMPLES / block_channels;
    let mut block = [0_i16; BLOCK_SAMPLES];
    let mut mixed = 0;
    while mixed < frames {
        let count = (frames - mixed).min(block_frames);
        let block = &mut block[..count * block_channels];
        upsample(shape, step, source, first_frame, first_phase + mixed, block);
        shape.accumulate_block(
            &mut output[mixed * output_channels..(mixed + count) * output_channels],
            block,
            gains,
        );
        mixed += count;
    }
}

/// Fills `block` with the interpolated frames from `index` output frames
/// after source frame `first_frame`: frame by frame up to the first whole
/// source frame and after the last one, and a whole source frame's output
/// frames at a time in between.
#[inline(always)]
fn upsample<S: FrameShape>(
    shape: S,
    step: PowerOfTwoStep,
    source: &[i16],
    first_frame: usize,
    index: usize,
    block: &mut [i16],
) {
    let block_channels = shape.block_channels();
    let frames = block.len() / block_channels;
    let frame_at = |index: usize, block: &mut [i16]| {
        let frame = first_frame + (index >> step.shift);
        let phase = index & step.phase_mask();
        let source_channels = shape.source_channels();
        let current = &source[frame * source_channels..][..source_channels];
        let next = &source[(frame + 1) * source_channels..][..source_channels];
        for (channel, sample) in block.iter_mut().enumerate() {
            *sample = interpolate_at_phase(
                shape.block_sample(current, channel),
                shape.block_sample(next, channel),
                phase,
                step.shift,
            );
        }
    };
    let mut index = index;
    let mut written = 0;
    while written < frames && index & step.phase_mask() != 0 {
        frame_at(
            index,
            &mut block[written * block_channels..][..block_channels],
        );
        written += 1;
        index += 1;
    }
    let groups = (frames - written) >> step.shift;
    let grouped = groups << step.shift;
    let group_block = &mut block[written * block_channels..(written + grouped) * block_channels];
    let first_source_frame = first_frame + (index >> step.shift);
    match step.shift {
        1 => upsample_whole_frames::<S, 2>(shape, source, first_source_frame, group_block),
        2 => upsample_whole_frames::<S, 4>(shape, source, first_source_frame, group_block),
        _ => upsample_whole_frames::<S, 8>(shape, source, first_source_frame, group_block),
    }
    written += grouped;
    index += grouped;
    while written < frames {
        frame_at(
            index,
            &mut block[written * block_channels..][..block_channels],
        );
        written += 1;
        index += 1;
    }
}

/// Fills `block` with `STEPS` output frames per source frame from
/// `first_frame` on: each source frame and the next one read once, as two
/// contiguous slices.
#[inline(always)]
fn upsample_whole_frames<S: FrameShape, const STEPS: usize>(
    shape: S,
    source: &[i16],
    first_frame: usize,
    block: &mut [i16],
) {
    let shift = STEPS.trailing_zeros();
    let source_channels = shape.source_channels();
    let block_channels = shape.block_channels();
    let groups = block.len() / (STEPS * block_channels);
    let current = &source[first_frame * source_channels..(first_frame + groups) * source_channels];
    let next =
        &source[(first_frame + 1) * source_channels..(first_frame + 1 + groups) * source_channels];
    for ((group, current), next) in block
        .chunks_exact_mut(STEPS * block_channels)
        .zip(current.chunks_exact(source_channels))
        .zip(next.chunks_exact(source_channels))
    {
        for channel in 0..block_channels {
            let from = shape.block_sample(current, channel);
            let to = shape.block_sample(next, channel);
            // Phase 0 is `from` itself (`interpolate_at_phase` returns it).
            group[channel] = from;
            for phase in 1..STEPS {
                group[phase * block_channels + channel] =
                    interpolate_at_phase(from, to, phase, shift);
            }
        }
    }
}

/// Mixes the frames of a voice at any step in two passes: the reference's
/// interpolation into the block, frame by frame from `position` (which it
/// advances by `step` per frame, as the reference does) while the position
/// is below `interior_end`, then the equal-rate loop over the block.
/// Returns the frames mixed.
#[inline(always)]
pub(super) fn mix_resampled<S: FrameShape, G: Gain>(
    shape: S,
    gains: &ChannelGains<G>,
    source: &[i16],
    position: &mut f64,
    step: f64,
    interior_end: f64,
    output: &mut [i32],
) -> usize {
    let source_channels = shape.source_channels();
    let block_channels = shape.block_channels();
    let output_channels = shape.output_channels();
    let block_frames = BLOCK_SAMPLES / block_channels;
    let frames = output.len() / output_channels;
    let mut block = [0_i16; BLOCK_SAMPLES];
    let mut at = *position;
    let mut mixed = 0;
    while mixed < frames {
        let count = (frames - mixed).min(block_frames);
        let mut written = 0;
        for frame in block[..count * block_channels].chunks_exact_mut(block_channels) {
            #[allow(clippy::neg_cmp_op_on_partial_ord)]
            if !(at < interior_end) {
                break;
            }
            let source_frame = at as usize;
            let fraction = (at - source_frame as f64) as f32;
            let pair =
                &source[source_frame * source_channels..(source_frame + 2) * source_channels];
            let (current, next) = pair.split_at(source_channels);
            for (channel, sample) in frame.iter_mut().enumerate() {
                *sample = interpolate(
                    shape.block_sample(current, channel),
                    shape.block_sample(next, channel),
                    fraction,
                );
            }
            at += step;
            written += 1;
        }
        shape.accumulate_block(
            &mut output[mixed * output_channels..(mixed + written) * output_channels],
            &block[..written * block_channels],
            gains,
        );
        mixed += written;
        if written < count {
            break;
        }
    }
    *position = at;
    mixed
}

#[cfg(test)]
mod tests;
