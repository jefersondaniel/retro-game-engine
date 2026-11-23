//! Game-fed PCM streams for the software mixer.
//!
//! A stream sound owns a fixed ring that `push_pcm` fills on the game thread.
//! Its one voice drains the ring at the stream's rate, resampled by linear
//! interpolation like every voice, and plays silence while the ring is empty,
//! keeping its place until more samples arrive. Nothing here allocates after
//! the stream is created.

use engine_core::{BackendSoundId, PcmStreamConfig, PlayParams};

use super::mixer::{lerp_sample, mix_sample, remix_sample, stereo_gains, MixFormat};
use super::pcm_ring::PcmRing;

#[cfg(test)]
mod differential_tests;
#[cfg(test)]
mod reference;

pub(super) struct PcmStreamSound {
    sample_rate: u32,
    channels: u16,
    ring: PcmRing,
}

impl PcmStreamSound {
    pub(super) fn new(config: PcmStreamConfig) -> Self {
        Self {
            sample_rate: config.sample_rate,
            channels: config.channels,
            ring: PcmRing::new(config.buffer_frames as usize * config.channels as usize),
        }
    }

    /// Appends whole frames from `samples`, as many as fit; returns how many.
    pub(super) fn push(&mut self, samples: &[i16]) -> usize {
        let channels = self.channels as usize;
        let frames = (samples.len() / channels).min(self.free_frames());
        self.ring.push(&samples[..frames * channels]);
        frames
    }

    pub(super) fn free_frames(&self) -> usize {
        self.ring.remaining() / self.channels as usize
    }

    fn available_frames(&self) -> usize {
        self.ring.len() / self.channels as usize
    }

    fn read_frame(&self, frame: usize) -> [i16; 2] {
        let channels = self.channels as usize;
        let mut samples = [0; 2];
        for (channel, sample) in samples.iter_mut().enumerate().take(channels) {
            *sample = self.ring.get(frame * channels + channel);
        }
        samples
    }
}

pub(super) struct PcmStreamPlayback {
    pub(super) sound_id: BackendSoundId,
    pub(super) params: PlayParams,
    pub(super) paused: bool,
    /// Position between the ring's first two frames, in `0.0..1.0` after
    /// each output frame consumes whole frames.
    position_frames: f64,
}

impl PcmStreamPlayback {
    pub(super) fn new(sound_id: BackendSoundId, params: PlayParams) -> Self {
        Self {
            sound_id,
            params,
            paused: false,
            position_frames: 0.0,
        }
    }

    /// Mixes what the ring holds into `output`; the rest stays silent. A
    /// stream voice never finishes on its own, so this never reports done.
    pub(super) fn mix_into(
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
            let available = sound.available_frames();
            if available == 0 {
                break;
            }
            // Interpolate toward the next frame; hold the last one until the
            // game pushes more.
            let current = sound.read_frame(0);
            let next = sound.read_frame(if available > 1 { 1 } else { 0 });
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

#[cfg(test)]
mod tests {
    use super::*;

    fn mono(rate: u32) -> MixFormat {
        MixFormat {
            sample_rate: rate,
            channels: 1,
        }
    }

    fn mix(
        playback: &mut PcmStreamPlayback,
        sound: &mut PcmStreamSound,
        frames: usize,
    ) -> Vec<i64> {
        let mut output = vec![0; frames];
        assert!(!playback.mix_into(&mut output, sound, mono(4)));
        output
    }

    #[test]
    fn pushes_fill_the_ring_up_to_its_capacity() {
        let mut sound = PcmStreamSound::new(PcmStreamConfig::new(4, 2).buffer_frames(3));
        assert_eq!(sound.free_frames(), 3);
        assert_eq!(sound.push(&[1, 1, 2, 2]), 2);
        assert_eq!(sound.push(&[3, 3, 4, 4]), 1);
        assert_eq!(sound.free_frames(), 0);
        assert_eq!(sound.push(&[5, 5]), 0);
    }

    #[test]
    fn voices_play_pushed_frames_then_silence_and_resume_with_new_pushes() {
        let mut sound = PcmStreamSound::new(PcmStreamConfig::new(4, 1).buffer_frames(8));
        let mut playback = PcmStreamPlayback::new(BackendSoundId::new(1), PlayParams::default());
        sound.push(&[10, 20, 30]);
        assert_eq!(mix(&mut playback, &mut sound, 5), vec![10, 20, 30, 0, 0]);
        assert_eq!(sound.free_frames(), 8);
        sound.push(&[40, 50]);
        assert_eq!(mix(&mut playback, &mut sound, 3), vec![40, 50, 0]);
    }

    #[test]
    fn slower_streams_interpolate_and_hold_their_last_frame() {
        // A 2 Hz stream into a 4 Hz mix: midpoints between frames.
        let mut sound = PcmStreamSound::new(PcmStreamConfig::new(2, 1).buffer_frames(8));
        let mut playback = PcmStreamPlayback::new(BackendSoundId::new(1), PlayParams::default());
        sound.push(&[0, 100]);
        assert_eq!(mix(&mut playback, &mut sound, 4), vec![0, 50, 100, 100]);
    }

    #[test]
    fn the_mix_path_does_not_allocate() {
        let mut sound = PcmStreamSound::new(PcmStreamConfig::new(4, 2).buffer_frames(64));
        let mut playback = PcmStreamPlayback::new(BackendSoundId::new(1), PlayParams::default());
        let samples = [7_i16; 64];
        let mut output = vec![0_i64; 32];
        let format = MixFormat {
            sample_rate: 4,
            channels: 2,
        };
        let allocations = crate::allocation_counter::count_allocations(|| {
            sound.push(&samples);
            playback.mix_into(&mut output, &mut sound, format);
        });
        assert_eq!(allocations, 0);
    }
}
