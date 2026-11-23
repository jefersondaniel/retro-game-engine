//! The resident voice's mixer as it was before it was rewritten into runs,
//! kept as the reference the production mixer is tested against.
//!
//! This is the old code, one output frame at a time: `floor` for positions,
//! `round` for the interpolation and for the gain, the remix and the gain
//! chosen per sample. `differential_tests.rs` mixes the same voices through it
//! and through `Playback::mix_into` and requires the same samples and the same
//! positions after every buffer. Its value is that it is unchanged: do not
//! optimize or tidy it. The per-sample helpers here are also the reference for
//! the arithmetic's unit proofs (`mix_arithmetic/tests.rs`) and for the
//! streamed and pushed voices' references.

use engine_core::PlayParams;

use super::{MixFormat, Playback, ResidentSound};

impl Playback {
    // Kept as it was, nested `if` included.
    #[allow(clippy::collapsible_if)]
    pub(in crate::audio) fn mix_into_reference(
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
            if self.reference_rewind_if_loop_end(sound.frames) {
                finished = true;
                break;
            }
            let source_frame = self.position_frames.floor() as usize;
            if source_frame >= sound.frames {
                if self.reference_advance_past_end(sound.frames) {
                    finished = true;
                    break;
                }
            }
            let source_frame = self.position_frames.floor() as usize;
            if source_frame >= sound.frames {
                finished = true;
                break;
            }

            let next_frame = self.reference_next_frame(source_frame, sound.frames);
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

    fn reference_next_frame(&self, frame: usize, sound_frames: usize) -> usize {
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

    fn reference_rewind_if_loop_end(&mut self, sound_frames: usize) -> bool {
        if let (Some(start), Some(end)) = (self.loop_start_frame, self.loop_end_frame) {
            if start < end && end <= sound_frames && self.position_frames >= end as f64 {
                self.position_frames = start as f64
                    + (self.position_frames - start as f64).rem_euclid((end - start) as f64);
                return false;
            }
        }
        self.position_frames >= sound_frames as f64 && self.reference_advance_past_end(sound_frames)
    }

    fn reference_advance_past_end(&mut self, sound_frames: usize) -> bool {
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

pub(in crate::audio) fn stereo_gains(params: PlayParams) -> (f32, f32) {
    let pan = params.pan.clamp(-1.0, 1.0);
    let left = if pan > 0.0 { 1.0 - pan } else { 1.0 };
    let right = if pan < 0.0 { 1.0 + pan } else { 1.0 };
    (params.volume * left, params.volume * right)
}

pub(in crate::audio) fn remix_sample(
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
pub(in crate::audio) fn lerp_sample(from: i16, to: i16, fraction: f32) -> i16 {
    if fraction == 0.0 {
        return from;
    }
    (from as f32 + (to as f32 - from as f32) * fraction).round() as i16
}

pub(in crate::audio) fn mix_sample(current: i64, incoming: i16, gain: f32) -> i64 {
    current.saturating_add((incoming as f64 * gain as f64).round() as i64)
}
