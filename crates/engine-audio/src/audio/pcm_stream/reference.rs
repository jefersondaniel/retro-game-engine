//! The pushed-PCM voice's mixer as it was before it was rewritten into runs,
//! kept as the reference the production mixer is tested against.
//!
//! One output frame at a time, reading the ring through `get` and consuming it
//! per frame, with the per-sample helpers of `mixer/reference.rs`.
//! `differential_tests.rs` requires `PcmStreamPlayback::mix_into` to give the
//! same samples, positions and ring state. Do not optimize or tidy it.

use super::super::mixer::reference::{lerp_sample, mix_sample, remix_sample, stereo_gains};
use super::super::mixer::MixFormat;
use super::{PcmStreamPlayback, PcmStreamSound};

impl PcmStreamSound {
    fn reference_available_frames(&self) -> usize {
        self.ring.len() / self.channels as usize
    }

    fn reference_read_frame(&self, frame: usize) -> [i16; 2] {
        let channels = self.channels as usize;
        let mut samples = [0; 2];
        for (channel, sample) in samples.iter_mut().enumerate().take(channels) {
            *sample = self.ring.get(frame * channels + channel);
        }
        samples
    }
}

impl PcmStreamPlayback {
    pub(in crate::audio) fn mix_into_reference(
        &mut self,
        output: &mut [i64],
        sound: &mut PcmStreamSound,
        mix_format: MixFormat,
    ) -> bool {
        let output_channels = mix_format.channels as usize;
        let source_channels = sound.channels as usize;
        let source_step = (sound.sample_rate as f64 / mix_format.sample_rate as f64)
            * self.params.pitch.max(0.0) as f64;
        if source_step == 0.0 || output_channels == 0 {
            return false;
        }
        let (left_gain, right_gain) = stereo_gains(self.params);

        for frame in output.chunks_mut(output_channels) {
            let available = sound.reference_available_frames();
            if available == 0 {
                break;
            }
            // Interpolate toward the next frame; hold the last one until the
            // game pushes more.
            let current = sound.reference_read_frame(0);
            let next = sound.reference_read_frame(if available > 1 { 1 } else { 0 });
            let fraction = self.position_frames as f32;
            for (channel, sample_out) in frame.iter_mut().enumerate() {
                let remix = |samples: &[i16; 2]| {
                    remix_sample(
                        &samples[..source_channels],
                        0,
                        source_channels,
                        channel,
                        output_channels,
                    )
                };
                let sample = lerp_sample(remix(&current), remix(&next), fraction);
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
            let consumed = (self.position_frames.floor() as usize).min(available);
            sound.ring.consume(consumed * source_channels);
            self.position_frames -= consumed as f64;
            if consumed == available {
                // Ran dry mid-step: start the next push at its first frame.
                self.position_frames = 0.0;
            }
        }
        false
    }
}
