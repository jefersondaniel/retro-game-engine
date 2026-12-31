//! Sound without a device.

use std::time::Duration;

use engine_core::host::MAX_FRAME_DT;
use engine_core::{Audio, AudioConfig};

/// Mixes at the pace of the game and discards the result: sounds end when they
/// should though nobody hears them.
pub struct UnheardMix {
    sample_rate: u32,
    channels: usize,
    /// Part of a sample's time carried to the next frame.
    carry: f64,
    scratch: Vec<i16>,
}

impl UnheardMix {
    /// `config` is the format the mixer runs at.
    pub fn new(config: AudioConfig) -> Self {
        Self {
            sample_rate: config.sample_rate,
            channels: usize::from(config.channels),
            carry: 0.0,
            scratch: Vec::new(),
        }
    }

    /// Mixes the sound of a frame that lasted `dt`.
    pub fn pump(&mut self, audio: &mut Audio, dt: Duration) {
        let samples = self.frames(dt) * self.channels;
        self.scratch.resize(samples, 0);
        audio.fill(&mut self.scratch);
    }

    fn frames(&mut self, dt: Duration) -> usize {
        let exact = dt.min(MAX_FRAME_DT).as_secs_f64() * f64::from(self.sample_rate) + self.carry;
        self.carry = exact.fract();
        exact as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_frames_add_up_to_the_whole_time() {
        let mut mix = UnheardMix::new(AudioConfig {
            sample_rate: 44_100,
            channels: 2,
        });
        let frames: Vec<_> = (0..100)
            .map(|_| mix.frames(Duration::from_millis(1)))
            .collect();
        assert!((4_409..=4_410).contains(&frames.iter().sum::<usize>()));
        assert!(frames.iter().all(|frames| (44..=45).contains(frames)));
        assert_eq!(mix.frames(Duration::from_secs(9)), 11_025);
    }
}
