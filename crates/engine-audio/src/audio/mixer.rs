//! Software mixer state for software host audio.
//!
//! This module owns backend-private resident sound and playback cursors. It has
//! no cpal, thread, or decoder dependencies, which keeps transport behavior
//! unit-testable without opening an OS audio device. Voices add to wide sample
//! accumulators; the backend clamps once when publishing final i16 output.
//! Voices resample by linear interpolation between a source frame and the
//! next one (the loop start at a loop's end), which keeps low-rate sounds from
//! the harsh aliasing of nearest-neighbor picks; at equal rates and pitch 1 the
//! output is the source, sample for sample.
//!
//! The mixer's output is a contract: every sample equals what the first,
//! frame-by-frame mixer gave, which is kept in `mixer/reference.rs` and
//! compared with this one by `mixer/differential_tests.rs`. Speed comes from
//! mixing in runs between boundaries with a loop chosen per voice per buffer
//! (`mix_frames.rs`) and from call-free arithmetic (`mix_arithmetic.rs`);
//! `stream.rs` and `pcm_stream.rs` do the same over their rings.

use engine_core::{BackendSoundId, DecodedPcm, LoopRegion, PlayParams};

use super::mix_arithmetic::{ChannelGains, Gain, VoiceGains};
use super::mix_blocks::{
    mix_resampled, mix_upsampled, PowerOfTwoStep, MAX_BLOCK_CHANNELS, RESAMPLE_IN_TWO_PASSES,
};
use super::mix_frames::{
    dispatch, mix_boundary_frame, mix_interpolated_frame, AnyShape, FrameShape, VoiceLoop,
};
#[cfg(test)]
use reference::remix_sample;

#[cfg(test)]
mod differential_tests;
#[cfg(test)]
pub(super) mod reference;

#[derive(Debug, Clone, Copy)]
pub(super) struct MixFormat {
    pub(super) sample_rate: u32,
    pub(super) channels: u16,
}

pub(super) struct ResidentSound {
    sample_rate: u32,
    channels: u16,
    samples: Vec<i16>,
    frames: usize,
}

impl ResidentSound {
    pub(super) fn from_pcm(pcm: DecodedPcm) -> Self {
        let channels = pcm.channels as usize;
        let frames = pcm.samples.len() / channels;
        Self {
            sample_rate: pcm.sample_rate,
            channels: pcm.channels,
            samples: pcm.samples,
            frames,
        }
    }
}

pub(super) struct Playback {
    pub(super) sound_id: BackendSoundId,
    position_frames: f64,
    pub(super) params: PlayParams,
    pub(super) paused: bool,
    loop_start_frame: Option<usize>,
    loop_end_frame: Option<usize>,
}

impl Playback {
    pub(super) fn new(
        sound_id: BackendSoundId,
        sound: &ResidentSound,
        params: PlayParams,
    ) -> anyhow::Result<Self> {
        let (loop_start_frame, loop_end_frame) = loop_region_frames(params.loop_region, sound)?;
        Ok(Self {
            sound_id,
            position_frames: 0.0,
            params,
            paused: false,
            loop_start_frame,
            loop_end_frame,
        })
    }

    /// Mixes the voice into `output` (interleaved frames of the mix format,
    /// the last one possibly partial); returns whether the voice finished.
    ///
    /// Most frames are mixed in runs: stretches where the position is far
    /// enough from every boundary (the loop end, the end of the sound) that
    /// the frame and the one after it are plain neighbours, which a tight
    /// loop compiled for the voice's layout and gain form mixes. The frames
    /// next to a boundary, and a partial frame at the end of the buffer, take
    /// the reference's per-frame steps in `mix_boundary_frame`. Both advance
    /// the `f64` position by the same additions in the same order as the
    /// reference, so positions and samples stay identical after any number of
    /// buffers.
    pub(super) fn mix_into(
        &mut self,
        output: &mut [i32],
        sound: &ResidentSound,
        mix_format: MixFormat,
    ) -> bool {
        if sound.frames == 0 {
            return true;
        }
        let output_channels = mix_format.channels as usize;
        let source_step = (sound.sample_rate as f64 / mix_format.sample_rate as f64)
            * self.params.pitch.max(0.0) as f64;
        if source_step == 0.0 {
            return false;
        }
        let gains = VoiceGains::new(self.params, output_channels);
        let shape = AnyShape {
            source_channels: sound.channels as usize,
            output_channels,
        };
        let whole_frames_length = output.len() - output.len() % output_channels;
        let (whole_frames, partial_frame) = output.split_at_mut(whole_frames_length);

        let mut mixed = 0;
        while mixed < whole_frames.len() {
            let run = ResidentRun {
                playback: self,
                sound,
                output: &mut whole_frames[mixed..],
                source_step,
            };
            mixed +=
                dispatch(run, shape.source_channels, output_channels, &gains) * output_channels;
            if mixed == whole_frames.len() {
                break;
            }
            let frame = &mut whole_frames[mixed..mixed + output_channels];
            if self.mix_boundary_frame(frame, sound, source_step, &gains, shape) {
                return true;
            }
            mixed += output_channels;
        }
        !partial_frame.is_empty()
            && self.mix_boundary_frame(partial_frame, sound, source_step, &gains, shape)
    }

    /// One output frame exactly as the reference mixed it, for the frames
    /// next to a boundary; returns whether the voice finished there.
    fn mix_boundary_frame(
        &mut self,
        frame: &mut [i32],
        sound: &ResidentSound,
        source_step: f64,
        gains: &VoiceGains,
        shape: AnyShape,
    ) -> bool {
        if self.rewind_if_loop_end(sound.frames) {
            return true;
        }
        // `as usize` truncates toward zero and saturates negatives and NaN
        // to 0, so it equals `floor() as usize` for every f64, without the
        // call `floor` is on 32-bit ARM.
        let source_frame = self.position_frames as usize;
        if source_frame >= sound.frames && self.advance_past_end(sound.frames) {
            return true;
        }
        let source_frame = self.position_frames as usize;
        if source_frame >= sound.frames {
            return true;
        }
        let next_frame = self.next_frame(source_frame, sound.frames);
        let fraction = (self.position_frames - source_frame as f64) as f32;
        let channels = shape.source_channels;
        mix_boundary_frame(
            gains,
            shape,
            frame,
            &sound.samples[source_frame * channels..][..channels],
            &sound.samples[next_frame * channels..][..channels],
            fraction,
        );
        self.position_frames += source_step;
        false
    }

    /// The frame playback reaches before it wraps or ends: the loop end when
    /// a loop region applies, otherwise the end of the sound. A frame below
    /// it and its successor are plain neighbours (`next_frame` returns
    /// `frame + 1` for every `frame + 1 < limit`).
    fn play_limit(&self, sound_frames: usize) -> usize {
        match (self.loop_start_frame, self.loop_end_frame) {
            (Some(start), Some(end)) if start < end && end <= sound_frames => end,
            _ => sound_frames,
        }
    }

    /// The frame that follows `frame` in playback order, which interpolation
    /// blends toward: the loop start at a loop region's end, the first frame
    /// at the end of a looping sound, and `frame` itself at a one-shot's end.
    fn next_frame(&self, frame: usize, sound_frames: usize) -> usize {
        let next = frame + 1;
        if let (Some(start), Some(end)) = (self.loop_start_frame, self.loop_end_frame) {
            if start < end && end <= sound_frames && next >= end {
                return start;
            }
        }
        if next < sound_frames {
            next
        } else if self.params.looping {
            0
        } else {
            frame
        }
    }

    fn rewind_if_loop_end(&mut self, sound_frames: usize) -> bool {
        if let (Some(start), Some(end)) = (self.loop_start_frame, self.loop_end_frame) {
            if start < end && end <= sound_frames && self.position_frames >= end as f64 {
                self.position_frames = start as f64
                    + (self.position_frames - start as f64).rem_euclid((end - start) as f64);
                return false;
            }
        }
        self.position_frames >= sound_frames as f64 && self.advance_past_end(sound_frames)
    }

    fn advance_past_end(&mut self, sound_frames: usize) -> bool {
        if let (Some(start), Some(end)) = (self.loop_start_frame, self.loop_end_frame) {
            if start < end && end <= sound_frames {
                self.position_frames = start as f64
                    + (self.position_frames - start as f64).rem_euclid((end - start) as f64);
                return false;
            }
        }
        if self.params.looping {
            self.position_frames %= sound_frames as f64;
            return false;
        }
        true
    }
}

/// The runs of one resident voice in one buffer: as many frames as fit
/// before the next boundary, mixed by a loop compiled for the voice's shape
/// and gain form. Returns the number of output frames mixed.
struct ResidentRun<'a> {
    playback: &'a mut Playback,
    sound: &'a ResidentSound,
    output: &'a mut [i32],
    source_step: f64,
}

impl VoiceLoop for ResidentRun<'_> {
    type Output = usize;

    fn run<S: FrameShape, G: Gain>(self, shape: S, gains: &ChannelGains<G>) -> usize {
        let Self {
            playback,
            sound,
            output,
            source_step,
        } = self;
        let source_channels = shape.source_channels();
        let output_channels = shape.output_channels();
        let limit = playback.play_limit(sound.frames);
        let position = playback.position_frames;

        // Equal rates at pitch 1 from a whole-frame position: the reference's
        // fraction is 0 on every frame (each addition of 1.0 to a whole
        // number below 2^53 is exact), so each frame is its source frame, and
        // every frame below `limit` is before any boundary (the loop and end
        // tests compare the position with `limit` or with larger values).
        // `n` additions of 1.0 give `position + n` exactly.
        let first = position as usize;
        if source_step == 1.0 && first as f64 == position && first < limit {
            let frames = (output.len() / output_channels).min(limit - first);
            let source =
                &sound.samples[first * source_channels..(first + frames) * source_channels];
            shape.accumulate_aligned(&mut output[..frames * output_channels], source, gains);
            playback.position_frames = position + frames as f64;
            return frames;
        }

        // Power-of-two upsampling (`mix_blocks.rs`) from a position on its
        // grid, `first + phase * step`: every position the reference reaches
        // in the run is a multiple of the step below 2^32, so each of its
        // additions is exact, and `n` of them give `position + n * step`.
        // The run ends where the interpolated loop below would, at the first
        // position that is not below `limit - 1`.
        let interior_end = (limit - 1) as f64;
        if let Some(step) = PowerOfTwoStep::new(source_step) {
            let steps = step.frames_per_source_frame();
            let phase_position = (position - first as f64) * steps as f64;
            let phase = phase_position as usize;
            if position < interior_end
                && phase as f64 == phase_position
                && shape.block_channels() <= MAX_BLOCK_CHANNELS
            {
                let frames = ((limit - 1 - first).saturating_mul(steps) - phase)
                    .min(output.len() / output_channels);
                mix_upsampled(
                    shape,
                    gains,
                    step,
                    &sound.samples,
                    first,
                    phase,
                    frames,
                    &mut output[..frames * output_channels],
                );
                playback.position_frames = position + frames as f64 * source_step;
                return frames;
            }
        }

        // Any other step: a frame whose position is below `limit - 1` has
        // its source frame and the next one below `limit`, so the reference's
        // boundary tests all pass and its next frame is the following one.
        // NaN positions fail the comparison and go to the boundary path: one
        // compare, where `is_nan() || >=` costs a second one per frame.
        // Two passes where they win (`mix_blocks.rs`), one pass otherwise.
        if RESAMPLE_IN_TWO_PASSES && shape.block_channels() <= MAX_BLOCK_CHANNELS {
            let mut position = position;
            let mixed = mix_resampled(
                shape,
                gains,
                &sound.samples,
                &mut position,
                source_step,
                interior_end,
                output,
            );
            playback.position_frames = position;
            return mixed;
        }
        let mut position = position;
        let mut mixed = 0;
        for frame in output.chunks_exact_mut(output_channels) {
            #[allow(clippy::neg_cmp_op_on_partial_ord)]
            if !(position < interior_end) {
                break;
            }
            let source_frame = position as usize;
            let fraction = (position - source_frame as f64) as f32;
            let pair = &sound.samples
                [source_frame * source_channels..(source_frame + 2) * source_channels];
            let (current, next) = pair.split_at(source_channels);
            mix_interpolated_frame(shape, frame, current, next, fraction, gains);
            position += source_step;
            mixed += 1;
        }
        playback.position_frames = position;
        mixed
    }
}

fn loop_region_frames(
    region: Option<LoopRegion>,
    sound: &ResidentSound,
) -> anyhow::Result<(Option<usize>, Option<usize>)> {
    let Some(region) = region else {
        return Ok((None, None));
    };
    let range = region
        .frame_range(sound.sample_rate, sound.frames as u64)
        .map_err(|error| anyhow::anyhow!("resident sound loop region: {error}"))?;
    Ok((Some(range.start as usize), Some(range.end as usize)))
}

pub(super) fn stereo_gains(params: PlayParams) -> (f32, f32) {
    let pan = params.pan.clamp(-1.0, 1.0);
    let left = if pan > 0.0 { 1.0 - pan } else { 1.0 };
    let right = if pan < 0.0 { 1.0 + pan } else { 1.0 };
    (params.volume * left, params.volume * right)
}

pub(super) fn output_sample(sample: i32) -> i16 {
    sample.clamp(i16::MIN as i32, i16::MAX as i32) as i16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stereo_to_mono_helper_averages_both_channels_and_truncates_toward_zero() {
        let samples = [0, 20_000, -20_000, 19_999];

        assert_eq!(remix_sample(&samples, 0, 2, 0, 1), 10_000);
        assert_eq!(remix_sample(&samples, 1, 2, 0, 1), 0);
    }

    #[test]
    fn resident_stereo_to_mono_averages_both_channels() -> anyhow::Result<()> {
        let format = MixFormat {
            sample_rate: 48_000,
            channels: 1,
        };
        let sound = ResidentSound::from_pcm(DecodedPcm::new(
            48_000,
            2,
            vec![0, 20_000, -20_000, 19_999],
        )?);
        let mut playback = Playback::new(BackendSoundId::new(1), &sound, PlayParams::default())?;
        let mut output = vec![0; 3];

        assert!(playback.mix_into(&mut output, &sound, format));
        assert_eq!(output, vec![10_000, 0, 0]);
        Ok(())
    }

    #[test]
    fn mixer_reports_finished_one_shot() -> anyhow::Result<()> {
        let format = MixFormat {
            sample_rate: 48_000,
            channels: 2,
        };
        let sound = ResidentSound::from_pcm(DecodedPcm::new(48_000, 1, vec![10, 20])?);
        let mut playback = Playback::new(BackendSoundId::new(1), &sound, PlayParams::default())?;
        let mut output = vec![0; 8];

        assert!(playback.mix_into(&mut output, &sound, format));
        assert_eq!(output[0], 10);
        assert_eq!(output[1], 10);
        assert_eq!(output[2], 20);
        assert_eq!(output[3], 20);
        Ok(())
    }

    #[test]
    fn loop_region_rewinds_to_start() -> anyhow::Result<()> {
        let format = MixFormat {
            sample_rate: 10,
            channels: 1,
        };
        let sound = ResidentSound::from_pcm(DecodedPcm::new(10, 1, vec![1, 2, 3, 4])?);
        let params = PlayParams::default().loop_region(LoopRegion::seconds(0.1..0.3)?);
        let mut playback = Playback::new(BackendSoundId::new(1), &sound, params)?;
        let mut output = vec![0; 6];

        assert!(!playback.mix_into(&mut output, &sound, format));
        assert_eq!(output, vec![1, 2, 3, 2, 3, 2]);
        Ok(())
    }

    /// The i32 bus's bound (see `mix_scratch` in `mod.rs`): sums that stay
    /// inside `i32` are exact and independent of voice order; a sum that
    /// leaves it saturates, and then the order of the voices shows.
    #[test]
    fn the_i32_bus_is_exact_inside_its_bound_and_saturates_outside() -> anyhow::Result<()> {
        let format = MixFormat {
            sample_rate: 10,
            channels: 1,
        };
        let sound = ResidentSound::from_pcm(DecodedPcm::new(10, 1, vec![30_000])?);
        let mix = |volumes: &[f32]| -> anyhow::Result<i32> {
            let mut bus = [0];
            for &volume in volumes {
                let params = PlayParams::default().volume(volume);
                Playback::new(BackendSoundId::new(1), &sound, params)?
                    .mix_into(&mut bus, &sound, format);
            }
            Ok(bus[0])
        };
        // Inside: 30,000 at volume 30,000 is 9e8; two of them fit in i32.
        for order in [
            [30_000.0, 30_000.0, -30_000.0],
            [-30_000.0, 30_000.0, 30_000.0],
        ] {
            assert_eq!(mix(&order)?, 900_000_000);
        }
        // Outside: 30,000 at volume 40,000 is 1.2e9; two of them leave i32.
        assert_eq!(mix(&[40_000.0, 40_000.0])?, i32::MAX);
        assert_eq!(mix(&[-40_000.0, -40_000.0])?, i32::MIN);
        // Their exact sum is 0 in either order; saturating, it depends on it.
        assert_eq!(mix(&[-40_000.0, 40_000.0, 40_000.0, -40_000.0])?, 0);
        assert_eq!(
            mix(&[40_000.0, 40_000.0, -40_000.0, -40_000.0])?,
            (i32::MAX as i64 - 2_400_000_000) as i32
        );
        // A single contribution beyond i32 is clamped to it.
        assert_eq!(mix(&[1e10])?, i32::MAX);
        Ok(())
    }

    #[test]
    fn pan_applies_stereo_gains() {
        let (left, right) = stereo_gains(PlayParams::default().volume(0.5).pan(1.0));

        assert_eq!(left, 0.0);
        assert_eq!(right, 0.5);
    }
}

#[cfg(test)]
mod regressions {
    use super::*;

    #[test]
    fn narrow_region_wraps_multiple_spans_at_changed_pitch() -> anyhow::Result<()> {
        let sound = ResidentSound::from_pcm(DecodedPcm::new(10, 1, vec![1, 2, 3, 4])?);
        for pitch in [2.0, 5.0] {
            let params = PlayParams::default()
                .loop_region(LoopRegion::seconds(0.1..0.2)?)
                .pitch(pitch);
            let mut playback = Playback::new(BackendSoundId::new(1), &sound, params)?;
            let mut output = [0; 8];
            assert!(!playback.mix_into(
                &mut output,
                &sound,
                MixFormat {
                    sample_rate: 10,
                    channels: 1
                }
            ));
            assert_eq!(output, [1, 2, 2, 2, 2, 2, 2, 2]);
        }
        Ok(())
    }

    #[test]
    fn representable_clip_endpoints_are_valid_loop_bounds() -> anyhow::Result<()> {
        for (frames, end) in [(1, 0.1), (2, 0.2)] {
            let sound = ResidentSound::from_pcm(DecodedPcm::new(10, 1, vec![7; frames])?);
            let params = PlayParams::default().loop_region(LoopRegion::seconds(0.0..end)?);
            let mut playback = Playback::new(BackendSoundId::new(1), &sound, params)?;
            let mut output = [0; 8];
            assert!(!playback.mix_into(
                &mut output,
                &sound,
                MixFormat {
                    sample_rate: 10,
                    channels: 1
                }
            ));
            assert_eq!(output, [7; 8]);
        }
        Ok(())
    }

    #[test]
    fn invalid_duration_and_rounded_empty_regions_are_rejected() -> anyhow::Result<()> {
        let sound = ResidentSound::from_pcm(DecodedPcm::new(10, 1, vec![1; 10])?);
        for range in [2.0..3.0, 0.5..1.1, 0.01..0.02] {
            let params = PlayParams::default().loop_region(LoopRegion::seconds(range)?);
            assert!(Playback::new(BackendSoundId::new(1), &sound, params).is_err());
        }
        Ok(())
    }

    #[test]
    fn wide_mix_cancels_before_clipping_independent_of_voice_order() {
        // One voice's contribution at gain 1, added to the i32 bus as the
        // mixer adds it.
        let mix_sample = |sum: i32, sample: i16, gain: f32| {
            let gain = super::super::mix_arithmetic::ExactGain::new(gain).expect("exact");
            sum.saturating_add(super::super::mix_arithmetic::Gain::apply(&gain, sample))
        };
        for voices in [
            [30_000, 30_000, -30_000],
            [30_000, -30_000, 30_000],
            [-30_000, 30_000, 30_000],
        ] {
            let mixed = voices
                .into_iter()
                .fold(0, |sum, sample| mix_sample(sum, sample, 1.0));
            assert_eq!(output_sample(mixed), 30_000);
        }
        assert_eq!(output_sample(mix_sample(30_000, 30_000, 1.0)), i16::MAX);
        assert_eq!(output_sample(mix_sample(-30_000, -30_000, 1.0)), i16::MIN);
    }
}
