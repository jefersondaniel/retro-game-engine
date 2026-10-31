//! Game-fed PCM streams on Web Audio.
//!
//! Pushed samples wait in a Rust-side queue, the stream's buffer. Once per
//! frame (`WebAudioBackend::poll_playback_events`) a playing voice hands its
//! next samples to the browser as short `AudioBuffer`s scheduled back to back,
//! up to `LOOKAHEAD_SECONDS` ahead of the audio clock, through the voice's
//! `VoiceOutput` (volume and pan). A main-thread stall shorter than the
//! lookahead does not interrupt the sound; a longer one leaves a gap, and
//! scheduling restarts just ahead of the clock. Pausing stops the scheduled
//! buffers, which drops up to the lookahead of audio already handed over.
//! An AudioWorklet could remove the lookahead; this needs no extra script.

use std::collections::VecDeque;

use engine_core::{BackendResume, PcmStreamConfig, PlayParams};
use web_sys::{AudioBufferSourceNode, AudioContext};

use super::playback::VoiceOutput;
use crate::browser::js_error;

/// How far ahead of the audio clock a voice keeps buffers scheduled.
const LOOKAHEAD_SECONDS: f64 = 0.15;
/// Where scheduling restarts after a gap, ahead of the clock.
const RESTART_LEAD_SECONDS: f64 = 0.02;
/// The longest single scheduled buffer.
const CHUNK_SECONDS: f64 = 0.05;

pub(super) struct WebPcmStream {
    config: PcmStreamConfig,
    queue: VecDeque<i16>,
}

impl WebPcmStream {
    pub(super) fn new(config: PcmStreamConfig) -> Self {
        Self {
            config,
            queue: VecDeque::with_capacity(
                config.buffer_frames as usize * config.channels as usize,
            ),
        }
    }

    /// Appends whole frames from `samples`, as many as fit; returns how many.
    pub(super) fn push(&mut self, samples: &[i16]) -> usize {
        let channels = self.config.channels as usize;
        let frames = (samples.len() / channels).min(self.free_frames());
        self.queue.extend(&samples[..frames * channels]);
        frames
    }

    pub(super) fn free_frames(&self) -> usize {
        self.config.buffer_frames as usize - self.queue.len() / self.config.channels as usize
    }
}

pub(super) struct PcmPlayback {
    pub(super) sound_id: u64,
    context: AudioContext,
    output: VoiceOutput,
    params: PlayParams,
    paused: bool,
    /// Scheduled buffers and the audio-clock time each ends at.
    scheduled: VecDeque<(AudioBufferSourceNode, f64)>,
    /// Where the next buffer starts on the audio clock.
    next_start: f64,
}

impl PcmPlayback {
    pub(super) fn start(
        sound_id: u64,
        context: AudioContext,
        params: &PlayParams,
    ) -> anyhow::Result<Self> {
        Ok(Self {
            sound_id,
            output: VoiceOutput::new(&context, params)?,
            context,
            params: *params,
            paused: false,
            scheduled: VecDeque::new(),
            next_start: 0.0,
        })
    }

    /// Moves queued samples into scheduled buffers until the voice is
    /// `LOOKAHEAD_SECONDS` ahead. `scratch` is reused across calls.
    pub(super) fn pump(
        &mut self,
        stream: &mut WebPcmStream,
        scratch: &mut Vec<f32>,
    ) -> anyhow::Result<()> {
        if self.paused {
            return Ok(());
        }
        let now = self.context.current_time();
        while self.scheduled.front().is_some_and(|(_, end)| *end <= now) {
            if let Some((node, _)) = self.scheduled.pop_front() {
                let _ = node.disconnect();
            }
        }
        if self.next_start < now {
            self.next_start = now + RESTART_LEAD_SECONDS;
        }
        let config = stream.config;
        let channels = config.channels as usize;
        let pitch = self.params.pitch.max(0.01) as f64;
        let chunk_frames = ((config.sample_rate as f64 * CHUNK_SECONDS) as usize).max(1);
        while self.next_start - now < LOOKAHEAD_SECONDS && !stream.queue.is_empty() {
            let frames = (stream.queue.len() / channels).min(chunk_frames);
            let buffer = self
                .context
                .create_buffer(
                    config.channels as u32,
                    frames as u32,
                    config.sample_rate as f32,
                )
                .map_err(|error| js_error("failed to create PCM stream buffer", error))?;
            for channel in 0..channels {
                scratch.clear();
                scratch.extend(
                    (0..frames)
                        .map(|frame| stream.queue[frame * channels + channel] as f32 / 32_768.0),
                );
                buffer
                    .copy_to_channel(scratch, channel as i32)
                    .map_err(|error| js_error("failed to fill PCM stream buffer", error))?;
            }
            stream.queue.drain(..frames * channels);

            let node = self
                .context
                .create_buffer_source()
                .map_err(|error| js_error("failed to create PCM stream source", error))?;
            node.set_buffer(Some(&buffer));
            node.playback_rate().set_value(pitch as f32);
            node.connect_with_audio_node(self.output.input())
                .map_err(|error| js_error("failed to connect PCM stream source", error))?;
            node.start_with_when(self.next_start)
                .map_err(|error| js_error("failed to start PCM stream source", error))?;
            let end = self.next_start + frames as f64 / config.sample_rate as f64 / pitch;
            self.scheduled.push_back((node, end));
            self.next_start = end;
        }
        Ok(())
    }

    pub(super) fn pause(&mut self) {
        self.paused = true;
        self.stop_scheduled();
    }

    pub(super) fn resume(&mut self, params: &PlayParams) -> BackendResume {
        self.set_params(params);
        self.paused = false;
        BackendResume::Resumed
    }

    /// Volume and pan apply at once; pitch applies from the next buffer.
    pub(super) fn set_params(&mut self, params: &PlayParams) {
        self.params = *params;
        self.output.set_params(params);
    }

    pub(super) fn stop(&mut self) {
        self.stop_scheduled();
        self.output.disconnect();
    }

    fn stop_scheduled(&mut self) {
        for (node, _) in self.scheduled.drain(..) {
            #[allow(deprecated)]
            let _ = node.stop_with_when(0.0);
            let _ = node.disconnect();
        }
        self.next_start = 0.0;
    }
}

impl Drop for PcmPlayback {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pushes_take_whole_frames_up_to_the_buffer() {
        let mut stream = WebPcmStream::new(PcmStreamConfig::new(8_000, 2).buffer_frames(3));
        assert_eq!(stream.free_frames(), 3);
        assert_eq!(stream.push(&[1, 1, 2, 2]), 2);
        assert_eq!(stream.push(&[3, 3, 4, 4]), 1);
        assert_eq!(stream.free_frames(), 0);
        assert_eq!(stream.queue.len(), 6);
    }
}
