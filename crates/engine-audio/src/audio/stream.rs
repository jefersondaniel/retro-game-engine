//! Memory-bounded streamed MP3 and OGG playback state for software host audio.
//!
//! `StreamedPlayback` consumes bounded worker messages into a fixed PCM ring and
//! performs only remix/resample work on the game thread. Worker ownership,
//! decoder transport, cancellation, and joining live in [`worker`], and codec
//! passes in [`codecs`]; codec work never runs from `mix_into` or the cpal
//! callback. Loop regions are applied by the worker: it ends each pass at the
//! loop end and starts the next at the loop start, so the ring holds the PCM in
//! playback order.

mod codecs;
pub(super) mod worker;

pub(super) use worker::StreamWorkerReaper;

#[cfg(test)]
mod tests;

use std::sync::Arc;

use engine_core::{BackendSoundId, PlayParams};

use super::mixer::{lerp_sample, mix_sample, remix_sample, stereo_gains, MixFormat};
use crate::diagnostics::StreamDiagnosticsRecorder;
pub(super) use worker::StreamCodec;
use worker::{
    RetiredStreamWorker, StreamMessage, StreamWorker, MAX_STREAM_CHUNK_SAMPLES, STREAM_RING_CHUNKS,
};

pub(super) struct StreamedSound {
    bytes: Arc<[u8]>,
    codec: StreamCodec,
    diagnostics: StreamDiagnosticsRecorder,
}

impl StreamedSound {
    pub(super) fn new(
        bytes: Arc<[u8]>,
        codec: StreamCodec,
        diagnostics: StreamDiagnosticsRecorder,
    ) -> Self {
        Self {
            bytes,
            codec,
            diagnostics,
        }
    }

    #[cfg(test)]
    pub(super) fn mp3(bytes: Arc<[u8]>, diagnostics: StreamDiagnosticsRecorder) -> Self {
        Self::new(bytes, StreamCodec::Mp3, diagnostics)
    }

    #[cfg(test)]
    pub(super) fn shares_bytes_with(&self, bytes: &Arc<[u8]>) -> bool {
        Arc::ptr_eq(&self.bytes, bytes)
    }

    pub(super) fn play(
        &self,
        sound_id: BackendSoundId,
        params: PlayParams,
        worker_slot: usize,
    ) -> anyhow::Result<StreamedPlayback> {
        StreamedPlayback::new(
            sound_id,
            Arc::clone(&self.bytes),
            self.codec,
            params,
            worker_slot,
            self.diagnostics.clone(),
        )
    }
}

pub(super) struct StreamedPlayback {
    pub(super) sound_id: BackendSoundId,
    pub(super) params: PlayParams,
    pub(super) paused: bool,
    worker_slot: usize,
    worker: StreamWorker,
    source_sample_rate: Option<u32>,
    source_channels: Option<u16>,
    source_samples: PcmRing,
    position_frames: f64,
    accepted_generation: u64,
    requested_generation: u64,
    consumer_state: StreamConsumerState,
    #[cfg(test)]
    messages_drained_last_mix: usize,
    #[cfg(test)]
    ring_high_water: usize,
}

impl StreamedPlayback {
    fn new(
        sound_id: BackendSoundId,
        bytes: Arc<[u8]>,
        codec: StreamCodec,
        params: PlayParams,
        worker_slot: usize,
        diagnostics: StreamDiagnosticsRecorder,
    ) -> anyhow::Result<Self> {
        let worker = StreamWorker::start(
            bytes,
            codec,
            params.looping,
            params.loop_region,
            diagnostics,
        )?;
        Ok(Self::with_worker(sound_id, params, worker_slot, worker))
    }

    fn with_worker(
        sound_id: BackendSoundId,
        params: PlayParams,
        worker_slot: usize,
        worker: StreamWorker,
    ) -> Self {
        Self {
            sound_id,
            params,
            paused: false,
            worker_slot,
            worker,
            source_sample_rate: None,
            source_channels: None,
            source_samples: PcmRing::new(MAX_STREAM_CHUNK_SAMPLES * STREAM_RING_CHUNKS),
            position_frames: 0.0,
            accepted_generation: 0,
            requested_generation: 0,
            consumer_state: StreamConsumerState::Receiving,
            #[cfg(test)]
            messages_drained_last_mix: 0,
            #[cfg(test)]
            ring_high_water: 0,
        }
    }

    #[cfg(test)]
    fn synthetic(
        sound_id: BackendSoundId,
        params: PlayParams,
    ) -> (Self, worker::SyntheticStreamTransport) {
        let (worker, transport) = StreamWorker::synthetic(params.looping);
        (Self::with_worker(sound_id, params, 0, worker), transport)
    }

    pub(super) fn set_params(&mut self, params: PlayParams) {
        let was_looping = self.params.looping;
        self.params = params;
        self.requested_generation = self.worker.set_looping(params.looping);
        if params.looping
            && !was_looping
            && matches!(self.consumer_state, StreamConsumerState::Ended)
        {
            self.consumer_state = StreamConsumerState::AwaitingRestart;
        } else if !params.looping
            && was_looping
            && matches!(self.consumer_state, StreamConsumerState::AwaitingRestart)
        {
            self.consumer_state = StreamConsumerState::Ended;
        }
    }

    pub(super) fn mix_into(&mut self, output: &mut [i64], mix_format: MixFormat) -> bool {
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
        let (left_gain, right_gain) = stereo_gains(self.params);

        for frame in output.chunks_mut(output_channels) {
            if self.available_frames() == 0 {
                self.drain_available_messages(&mut message_budget);
                if self.has_failed() {
                    return true;
                }
                if self.available_frames() == 0 {
                    break;
                }
            }

            let source_frame = self.position_frames.floor() as usize;
            if source_frame >= self.available_frames() {
                break;
            }
            // Interpolate toward the next decoded frame; hold the last one
            // until more arrives (or at the end of the stream).
            let next_frame = if source_frame + 1 < self.available_frames() {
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
            let consumed_frames = self.position_frames.floor() as usize;
            if consumed_frames > 0 {
                let consumed_samples = consumed_frames
                    .saturating_mul(source_channels as usize)
                    .min(self.source_samples.len());
                self.source_samples.consume(consumed_samples);
                self.position_frames -= consumed_frames as f64;
            }
        }

        self.is_complete()
    }

    pub(super) fn begin_retire(mut self) -> Option<(usize, RetiredStreamWorker)> {
        self.worker
            .begin_retire()
            .map(|worker| (self.worker_slot, worker))
    }

    fn drain_available_messages(&mut self, budget: &mut usize) {
        while *budget > 0 && self.source_samples.remaining() >= MAX_STREAM_CHUNK_SAMPLES {
            let Some(message) = self.worker.try_recv() else {
                return;
            };
            *budget -= 1;
            #[cfg(test)]
            {
                self.messages_drained_last_mix += 1;
            }
            match message {
                StreamMessage::Chunk(mut chunk) => {
                    if self.should_discard_chunk(chunk.generation) {
                        chunk.samples.clear();
                        self.worker.recycle(chunk.samples);
                        continue;
                    }
                    if chunk.samples.len() > MAX_STREAM_CHUNK_SAMPLES {
                        self.consumer_state = StreamConsumerState::Failed(StreamFailure::Static(
                            "streamed audio worker exceeded the chunk sample bound",
                        ));
                        self.worker.recycle(chunk.samples);
                        return;
                    }
                    if chunk.sample_rate == 0 || !(1..=2).contains(&chunk.channels) {
                        self.consumer_state = StreamConsumerState::Failed(StreamFailure::Static(
                            "streamed audio worker produced an invalid audio format",
                        ));
                        self.worker.recycle(chunk.samples);
                        return;
                    }
                    if !chunk.samples.len().is_multiple_of(chunk.channels as usize) {
                        self.consumer_state = StreamConsumerState::Failed(StreamFailure::Static(
                            "streamed audio worker produced a partial interleaved frame",
                        ));
                        self.worker.recycle(chunk.samples);
                        return;
                    }
                    self.source_sample_rate.get_or_insert(chunk.sample_rate);
                    self.source_channels.get_or_insert(chunk.channels);
                    if self.source_sample_rate != Some(chunk.sample_rate)
                        || self.source_channels != Some(chunk.channels)
                    {
                        self.consumer_state = StreamConsumerState::Failed(StreamFailure::Static(
                            "streamed audio changed format mid-stream",
                        ));
                        self.worker.recycle(chunk.samples);
                        return;
                    }
                    self.source_samples.push(&chunk.samples);
                    self.accepted_generation = chunk.generation;
                    #[cfg(test)]
                    {
                        self.ring_high_water = self.ring_high_water.max(self.source_samples.len());
                    }
                    chunk.samples.clear();
                    self.worker.recycle(chunk.samples);
                    self.consumer_state = StreamConsumerState::Receiving;
                }
                StreamMessage::End { generation } => {
                    if generation < self.accepted_generation {
                        continue;
                    }
                    if self.params.looping {
                        self.consumer_state = StreamConsumerState::AwaitingRestart;
                    } else {
                        self.consumer_state = StreamConsumerState::Ended;
                    }
                }
                StreamMessage::Error(error) => {
                    self.consumer_state = StreamConsumerState::Failed(StreamFailure::Worker(error));
                    return;
                }
                StreamMessage::Disconnected => {
                    self.consumer_state = StreamConsumerState::Failed(StreamFailure::Static(
                        "streamed audio worker disconnected without a terminal message",
                    ));
                    return;
                }
            }
        }
    }

    fn should_discard_chunk(&self, generation: u64) -> bool {
        match self.consumer_state {
            StreamConsumerState::Ended => generation > self.accepted_generation,
            StreamConsumerState::AwaitingRestart => generation != self.requested_generation,
            StreamConsumerState::Receiving | StreamConsumerState::Failed(_) => false,
        }
    }

    fn available_frames(&self) -> usize {
        let channels = self.source_channels.unwrap_or(1) as usize;
        self.source_samples.len() / channels
    }

    fn is_complete(&self) -> bool {
        self.has_failed()
            || (matches!(self.consumer_state, StreamConsumerState::Ended)
                && self.source_samples.is_empty())
    }

    fn has_failed(&self) -> bool {
        self.failure().is_some()
    }

    fn failure(&self) -> Option<&StreamFailure> {
        match &self.consumer_state {
            StreamConsumerState::Failed(failure) => Some(failure),
            _ => None,
        }
    }

    #[cfg(test)]
    fn failure_message(&self) -> Option<&str> {
        match self.failure()? {
            StreamFailure::Worker(error) => Some(error),
            StreamFailure::Static(error) => Some(error),
        }
    }

    #[cfg(test)]
    fn worker_counts(&self) -> (usize, usize, usize) {
        self.worker.worker_counts()
    }

    #[cfg(test)]
    fn worker_counts_handle(&self) -> worker::WorkerCountsHandle {
        self.worker.worker_counts_handle()
    }
}

#[allow(dead_code)]
enum StreamFailure {
    Worker(String),
    Static(&'static str),
}

enum StreamConsumerState {
    Receiving,
    Ended,
    AwaitingRestart,
    Failed(StreamFailure),
}

struct PcmRing {
    samples: Vec<i16>,
    read: usize,
    len: usize,
}

impl PcmRing {
    fn new(capacity: usize) -> Self {
        Self {
            samples: vec![0; capacity],
            read: 0,
            len: 0,
        }
    }

    fn len(&self) -> usize {
        self.len
    }

    fn is_empty(&self) -> bool {
        self.len == 0
    }

    fn remaining(&self) -> usize {
        self.samples.len() - self.len
    }

    fn push(&mut self, incoming: &[i16]) {
        debug_assert!(incoming.len() <= self.remaining());
        let capacity = self.samples.len();
        let write = (self.read + self.len) % capacity;
        let first = incoming.len().min(capacity - write);
        self.samples[write..write + first].copy_from_slice(&incoming[..first]);
        self.samples[..incoming.len() - first].copy_from_slice(&incoming[first..]);
        self.len += incoming.len();
    }

    fn consume(&mut self, count: usize) {
        let count = count.min(self.len);
        self.read = (self.read + count) % self.samples.len();
        self.len -= count;
    }

    fn get(&self, logical_index: usize) -> i16 {
        debug_assert!(logical_index < self.len);
        self.samples[(self.read + logical_index) % self.samples.len()]
    }
}
