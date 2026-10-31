//! Game-fed PCM streams: sounds whose samples the game makes itself.
//!
//! A synthesizer, a tracker or MIDI player, or a decoder for a format the
//! engine does not load renders interleaved `i16` frames and pushes them each
//! frame with `Audio::push_pcm`. The stream is an ordinary `Sound`: it plays
//! through `Audio::play` with volume, pan, pitch, groups, and pause. The engine
//! never calls back into game code; the backend owns a fixed buffer per stream
//! (`AudioBackend::push_pcm`) and plays silence while it is empty.

use super::{Audio, BackendSoundId, Sound, SoundPayload};
use crate::resources::SoundState;
use crate::{HandleKind, Result, StaleHandle};

/// The format of a game-fed PCM stream and how much it buffers ahead of
/// playback.
///
/// ```
/// # use engine_core::PcmStreamConfig;
/// // Stereo at 32 kHz, holding up to a fifth of a second.
/// let config = PcmStreamConfig::new(32_000, 2).buffer_seconds(0.2);
/// assert_eq!(config.buffer_frames, 6_400);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PcmStreamConfig {
    /// Frames per second of the pushed samples (1..=384,000).
    pub sample_rate: u32,
    /// 1 (mono) or 2 (interleaved left, right).
    pub channels: u16,
    /// Frames the stream holds ahead of playback; `push_pcm` accepts at most
    /// the free part. At most `MAX_BUFFER_SECONDS` of audio.
    pub buffer_frames: u32,
}

impl PcmStreamConfig {
    /// The longest buffer a stream may hold, in seconds.
    pub const MAX_BUFFER_SECONDS: u32 = 4;

    /// A stream of `channels` interleaved `i16` channels at `sample_rate`,
    /// buffering a quarter second: enough to ride out a slow frame when the
    /// game pushes once per frame.
    pub fn new(sample_rate: u32, channels: u16) -> Self {
        Self {
            sample_rate,
            channels,
            buffer_frames: (sample_rate / 4).max(1),
        }
    }

    /// Sets the buffer to `frames`.
    pub fn buffer_frames(mut self, frames: u32) -> Self {
        self.buffer_frames = frames;
        self
    }

    /// Sets the buffer to `seconds` of audio at the stream's rate.
    pub fn buffer_seconds(mut self, seconds: f32) -> Self {
        self.buffer_frames = (seconds.max(0.0) as f64 * self.sample_rate as f64).round() as u32;
        self
    }

    pub(crate) fn validate(&self) -> Result<()> {
        if !(1..=384_000).contains(&self.sample_rate) {
            anyhow::bail!("PCM stream sample rate must be in 1..=384000");
        }
        if !(1..=2).contains(&self.channels) {
            anyhow::bail!("PCM stream channel count must be 1 or 2");
        }
        let max_frames = self.sample_rate.saturating_mul(Self::MAX_BUFFER_SECONDS);
        if self.buffer_frames == 0 || self.buffer_frames > max_frames {
            anyhow::bail!(
                "PCM stream buffer must hold 1..={max_frames} frames ({}s at {} Hz)",
                Self::MAX_BUFFER_SECONDS,
                self.sample_rate
            );
        }
        Ok(())
    }
}

impl Audio {
    /// Creates a sound the game feeds with samples it makes itself, ready to
    /// play at once. Play it like any sound: one voice at a time, with no
    /// loop region. Its voice never ends on its own; it plays silence while
    /// the stream is empty and continues as soon as more samples arrive.
    pub fn create_pcm_stream(&mut self, config: PcmStreamConfig) -> Result<Sound> {
        self.create_sound(SoundPayload::PcmStream(config))
    }

    /// Appends interleaved samples (`frames × channels` values) to `stream`
    /// and returns how many frames it took: all of them, or as many as fit.
    /// Push every frame, sized with [`Audio::pcm_stream_free_frames`], to keep
    /// the stream ahead of playback. Samples pushed before `play` wait for it.
    pub fn push_pcm(&mut self, stream: Sound, samples: &[i16]) -> Result<usize> {
        let (backend_id, channels) = self.pcm_stream_backend(stream)?;
        if !samples.len().is_multiple_of(channels as usize) {
            anyhow::bail!(
                "PCM stream push of {} samples is not a whole number of {channels}-channel frames",
                samples.len()
            );
        }
        self.backend.push_pcm(backend_id, samples)
    }

    /// How many frames `stream` can take now.
    pub fn pcm_stream_free_frames(&self, stream: Sound) -> Result<usize> {
        let (backend_id, _) = self.pcm_stream_backend(stream)?;
        Ok(self.backend.pcm_stream_free_frames(backend_id))
    }

    /// The stream's format, when `sound` is a ready PCM stream.
    pub(super) fn pcm_stream_config(&self, sound: Sound) -> Option<PcmStreamConfig> {
        self.owner.with_store(|stores| match stores.sound(sound) {
            Some(SoundState::Ready(data)) => match data.payload {
                SoundPayload::PcmStream(config) => Some(config),
                _ => None,
            },
            _ => None,
        })
    }

    fn pcm_stream_backend(&self, stream: Sound) -> Result<(BackendSoundId, u16)> {
        self.validate_sound_owner(stream)?;
        let stale = || -> anyhow::Error {
            StaleHandle {
                kind: HandleKind::Sound,
                id: stream.debug_id(),
            }
            .into()
        };
        let config = self.pcm_stream_config(stream).ok_or_else(|| {
            if self
                .owner
                .with_store(|stores| stores.sound(stream).is_none())
            {
                stale()
            } else {
                anyhow::anyhow!("sound #{} is not a PCM stream", stream.debug_id())
            }
        })?;
        let backend_id = self.sound_backend_id(stream).ok_or_else(stale)?;
        Ok((backend_id, config.channels))
    }
}
