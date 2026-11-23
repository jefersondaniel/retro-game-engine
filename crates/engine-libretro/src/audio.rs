//! Frontend push-audio scheduling and bounded partial-consumption recovery.
//!
//! Mixing stays on the game thread; the shared backend owns decoding. The
//! frontend receives stereo i16 at the advertised rate, even for silent frames.
use engine_core::{Audio, AudioConfig};
pub(crate) const FPS: u32 = 60;
pub(crate) struct AudioPump {
    config: AudioConfig,
    remainder: u32,
    scratch: Vec<i16>,
    pending: Vec<[i16; 2]>,
    capacity: usize,
    pub dropped: u64,
}
impl AudioPump {
    pub fn new(config: AudioConfig) -> anyhow::Result<Self> {
        anyhow::ensure!(
            (1..=384_000).contains(&config.sample_rate),
            "libretro sample rate must be in 1..=384000"
        );
        anyhow::ensure!(
            (1..=2).contains(&config.channels),
            "libretro supports mono or stereo audio"
        );
        let max_frames = config.sample_rate.div_ceil(FPS) as usize;
        Ok(Self {
            config,
            remainder: 0,
            scratch: vec![0; max_frames * config.channels as usize],
            pending: Vec::with_capacity(max_frames * 4),
            capacity: max_frames * 4,
            dropped: 0,
        })
    }
    fn next_frames(&mut self) -> usize {
        self.remainder += self.config.sample_rate;
        let frames = self.remainder / FPS;
        self.remainder %= FPS;
        frames as usize
    }
    pub fn fill(&mut self, audio: &mut Audio) {
        let frames = self.next_frames();
        let channels = self.config.channels as usize;
        audio.fill(&mut self.scratch[..frames * channels]);
        self.queue_filled(frames);
    }
    /// Queues the first `frames` frames of the scratch as stereo, keeping as
    /// many as the pending queue has room for and dropping the rest: what
    /// pushing frame by frame until it was full did, in one copy.
    fn queue_filled(&mut self, frames: usize) {
        let channels = self.config.channels as usize;
        let accepted = frames.min(self.capacity - self.pending.len());
        self.dropped += (frames - accepted) as u64;
        let accepted = &self.scratch[..accepted * channels];
        if channels == 2 {
            self.pending.extend_from_slice(accepted.as_chunks::<2>().0);
        } else {
            // Mono goes to both sides.
            self.pending
                .extend(accepted.iter().map(|&sample| [sample, sample]));
        }
    }
    pub fn submit(&mut self, send: impl FnOnce(&[[i16; 2]]) -> usize) {
        let accepted = send(&self.pending).min(self.pending.len());
        self.pending.drain(..accepted);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fractional_rate_does_not_drift() {
        let mut pump = AudioPump::new(AudioConfig {
            sample_rate: 22050,
            channels: 1,
        })
        .unwrap();
        assert_eq!((0..600).map(|_| pump.next_frames()).sum::<usize>(), 220500);
    }
    #[test]
    fn partial_acceptance_preserves_order() {
        let mut pump = AudioPump::new(AudioConfig {
            sample_rate: 60,
            channels: 2,
        })
        .unwrap();
        pump.pending.extend([[1, 2], [3, 4], [5, 6]]);
        pump.submit(|_| 1);
        assert_eq!(pump.pending, [[3, 4], [5, 6]]);
        pump.submit(|_| 0);
        assert_eq!(pump.pending.len(), 2);
    }
    #[test]
    fn queued_frames_match_frame_by_frame_pushes() {
        for channels in [1, 2] {
            let config = AudioConfig {
                sample_rate: 600,
                channels,
            };
            let mut pump = AudioPump::new(config).unwrap();
            let mut expected = pump.pending.clone();
            let mut expected_dropped = 0;
            for round in 0..12_i16 {
                let frames = [3, 10, 0, 7][round as usize % 4];
                for (index, sample) in pump.scratch.iter_mut().enumerate() {
                    *sample = round * 1_000 + index as i16;
                }
                // The pushes this replaced, one frame at a time.
                for frame in
                    pump.scratch[..frames * channels as usize].chunks_exact(channels as usize)
                {
                    if expected.len() == pump.capacity {
                        expected_dropped += 1;
                        continue;
                    }
                    expected.push([frame[0], frame[channels as usize - 1]]);
                }
                pump.queue_filled(frames);
                assert_eq!(pump.pending, expected);
                assert_eq!(pump.dropped, expected_dropped);
                if round % 5 == 4 {
                    pump.submit(|frames| frames.len() / 2);
                    expected.drain(..expected.len() / 2);
                }
            }
            assert!(expected_dropped > 0);
        }
    }
    #[test]
    fn silence_and_backpressure_stay_bounded() {
        let config = AudioConfig {
            sample_rate: 60,
            channels: 1,
        };
        let mut builder = engine_core::host::RuntimeBuilder::new().unwrap();
        let mut audio = builder.take_audio(config).unwrap();
        let mut pump = AudioPump::new(config).unwrap();
        for _ in 0..20 {
            pump.fill(&mut audio);
            pump.submit(|_| 0);
        }
        assert_eq!(pump.pending, vec![[0, 0]; 4]);
        assert_eq!(pump.dropped, 16);
        pump.submit(|frames| frames.len());
        assert!(pump.pending.is_empty());
    }
}
