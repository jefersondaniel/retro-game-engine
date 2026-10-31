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

use engine_core::{BackendSoundId, DecodedPcm, LoopRegion, PlayParams};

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

    pub(super) fn mix_into(
        &mut self,
        output: &mut [i64],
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
        let (left_gain, right_gain) = stereo_gains(self.params);
        let mut finished = false;

        for frame in output.chunks_mut(output_channels) {
            if self.rewind_if_loop_end(sound.frames) {
                finished = true;
                break;
            }
            let source_frame = self.position_frames.floor() as usize;
            if source_frame >= sound.frames {
                if self.advance_past_end(sound.frames) {
                    finished = true;
                    break;
                }
            }
            let source_frame = self.position_frames.floor() as usize;
            if source_frame >= sound.frames {
                finished = true;
                break;
            }

            let next_frame = self.next_frame(source_frame, sound.frames);
            let fraction = (self.position_frames - source_frame as f64) as f32;
            for (channel, sample_out) in frame.iter_mut().enumerate() {
                let remix = |frame| {
                    remix_sample(
                        &sound.samples,
                        frame,
                        sound.channels as usize,
                        channel,
                        output_channels,
                    )
                };
                let sample = lerp_sample(remix(source_frame), remix(next_frame), fraction);
                let gain = if output_channels == 1 {
                    self.params.volume
                } else if channel == 0 {
                    left_gain
                } else if channel == 1 {
                    right_gain
                } else {
                    self.params.volume
                };
                *sample_out = mix_sample(*sample_out, sample, gain);
            }

            self.position_frames += source_step;
        }

        finished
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

fn loop_region_frames(
    region: Option<LoopRegion>,
    sound: &ResidentSound,
) -> anyhow::Result<(Option<usize>, Option<usize>)> {
    let Some(region) = region else {
        return Ok((None, None));
    };
    // Bounds are public f32 seconds: compare at that precision before checking
    // the rounded sample-frame interval below.
    let duration = (sound.frames as f64 / sound.sample_rate as f64) as f32;
    if region.start_seconds() >= duration || region.end_seconds() > duration {
        anyhow::bail!("loop region exceeds resident sound duration {duration}s");
    }
    let start = (region.start_seconds() * sound.sample_rate as f32).round() as usize;
    let end = (region.end_seconds() * sound.sample_rate as f32).round() as usize;
    if start >= end || end > sound.frames {
        anyhow::bail!("loop region is empty or out of range after conversion to sample frames");
    }
    Ok((Some(start), Some(end)))
}

pub(super) fn stereo_gains(params: PlayParams) -> (f32, f32) {
    let pan = params.pan.clamp(-1.0, 1.0);
    let left = if pan > 0.0 { 1.0 - pan } else { 1.0 };
    let right = if pan < 0.0 { 1.0 + pan } else { 1.0 };
    (params.volume * left, params.volume * right)
}

pub(super) fn remix_sample(
    samples: &[i16],
    source_frame: usize,
    source_channels: usize,
    output_channel: usize,
    output_channels: usize,
) -> i16 {
    let frame_start = source_frame * source_channels;
    if source_channels == 2 && output_channels == 1 {
        let left = samples[frame_start];
        let right = samples[frame_start + 1];
        return ((left as i32 + right as i32) / 2) as i16;
    }

    let source_channel = output_channel.min(source_channels - 1);
    samples[frame_start + source_channel]
}

/// Blend `from` toward `to` by `fraction` in `0.0..1.0`; 0 returns `from`
/// exactly.
pub(super) fn lerp_sample(from: i16, to: i16, fraction: f32) -> i16 {
    if fraction == 0.0 {
        return from;
    }
    (from as f32 + (to as f32 - from as f32) * fraction).round() as i16
}

pub(super) fn mix_sample(current: i64, incoming: i16, gain: f32) -> i64 {
    current.saturating_add((incoming as f64 * gain as f64).round() as i64)
}

pub(super) fn output_sample(sample: i64) -> i16 {
    sample.clamp(i16::MIN as i64, i16::MAX as i64) as i16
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
