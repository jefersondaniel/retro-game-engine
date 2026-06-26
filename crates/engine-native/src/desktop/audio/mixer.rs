//! Software mixer state for native desktop audio.
//!
//! This module owns backend-private resident sound and playback cursors. It has
//! no cpal, thread, or decoder dependencies, which keeps transport behavior
//! unit-testable without opening an OS audio device.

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

    fn sample(&self, frame: usize, channel: usize) -> i16 {
        let source_channel = channel.min(self.channels as usize - 1);
        self.samples[frame * self.channels as usize + source_channel]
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
    pub(super) fn new(sound_id: BackendSoundId, sound: &ResidentSound, params: PlayParams) -> Self {
        let (loop_start_frame, loop_end_frame) = loop_region_frames(params.loop_region, sound);
        Self {
            sound_id,
            position_frames: 0.0,
            params,
            paused: false,
            loop_start_frame,
            loop_end_frame,
        }
    }

    pub(super) fn mix_into(
        &mut self,
        output: &mut [i16],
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

            for (channel, sample_out) in frame.iter_mut().enumerate() {
                let sample = if sound.channels == 1 {
                    sound.sample(source_frame, 0)
                } else {
                    sound.sample(source_frame, channel.min(sound.channels as usize - 1))
                };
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

    fn rewind_if_loop_end(&mut self, sound_frames: usize) -> bool {
        if let (Some(start), Some(end)) = (self.loop_start_frame, self.loop_end_frame) {
            if start < end && end <= sound_frames && self.position_frames >= end as f64 {
                let overshoot = self.position_frames - end as f64;
                self.position_frames = start as f64 + overshoot.max(0.0);
                return false;
            }
        }
        self.position_frames >= sound_frames as f64 && self.advance_past_end(sound_frames)
    }

    fn advance_past_end(&mut self, sound_frames: usize) -> bool {
        if let (Some(start), Some(end)) = (self.loop_start_frame, self.loop_end_frame) {
            if start < end && end <= sound_frames {
                let overshoot = self.position_frames - end as f64;
                self.position_frames = start as f64 + overshoot.max(0.0);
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
) -> (Option<usize>, Option<usize>) {
    let Some(region) = region else {
        return (None, None);
    };
    let start = (region.start_seconds() * sound.sample_rate as f32).round() as usize;
    let end = (region.end_seconds() * sound.sample_rate as f32).round() as usize;
    if start < end && end <= sound.frames {
        (Some(start), Some(end))
    } else {
        (None, None)
    }
}

pub(super) fn stereo_gains(params: PlayParams) -> (f32, f32) {
    let pan = params.pan.clamp(-1.0, 1.0);
    let left = if pan > 0.0 { 1.0 - pan } else { 1.0 };
    let right = if pan < 0.0 { 1.0 + pan } else { 1.0 };
    (params.volume * left, params.volume * right)
}

pub(super) fn mix_sample(current: i16, incoming: i16, gain: f32) -> i16 {
    let mixed = current as i32 + (incoming as f32 * gain).round() as i32;
    mixed.clamp(i16::MIN as i32, i16::MAX as i32) as i16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixer_reports_finished_one_shot() -> anyhow::Result<()> {
        let format = MixFormat {
            sample_rate: 48_000,
            channels: 2,
        };
        let sound = ResidentSound::from_pcm(DecodedPcm::new(48_000, 1, vec![10, 20])?);
        let mut playback = Playback::new(BackendSoundId::new(1), &sound, PlayParams::default());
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
        let mut playback = Playback::new(BackendSoundId::new(1), &sound, params);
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
