//! The streamed voice's mixer as it was before it was rewritten into runs,
//! kept as the reference the production mixer is tested against.
//!
//! One output frame at a time, reading the ring through `get` and consuming it
//! per frame, with the per-sample helpers of `mixer/reference.rs`. It shares
//! the transport code (`drain_available_messages`, the consumer state) with
//! production, which the rewrite did not touch. `tests/differential.rs`
//! requires `StreamedPlayback::mix_into` to give the same samples, positions,
//! rings and states. Do not optimize or tidy it.

use super::super::mixer::reference::{lerp_sample, mix_sample, remix_sample, stereo_gains};
use super::super::mixer::MixFormat;
use super::{worker, StreamedPlayback};

impl StreamedPlayback {
    pub(in crate::audio) fn mix_into_reference(
        &mut self,
        output: &mut [i64],
        mix_format: MixFormat,
    ) -> bool {
        let mut message_budget = worker::MAX_STREAM_MESSAGES_PER_MIX;
        #[cfg(test)]
        {
            self.messages_drained_last_mix = 0;
        }
        self.drain_available_messages(&mut message_budget);
        if self.has_failed() {
            return true;
        }

        let Some(source_sample_rate) = self.source_sample_rate else {
            return self.is_complete();
        };
        let Some(source_channels) = self.source_channels else {
            return self.is_complete();
        };
        let output_channels = mix_format.channels as usize;
        if output_channels == 0 || source_channels == 0 {
            return true;
        }
        let source_step = (source_sample_rate as f64 / mix_format.sample_rate as f64)
            * self.params.pitch.max(0.0) as f64;
        if source_step == 0.0 {
            return false;
        }
        // Not in the mixer as it was: the start rule (`holds_start` in
        // `stream.rs`), so that the differential tests compare the mix after
        // the same start. With the frames a step passes beyond the ring
        // (below), it is one of the two changes to this copy.
        if self.holds_start(output.len().div_ceil(output_channels), source_step) {
            return self.is_complete();
        }
        let (left_gain, right_gain) = stereo_gains(self.params);

        for frame in output.chunks_mut(output_channels) {
            if self.reference_available_frames() == 0 {
                self.drain_available_messages(&mut message_budget);
                if self.has_failed() {
                    return true;
                }
                if self.reference_available_frames() == 0 {
                    break;
                }
            }

            let source_frame = self.position_frames.floor() as usize;
            if source_frame >= self.reference_available_frames() {
                // Not in the mixer as it was, like the consume below.
                let queued = self.reference_available_frames();
                self.source_samples
                    .consume(queued * source_channels as usize);
                self.position_frames -= queued as f64;
                break;
            }
            // Interpolate toward the next decoded frame; hold the last one
            // until more arrives (or at the end of the stream).
            let next_frame = if source_frame + 1 < self.reference_available_frames() {
                source_frame + 1
            } else {
                source_frame
            };
            let fraction = (self.position_frames - source_frame as f64) as f32;
            let read_frame = |frame: usize| {
                let mut samples = [0_i16; 2];
                for (source_channel, sample) in samples
                    .iter_mut()
                    .enumerate()
                    .take(source_channels as usize)
                {
                    *sample = self
                        .source_samples
                        .get(frame * source_channels as usize + source_channel);
                }
                samples
            };
            let (current, next) = (read_frame(source_frame), read_frame(next_frame));
            for (channel, sample_out) in frame.iter_mut().enumerate() {
                let remix = |samples: &[i16; 2]| {
                    remix_sample(
                        &samples[..source_channels as usize],
                        0,
                        source_channels as usize,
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
            // Not in the mixer as it was: it subtracted every frame passed
            // from the position, even those beyond the ring, and so resumed
            // on the wrong frame after running dry at a step above one. Now
            // only the queued frames passed are consumed and subtracted.
            let consumed_frames =
                (self.position_frames.floor() as usize).min(self.reference_available_frames());
            if consumed_frames > 0 {
                self.source_samples
                    .consume(consumed_frames * source_channels as usize);
                self.position_frames -= consumed_frames as f64;
            }
        }

        self.is_complete()
    }

    fn reference_available_frames(&self) -> usize {
        let channels = self.source_channels.unwrap_or(1) as usize;
        self.source_samples.len() / channels
    }
}
