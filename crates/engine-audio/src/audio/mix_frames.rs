//! One output frame of one voice, and the choice of inner loop.
//!
//! Every voice kind (resident, streamed, pushed PCM) mixes a frame the same
//! way: each output channel takes a sample from the source frame (the remix),
//! interpolates it toward the next source frame, applies its gain and adds the
//! result to the bus with saturation. This file holds that frame arithmetic,
//! written once, and the dispatch that picks, once per voice per buffer, which
//! compiled copy of a voice's loop runs:
//!
//! - [`FixedShape`] for the four layouts games use (mono or stereo source into
//!   mono or stereo output). The channel counts are constants there, so the
//!   compiler unrolls the channel loop and the remix, the gain choice and the
//!   bounds checks leave the per-sample code.
//! - [`AnyShape`] for every other layout, with the counts known at run time.
//!
//! Unity gains (`UnityGain`) and gains from `2^-7` up to 2 (`NearUnityGain`)
//! get a copy of the loop per fixed shape; the rarer exact gains outside that range and the gains in the
//! general form share the run-time shape.
//!
//! The loops themselves (how a voice walks its source and advances its
//! position) belong to each voice kind; they implement [`VoiceLoop`].

use super::mix_arithmetic::{interpolate, ChannelGains, Gain, VoiceGains};

/// A source and output channel layout.
pub(super) trait FrameShape: Copy {
    fn source_channels(self) -> usize;
    fn output_channels(self) -> usize;

    /// Mixes every whole frame of `output`, each lying exactly on the frame
    /// of `source` with the same index (equal rates at pitch 1): what
    /// `mix_aligned_frame` gives for each. This is the equal-rate inner loop,
    /// written over slices so that the compiler can vectorise it.
    fn accumulate_aligned<G: Gain>(
        self,
        output: &mut [i32],
        source: &[i16],
        gains: &ChannelGains<G>,
    );

    /// Whether the remix takes the mean of a stereo source for a mono
    /// output, which the reference did before interpolating.
    #[inline(always)]
    fn averages_stereo(self) -> bool {
        self.source_channels() == 2 && self.output_channels() == 1
    }

    /// Channels of an interpolated block (`mix_blocks.rs`): the samples the
    /// reference interpolated, one for stereo into mono, the source's
    /// channels otherwise.
    #[inline(always)]
    fn block_channels(self) -> usize {
        if self.averages_stereo() {
            1
        } else {
            self.source_channels()
        }
    }

    /// Channel `channel` of a source frame as an interpolated block holds
    /// it.
    #[inline(always)]
    fn block_sample(self, frame: &[i16], channel: usize) -> i16 {
        if self.averages_stereo() {
            channel_sample(self, frame, 0)
        } else {
            frame[channel]
        }
    }

    /// Adds a block of interpolated frames (`block_channels` each) to
    /// `output` with the gains: the equal-rate loop over the block.
    fn accumulate_block<G: Gain>(self, output: &mut [i32], block: &[i16], gains: &ChannelGains<G>);
}

/// A layout known when the mixer is compiled.
#[derive(Clone, Copy)]
pub(super) struct FixedShape<const SOURCE_CHANNELS: usize, const OUTPUT_CHANNELS: usize>;

impl<const SOURCE_CHANNELS: usize, const OUTPUT_CHANNELS: usize> FrameShape
    for FixedShape<SOURCE_CHANNELS, OUTPUT_CHANNELS>
{
    #[inline(always)]
    fn source_channels(self) -> usize {
        SOURCE_CHANNELS
    }

    #[inline(always)]
    fn output_channels(self) -> usize {
        OUTPUT_CHANNELS
    }

    /// Frames as arrays of the layout's channel counts: no bounds check and
    /// no channel loop is left per frame, and the loop vectorises where the
    /// target has integer vectors (four frames at a time on 32-bit NEON).
    #[inline(always)]
    fn accumulate_aligned<G: Gain>(
        self,
        output: &mut [i32],
        source: &[i16],
        gains: &ChannelGains<G>,
    ) {
        let (frames, _) = output.as_chunks_mut::<OUTPUT_CHANNELS>();
        let (sources, _) = source.as_chunks::<SOURCE_CHANNELS>();
        for (frame, current) in frames.iter_mut().zip(sources) {
            mix_aligned_frame(self, frame, current, gains);
        }
    }

    #[inline(always)]
    fn accumulate_block<G: Gain>(self, output: &mut [i32], block: &[i16], gains: &ChannelGains<G>) {
        if self.averages_stereo() {
            FixedShape::<1, OUTPUT_CHANNELS>.accumulate_aligned(output, block, gains);
        } else {
            self.accumulate_aligned(output, block, gains);
        }
    }
}

/// A layout known only when the voice plays.
#[derive(Clone, Copy)]
pub(super) struct AnyShape {
    pub(super) source_channels: usize,
    pub(super) output_channels: usize,
}

impl FrameShape for AnyShape {
    #[inline(always)]
    fn source_channels(self) -> usize {
        self.source_channels
    }

    #[inline(always)]
    fn output_channels(self) -> usize {
        self.output_channels
    }

    #[inline(always)]
    fn accumulate_aligned<G: Gain>(
        self,
        output: &mut [i32],
        source: &[i16],
        gains: &ChannelGains<G>,
    ) {
        for (frame, current) in output
            .chunks_exact_mut(self.output_channels)
            .zip(source.chunks_exact(self.source_channels))
        {
            mix_aligned_frame(self, frame, current, gains);
        }
    }

    #[inline(always)]
    fn accumulate_block<G: Gain>(self, output: &mut [i32], block: &[i16], gains: &ChannelGains<G>) {
        let shape = AnyShape {
            source_channels: self.block_channels(),
            output_channels: self.output_channels,
        };
        shape.accumulate_aligned(output, block, gains);
    }
}

/// The sample output channel `channel` takes from a source frame, as the
/// reference `remix_sample` chose it: the mean of both channels, truncated
/// toward zero, for stereo into mono; otherwise the source channel of the
/// same number, or the last source channel for output channels the source
/// does not have.
#[inline(always)]
fn channel_sample<S: FrameShape>(shape: S, frame: &[i16], channel: usize) -> i16 {
    if shape.averages_stereo() {
        return ((frame[0] as i32 + frame[1] as i32) / 2) as i16;
    }
    frame[channel.min(shape.source_channels() - 1)]
}

/// Mixes one frame interpolated between `current` and `next` source frames.
///
/// `output` is one output frame, or the first channels of one when a buffer
/// ends inside a frame; each channel gets what the reference gave it.
#[inline(always)]
pub(super) fn mix_interpolated_frame<S: FrameShape, G: Gain>(
    shape: S,
    output: &mut [i32],
    current: &[i16],
    next: &[i16],
    fraction: f32,
    gains: &ChannelGains<G>,
) {
    for (channel, mixed) in output.iter_mut().enumerate() {
        let sample = interpolate(
            channel_sample(shape, current, channel),
            channel_sample(shape, next, channel),
            fraction,
        );
        *mixed = mixed.saturating_add(gains.channel(channel).apply(sample));
    }
}

/// Mixes one frame that lies exactly on the source frame `current`: the
/// reference's interpolation returned `current` itself when the fraction was
/// zero, which it always is at equal rates and pitch 1.
#[inline(always)]
fn mix_aligned_frame<S: FrameShape, G: Gain>(
    shape: S,
    output: &mut [i32],
    current: &[i16],
    gains: &ChannelGains<G>,
) {
    for (channel, mixed) in output.iter_mut().enumerate() {
        let sample = channel_sample(shape, current, channel);
        *mixed = mixed.saturating_add(gains.channel(channel).apply_in_lanes(sample));
    }
}

/// Mixes `current` and `next` frames with run-time layout, for the frames a
/// voice mixes one at a time at its boundaries.
pub(super) fn mix_boundary_frame(
    gains: &VoiceGains,
    shape: AnyShape,
    output: &mut [i32],
    current: &[i16],
    next: &[i16],
    fraction: f32,
) {
    match gains {
        VoiceGains::Unity(gains) => {
            mix_interpolated_frame(shape, output, current, next, fraction, gains)
        }
        VoiceGains::NearUnity(gains) => {
            mix_interpolated_frame(shape, output, current, next, fraction, gains)
        }
        VoiceGains::Exact(gains) => {
            mix_interpolated_frame(shape, output, current, next, fraction, gains)
        }
        VoiceGains::Float(gains) => {
            mix_interpolated_frame(shape, output, current, next, fraction, gains)
        }
    }
}

/// A voice's inner loop, compiled once per shape and gain form.
pub(super) trait VoiceLoop {
    type Output;
    fn run<S: FrameShape, G: Gain>(self, shape: S, gains: &ChannelGains<G>) -> Self::Output;
}

/// Runs `voice_loop` in the copy compiled for this layout and gain form.
pub(super) fn dispatch<L: VoiceLoop>(
    voice_loop: L,
    source_channels: usize,
    output_channels: usize,
    gains: &VoiceGains,
) -> L::Output {
    let any = AnyShape {
        source_channels,
        output_channels,
    };
    match gains {
        VoiceGains::Unity(gains) => match (source_channels, output_channels) {
            (1, 1) => voice_loop.run(FixedShape::<1, 1>, gains),
            (1, 2) => voice_loop.run(FixedShape::<1, 2>, gains),
            (2, 1) => voice_loop.run(FixedShape::<2, 1>, gains),
            (2, 2) => voice_loop.run(FixedShape::<2, 2>, gains),
            _ => voice_loop.run(any, gains),
        },
        VoiceGains::NearUnity(gains) => match (source_channels, output_channels) {
            (1, 1) => voice_loop.run(FixedShape::<1, 1>, gains),
            (1, 2) => voice_loop.run(FixedShape::<1, 2>, gains),
            (2, 1) => voice_loop.run(FixedShape::<2, 1>, gains),
            (2, 2) => voice_loop.run(FixedShape::<2, 2>, gains),
            _ => voice_loop.run(any, gains),
        },
        VoiceGains::Exact(gains) => voice_loop.run(any, gains),
        VoiceGains::Float(gains) => voice_loop.run(any, gains),
    }
}
