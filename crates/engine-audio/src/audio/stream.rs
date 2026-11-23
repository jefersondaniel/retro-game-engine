//! Memory-bounded streamed MP3 and OGG playback state for software host audio.
//!
//! `StreamedPlayback` consumes bounded worker messages into a fixed PCM ring and
//! performs only remix/resample work on the game thread. Worker ownership,
//! decoder transport, cancellation, and joining live in [`worker`], and codec
//! passes in [`codecs`]; codec work never runs from `mix_into` or the cpal
//! callback. Loop regions are applied by the worker: it ends each pass at the
//! loop end and starts the next at the loop start, so the ring holds the PCM in
//! playback order. The mix reads the ring's front slice in runs, like the
//! resident mixer (see `mixer.rs`), and equals the reference in `stream/reference.rs`.

mod codecs;
pub(super) mod worker;

pub(super) use worker::StreamWorkerReaper;

#[cfg(test)]
mod reference;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use engine_core::{BackendSoundId, PlayParams};

use super::mix_arithmetic::{ChannelGains, Gain, VoiceGains};
use super::mix_frames::{
    dispatch, mix_boundary_frame, mix_interpolated_frame, AnyShape, FrameShape, VoiceLoop,
};
use super::mixer::MixFormat;
use super::pcm_ring::PcmRing;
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

/// Buffers a voice waits at most for a buffer's worth before it begins
/// (`StreamedPlayback::holds_start`): every measured start needed one
/// (the worker's first chunks, then the next ones a buffer later); a
/// second covers a decoder that loses a host frame at its start.
const MAX_START_WAIT_FILLS: usize = 2;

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
    /// Whether the voice has begun to sound (`holds_start`).
    sounding: bool,
    /// Fills this voice has stayed silent for before it began
    /// (`holds_start`).
    start_waits: usize,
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
            sounding: false,
            start_waits: 0,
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

    pub(super) fn mix_into(&mut self, output: &mut [i32], mix_format: MixFormat) -> bool {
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
        if self.holds_start(output.len().div_ceil(output_channels), source_step) {
            return self.is_complete();
        }
        let gains = VoiceGains::new(self.params, output_channels);
        let shape = AnyShape {
            source_channels: source_channels as usize,
            output_channels,
        };
        let whole_frames_length = output.len() - output.len() % output_channels;
        let (whole_frames, partial_frame) = output.split_at_mut(whole_frames_length);

        // Frames whose source pair lies in the ring's contiguous front slice
        // are mixed in runs (`StreamedRun`); the frames that find the ring
        // empty (and drain more messages), hold the last decoded frame,
        // straddle the ring's wrap, or end the buffer inside a frame take the
        // reference's per-frame steps.
        let mut mixed = 0;
        while mixed < whole_frames.len() {
            let run = StreamedRun {
                position_frames: &mut self.position_frames,
                ring: &mut self.source_samples,
                output: &mut whole_frames[mixed..],
                source_step,
            };
            mixed +=
                dispatch(run, shape.source_channels, output_channels, &gains) * output_channels;
            if mixed == whole_frames.len() {
                break;
            }
            let frame = &mut whole_frames[mixed..mixed + output_channels];
            match self.mix_boundary_frame(frame, source_step, &gains, shape, &mut message_budget) {
                BoundaryFrame::Mixed => mixed += output_channels,
                BoundaryFrame::Stopped => return self.is_complete(),
                BoundaryFrame::Failed => return true,
            }
        }
        if !partial_frame.is_empty()
            && matches!(
                self.mix_boundary_frame(
                    partial_frame,
                    source_step,
                    &gains,
                    shape,
                    &mut message_budget
                ),
                BoundaryFrame::Failed
            )
        {
            return true;
        }
        self.is_complete()
    }

    /// One output frame exactly as the reference mixed it.
    fn mix_boundary_frame(
        &mut self,
        frame: &mut [i32],
        source_step: f64,
        gains: &VoiceGains,
        shape: AnyShape,
        message_budget: &mut usize,
    ) -> BoundaryFrame {
        if self.available_frames() == 0 {
            self.drain_available_messages(message_budget);
            if self.has_failed() {
                return BoundaryFrame::Failed;
            }
            if self.available_frames() == 0 {
                return BoundaryFrame::Stopped;
            }
        }

        // `as usize` equals `floor() as usize` for every f64 (see the
        // resident mixer).
        let source_frame = self.position_frames as usize;
        if source_frame >= self.available_frames() {
            // A step passed beyond what is queued: these frames are passed
            // too, and the rest are passed as they arrive.
            self.skip_queued_frames(self.available_frames());
            return BoundaryFrame::Stopped;
        }
        // Interpolate toward the next decoded frame; hold the last one
        // until more arrives (or at the end of the stream).
        let next_frame = if source_frame + 1 < self.available_frames() {
            source_frame + 1
        } else {
            source_frame
        };
        let fraction = (self.position_frames - source_frame as f64) as f32;
        let channels = shape.source_channels;
        let read_frame = |frame: usize| {
            let mut samples = [0_i16; 2];
            for (source_channel, sample) in samples.iter_mut().enumerate().take(channels) {
                *sample = self.source_samples.get(frame * channels + source_channel);
            }
            samples
        };
        let (current, next) = (read_frame(source_frame), read_frame(next_frame));
        mix_boundary_frame(
            gains,
            shape,
            frame,
            &current[..channels],
            &next[..channels],
            fraction,
        );

        self.position_frames += source_step;
        let passed_frames = (self.position_frames as usize).min(self.available_frames());
        self.skip_queued_frames(passed_frames);
        BoundaryFrame::Mixed
    }

    /// Consumes `frames` queued frames that the position has passed. Only
    /// queued frames are consumed: a step past the end of the ring leaves
    /// the frames it passed beyond it in the position, so that the voice
    /// resumes on the frame it would have reached once more arrive.
    fn skip_queued_frames(&mut self, frames: usize) {
        if frames > 0 {
            let channels = self.source_channels.unwrap_or(1) as usize;
            self.source_samples.consume(frames * channels);
            self.position_frames -= frames as f64;
        }
    }

    /// Whether the voice stays silent for this buffer of `output_frames`
    /// frames because it has not begun to sound and could not sound through
    /// the buffer.
    ///
    /// A worker's first chunks are short (an OGG stream's 128 and 576
    /// frames, an MP3 stream's 47) and the next one may come a buffer later,
    /// so a voice that started on the first chunk would play it and then
    /// fall silent for the rest of the buffer. Until it begins, the voice
    /// waits for the frames the buffer needs (`frames_to_begin`). It begins
    /// anyway when:
    /// - the ring cannot take another chunk (a buffer larger than the ring);
    /// - the stream has ended (a stream shorter than the buffer);
    /// - it has waited `MAX_START_WAIT_FILLS` buffers since its first PCM:
    ///   a short loop sends a message a pass and a mix drains at most
    ///   `MAX_STREAM_MESSAGES_PER_MIX`, so its passes might never add up to
    ///   a buffer's worth, and a decoder that is late at its start should
    ///   not hold the voice back for long.
    ///
    /// The count is taken for each buffer with that buffer's step, so a
    /// pitch change while waiting moves it. An empty buffer never begins the
    /// voice. The wait drains messages as a mix does and consumes nothing.
    ///
    /// What it guarantees: the first buffer the voice sounds in is whole,
    /// unless one of the three releases above let it start short: a decoder
    /// that has delivered less than a buffer's worth by the third buffer
    /// with PCM still starts short (at 44.1 kHz, four 32-frame chunks a
    /// buffer leave 382 of 800 frames silent). Wherever a buffer stops, the
    /// position keeps the frames its last step passed beyond the ring.
    ///
    /// What it does not: once begun, the voice never waits again, so a decoder that
    /// falls behind later still leaves the end of a buffer silent, as
    /// before (the hand-off model over the measured chunk sequences, with
    /// the decoder ahead, gives no such buffer after this rule). A withheld
    /// start moves every later sample by the buffers withheld; a stream
    /// reports that it finished on the first buffer after both its end has
    /// been seen and its queued PCM has been played, which can be a silent
    /// buffer when the end arrives after the last frame was played.
    fn holds_start(&mut self, output_frames: usize, source_step: f64) -> bool {
        // A buffer of no frames mixes nothing, so it cannot begin the voice.
        if self.sounding || output_frames == 0 {
            return false;
        }
        let ended = matches!(
            self.consumer_state,
            StreamConsumerState::Ended | StreamConsumerState::AwaitingRestart
        );
        let ring_full = self.source_samples.remaining() < MAX_STREAM_CHUNK_SAMPLES;
        let waited = self.start_waits >= MAX_START_WAIT_FILLS;
        if !ended
            && !ring_full
            && !waited
            && self.available_frames() < self.frames_to_begin(output_frames, source_step)
        {
            self.start_waits += 1;
            return true;
        }
        self.sounding = true;
        false
    }

    /// The fewest queued frames with which a buffer of `output_frames`
    /// frames from the current position is what the mixer gives with
    /// plenty queued: every frame it reads and the neighbour each blend
    /// moves toward. The frames its last step passes need not be queued:
    /// the position keeps those beyond the ring (`skip_queued_frames`).
    ///
    /// The positions are the mixer's own, reached by the same additions in
    /// the same order (`StreamedRun::run` and `mix_boundary_frame`: add the
    /// step, consume the whole frames passed, keep the fraction), and a
    /// frame with any fraction reads its neighbour, as the mixer does, even
    /// when the fraction is too small to change the sample. Computed only
    /// while a voice waits.
    fn frames_to_begin(&self, output_frames: usize, source_step: f64) -> usize {
        let mut position = self.position_frames;
        let mut consumed = 0_usize;
        let mut needed = 0_usize;
        for _ in 0..output_frames {
            let frame = position as usize;
            let fraction = (position - frame as f64) as f32;
            let neighbour = usize::from(fraction != 0.0);
            needed = needed.max(consumed.saturating_add(frame).saturating_add(1 + neighbour));
            position += source_step;
            let advanced = position as usize;
            if advanced > 0 {
                consumed = consumed.saturating_add(advanced);
                position -= advanced as f64;
            }
        }
        needed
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

/// What a per-frame step at a boundary did.
enum BoundaryFrame {
    Mixed,
    /// The ring has nothing for this frame: the rest of the buffer stays
    /// silent.
    Stopped,
    /// The stream failed while draining messages.
    Failed,
}

/// The runs of a streamed voice in one buffer, over the ring's front slice;
/// returns the number of output frames mixed.
///
/// Within a run the ring is not empty, so the reference drained no messages;
/// the frame and the next one are both queued, so it interpolated between
/// them. The run keeps the reference's per-frame bookkeeping in local
/// variables (`base` counts the frames consumed, no more than are queued,
/// as the reference consumed) and consumes the ring once at the end, which
/// leaves it as the per-frame consumes did.
struct StreamedRun<'a> {
    position_frames: &'a mut f64,
    ring: &'a mut PcmRing,
    output: &'a mut [i32],
    source_step: f64,
}

impl VoiceLoop for StreamedRun<'_> {
    type Output = usize;

    fn run<S: FrameShape, G: Gain>(self, shape: S, gains: &ChannelGains<G>) -> usize {
        let source_channels = shape.source_channels();
        let output_channels = shape.output_channels();
        let front = self.ring.front();
        let front_frames = front.len() / source_channels;
        let available = self.ring.len() / source_channels;
        let mut position = *self.position_frames;
        let mut base = 0;
        let mut mixed = 0;

        if self.source_step == 1.0 && position == 0.0 {
            // Equal rates at pitch 1 from the start of a frame: the reference
            // mixed queued frame 0 with fraction 0 (that frame itself),
            // stepped to 1.0 and consumed exactly that frame, back at 0.0,
            // for as long as frames were queued.
            let frames = (self.output.len() / output_channels).min(front_frames);
            shape.accumulate_aligned(
                &mut self.output[..frames * output_channels],
                &front[..frames * source_channels],
                gains,
            );
            if frames > 0 {
                base = frames;
                mixed = frames;
                position = 0.0;
            }
        } else {
            for frame in self.output.chunks_exact_mut(output_channels) {
                // The source frame and the next one in the front slice: then
                // both are queued, and the reference interpolated between
                // them. A position too large for `usize` saturates and stops
                // the run, as the reference stopped.
                let source_frame = position as usize;
                let front_remaining = front_frames.saturating_sub(base);
                if source_frame >= front_remaining.saturating_sub(1) {
                    break;
                }
                let first = (base + source_frame) * source_channels;
                let pair = &front[first..first + 2 * source_channels];
                let (current, next) = pair.split_at(source_channels);
                let fraction = (position - source_frame as f64) as f32;
                mix_interpolated_frame(shape, frame, current, next, fraction, gains);
                position += self.source_step;
                // The frames passed, as far as they are queued; the rest
                // stay in the position (`skip_queued_frames`).
                let passed = (position as usize).min(available - base);
                base += passed;
                position -= passed as f64;
                mixed += 1;
            }
        }
        if base > 0 {
            self.ring.consume(base * source_channels);
        }
        *self.position_frames = position;
        mixed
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
