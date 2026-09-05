//! Persistent decoder worker and bounded transport for streamed native audio.
//!
//! One worker owns every decode pass for one streamed playback. Authoritative
//! loop/cancel atomics plus a coalescing wake channel restart it after EOF.
//! Generation tags let the consumer reject output from a restart canceled before
//! its PCM arrives, while four recycled chunk buffers bound transport.
//! `StreamWorkerReaper` is the sole join site for stream decoder workers.

use std::io::Cursor;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{
    self, Receiver, RecvTimeoutError, Sender, SyncSender, TryRecvError, TrySendError,
};
use std::sync::Arc;
use std::thread::{Builder as ThreadBuilder, JoinHandle};
use std::time::Duration;

use symphonia::core::audio::GenericAudioBufferRef;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

use super::super::super::diagnostics::join_worker_with_warning;
use super::super::output::NativeAudioDiagnosticsRecorder;

pub(super) const STREAM_MESSAGE_CAPACITY: usize = 4;
pub(super) const STREAM_CHUNK_BUFFER_COUNT: usize = 4;
pub(super) const MAX_STREAM_CHUNK_SAMPLES: usize = 1152 * 2;
pub(super) const STREAM_RING_CHUNKS: usize = 8;
pub(super) const MAX_STREAM_MESSAGES_PER_MIX: usize = 4;
pub(super) const STREAM_REAPER_CAPACITY: usize = 64;
pub(in crate::desktop::audio) const MAX_STREAM_WORKERS: usize = 16;
const RECYCLE_WAIT: Duration = Duration::from_millis(10);

pub(super) enum StreamMessage {
    Chunk(StreamChunk),
    End { generation: u64 },
    Error(String),
    Disconnected,
}

pub(super) struct StreamChunk {
    pub(super) generation: u64,
    pub(super) sample_rate: u32,
    pub(super) channels: u16,
    pub(super) samples: Vec<i16>,
}

#[derive(Clone)]
struct WorkerControl {
    looping: Arc<AtomicBool>,
    cancelled: Arc<AtomicBool>,
    generation: Arc<AtomicU64>,
    wake: SyncSender<()>,
}

impl WorkerControl {
    fn set_looping(&self, looping: bool) -> u64 {
        if looping {
            if !self.looping.load(Ordering::Acquire) {
                let generation = self.generation.fetch_add(1, Ordering::AcqRel) + 1;
                self.looping.store(true, Ordering::Release);
                self.wake();
                return generation;
            }
        } else {
            self.looping.store(false, Ordering::Release);
        }
        self.generation.load(Ordering::Acquire)
    }

    fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
        self.wake();
    }

    fn wake(&self) {
        match self.wake.try_send(()) {
            Ok(()) | Err(TrySendError::Full(())) | Err(TrySendError::Disconnected(())) => {}
        }
    }
}

pub(super) struct StreamWorker {
    control: WorkerControl,
    messages: Option<Receiver<StreamMessage>>,
    recycle: SyncSender<Vec<i16>>,
    handle: Option<JoinHandle<()>>,
    #[cfg(test)]
    counts: Arc<TestWorkerCounts>,
}

impl StreamWorker {
    pub(super) fn start(
        bytes: Arc<[u8]>,
        looping: bool,
        diagnostics: NativeAudioDiagnosticsRecorder,
    ) -> anyhow::Result<Self> {
        Self::start_with_driver(bytes, looping, diagnostics, Arc::new(stream_mp3_once))
    }

    pub(super) fn start_with_driver(
        bytes: Arc<[u8]>,
        looping: bool,
        diagnostics: NativeAudioDiagnosticsRecorder,
        driver: Arc<DecodePassDriver>,
    ) -> anyhow::Result<Self> {
        let (message_tx, message_rx) = mpsc::sync_channel(STREAM_MESSAGE_CAPACITY);
        let (recycle_tx, recycle_rx) = mpsc::sync_channel(STREAM_CHUNK_BUFFER_COUNT);
        for _ in 0..STREAM_CHUNK_BUFFER_COUNT {
            recycle_tx
                .send(Vec::with_capacity(MAX_STREAM_CHUNK_SAMPLES))
                .expect("new stream recycle channel must be connected");
        }
        let (wake_tx, wake_rx) = mpsc::sync_channel(1);
        let control = WorkerControl {
            looping: Arc::new(AtomicBool::new(looping)),
            cancelled: Arc::new(AtomicBool::new(false)),
            generation: Arc::new(AtomicU64::new(0)),
            wake: wake_tx,
        };
        let worker_control = control.clone();
        #[cfg(test)]
        let counts = Arc::new(TestWorkerCounts::default());
        #[cfg(test)]
        let worker_counts = Arc::clone(&counts);
        let handle = ThreadBuilder::new()
            .name("engine-native-audio-mp3-stream-worker".to_owned())
            .spawn(move || {
                #[cfg(test)]
                let _live = LiveWorkerGuard::started(worker_counts);
                run_mp3_stream_worker(
                    bytes,
                    worker_control,
                    wake_rx,
                    message_tx,
                    recycle_rx,
                    diagnostics,
                    driver,
                );
            })
            .map_err(|error| {
                anyhow::anyhow!("native streamed MP3 worker failed to start: {error}")
            })?;
        Ok(Self {
            control,
            messages: Some(message_rx),
            recycle: recycle_tx,
            handle: Some(handle),
            #[cfg(test)]
            counts,
        })
    }

    pub(super) fn set_looping(&self, looping: bool) -> u64 {
        self.control.set_looping(looping)
    }

    pub(super) fn try_recv(&self) -> Option<StreamMessage> {
        match self.messages.as_ref()?.try_recv() {
            Ok(message) => Some(message),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(StreamMessage::Disconnected),
        }
    }

    pub(super) fn recycle(&self, samples: Vec<i16>) {
        match self.recycle.try_send(samples) {
            Ok(()) | Err(TrySendError::Disconnected(_)) => {}
            Err(TrySendError::Full(_)) => {
                debug_assert!(false, "stream recycle queue exceeded its four-buffer pool");
            }
        }
    }

    pub(super) fn begin_retire(&mut self) -> Option<RetiredStreamWorker> {
        self.control.cancel();
        drop(self.messages.take());
        self.handle.take().map(RetiredStreamWorker::new)
    }

    #[cfg(test)]
    pub(super) fn synthetic(looping: bool) -> (Self, SyntheticStreamTransport) {
        let (message_tx, message_rx) = mpsc::sync_channel(STREAM_MESSAGE_CAPACITY * 4);
        let (recycle_tx, recycle_rx) = mpsc::sync_channel(STREAM_CHUNK_BUFFER_COUNT * 4);
        let (wake_tx, wake_rx) = mpsc::sync_channel(1);
        let control = WorkerControl {
            looping: Arc::new(AtomicBool::new(looping)),
            cancelled: Arc::new(AtomicBool::new(false)),
            generation: Arc::new(AtomicU64::new(0)),
            wake: wake_tx,
        };
        (
            Self {
                control: control.clone(),
                messages: Some(message_rx),
                recycle: recycle_tx,
                handle: None,
                counts: Arc::new(TestWorkerCounts::default()),
            },
            SyntheticStreamTransport {
                messages: message_tx,
                recycled: recycle_rx,
                control,
                wake: wake_rx,
            },
        )
    }

    #[cfg(test)]
    pub(super) fn worker_counts(&self) -> (usize, usize, usize) {
        (
            self.counts.starts.load(Ordering::Acquire),
            self.counts.live.load(Ordering::Acquire),
            self.counts.max_live.load(Ordering::Acquire),
        )
    }

    #[cfg(test)]
    pub(super) fn worker_counts_handle(&self) -> WorkerCountsHandle {
        WorkerCountsHandle(Arc::clone(&self.counts))
    }
}

impl Drop for StreamWorker {
    fn drop(&mut self) {
        self.control.cancel();
        drop(self.messages.take());
        debug_assert!(
            self.handle.is_none() || std::thread::panicking(),
            "stream worker ownership must move to the backend reaper before drop"
        );
    }
}

fn run_mp3_stream_worker(
    bytes: Arc<[u8]>,
    control: WorkerControl,
    wake: Receiver<()>,
    messages: SyncSender<StreamMessage>,
    recycle: Receiver<Vec<i16>>,
    diagnostics: NativeAudioDiagnosticsRecorder,
    driver: Arc<DecodePassDriver>,
) {
    loop {
        if control.cancelled.load(Ordering::Acquire) {
            return;
        }
        let generation = control.generation.load(Ordering::Acquire);
        match driver(&bytes, generation, &control.cancelled, &messages, &recycle) {
            Ok(DecodePassOutcome::EndOfFile { produced_pcm }) => {
                if !produced_pcm {
                    let error = "streamed MP3 decode pass reached EOF without producing PCM";
                    diagnostics.record_stream_error(error);
                    let _ = messages.send(StreamMessage::Error(error.to_owned()));
                    return;
                }
                if control.cancelled.load(Ordering::Acquire) {
                    return;
                }
                if control.looping.load(Ordering::Acquire) {
                    continue;
                }
                if messages.send(StreamMessage::End { generation }).is_err() {
                    return;
                }
                loop {
                    if control.cancelled.load(Ordering::Acquire) {
                        return;
                    }
                    if control.looping.load(Ordering::Acquire) {
                        break;
                    }
                    if wake.recv().is_err() {
                        return;
                    }
                }
            }
            Ok(DecodePassOutcome::OutputDisconnected | DecodePassOutcome::Cancelled) => return,
            Err(error) => {
                diagnostics.record_stream_error(&error);
                let _ = messages.send(StreamMessage::Error(error.to_string()));
                return;
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DecodePassOutcome {
    EndOfFile { produced_pcm: bool },
    OutputDisconnected,
    Cancelled,
}

pub(super) type DecodePassDriver = dyn Fn(
        &Arc<[u8]>,
        u64,
        &AtomicBool,
        &SyncSender<StreamMessage>,
        &Receiver<Vec<i16>>,
    ) -> anyhow::Result<DecodePassOutcome>
    + Send
    + Sync
    + 'static;

fn stream_mp3_once(
    bytes: &Arc<[u8]>,
    generation: u64,
    cancelled: &AtomicBool,
    messages: &SyncSender<StreamMessage>,
    recycle: &Receiver<Vec<i16>>,
) -> anyhow::Result<DecodePassOutcome> {
    let source = Box::new(Cursor::new(Arc::clone(bytes)));
    let stream = MediaSourceStream::new(source, Default::default());
    let mut hint = Hint::new();
    hint.with_extension("mp3");
    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            stream,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|error| anyhow::anyhow!("failed to probe streamed MP3 audio: {error}"))?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or_else(|| anyhow::anyhow!("streamed MP3 has no default audio track"))?;
    let codec_params = track
        .codec_params
        .as_ref()
        .and_then(|params| params.audio())
        .ok_or_else(|| anyhow::anyhow!("streamed MP3 track has no audio codec parameters"))?;
    let track_id = track.id;
    let sample_rate = codec_params
        .sample_rate
        .ok_or_else(|| anyhow::anyhow!("streamed MP3 track has no sample rate"))?;
    let channels = codec_params
        .channels
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("streamed MP3 track has no channel layout"))?
        .count() as u16;
    if channels == 0 || channels > 2 {
        anyhow::bail!("streamed MP3 track has unsupported channel count {channels}");
    }
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(codec_params, &AudioDecoderOptions::default())
        .map_err(|error| anyhow::anyhow!("failed to create streamed MP3 decoder: {error}"))?;
    let mut produced_pcm = false;

    loop {
        if cancelled.load(Ordering::Acquire) {
            return Ok(DecodePassOutcome::Cancelled);
        }
        let Some(packet) = format.next_packet()? else {
            break;
        };
        if packet.track_id != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(buffer) => {
                if buffer.samples_interleaved() > MAX_STREAM_CHUNK_SAMPLES {
                    anyhow::bail!(
                        "streamed MP3 decoder produced {} samples, exceeding chunk maximum {MAX_STREAM_CHUNK_SAMPLES}",
                        buffer.samples_interleaved()
                    );
                }
                if buffer.samples_interleaved() == 0 {
                    continue;
                }
                let Some(mut samples) = wait_for_recycled_buffer(recycle, cancelled) else {
                    return Ok(DecodePassOutcome::Cancelled);
                };
                copy_symphonia_samples(&mut samples, buffer);
                if !samples.is_empty()
                    && messages
                        .send(StreamMessage::Chunk(StreamChunk {
                            generation,
                            sample_rate,
                            channels,
                            samples,
                        }))
                        .is_err()
                {
                    return Ok(DecodePassOutcome::OutputDisconnected);
                }
                produced_pcm = true;
            }
            Err(SymphoniaError::DecodeError(error)) => {
                return Err(anyhow::anyhow!(
                    "failed to decode streamed MP3 packet: {error}"
                ));
            }
            Err(SymphoniaError::ResetRequired) => {
                anyhow::bail!("streamed MP3 decoder reset is not supported in native audio");
            }
            Err(error) => {
                return Err(anyhow::anyhow!(
                    "failed to decode streamed MP3 packet: {error}"
                ));
            }
        }
    }
    Ok(DecodePassOutcome::EndOfFile { produced_pcm })
}

fn wait_for_recycled_buffer(
    recycle: &Receiver<Vec<i16>>,
    cancelled: &AtomicBool,
) -> Option<Vec<i16>> {
    loop {
        if cancelled.load(Ordering::Acquire) {
            return None;
        }
        match recycle.recv_timeout(RECYCLE_WAIT) {
            Ok(samples) => return Some(samples),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return None,
        }
    }
}

fn copy_symphonia_samples(samples: &mut Vec<i16>, buffer: GenericAudioBufferRef<'_>) {
    samples.clear();
    debug_assert!(buffer.samples_interleaved() <= samples.capacity());
    samples.resize(buffer.samples_interleaved(), 0);
    buffer.copy_to_slice_interleaved(samples.as_mut_slice());
}

pub(in crate::desktop::audio) struct RetiredStreamWorker {
    handle: Option<JoinHandle<()>>,
}

impl RetiredStreamWorker {
    fn new(handle: JoinHandle<()>) -> Self {
        Self {
            handle: Some(handle),
        }
    }

    fn into_handle(mut self) -> JoinHandle<()> {
        self.handle
            .take()
            .expect("retired stream worker handle must be present")
    }

    #[cfg(test)]
    pub(super) fn from_test_handle(handle: JoinHandle<()>) -> Self {
        Self::new(handle)
    }
}

impl Drop for RetiredStreamWorker {
    fn drop(&mut self) {
        debug_assert!(
            self.handle.is_none() || std::thread::panicking(),
            "retired stream worker ownership was dropped instead of joined by a reaper"
        );
    }
}

pub(in crate::desktop::audio) struct Retirement {
    pub(in crate::desktop::audio) slot: usize,
    pub(in crate::desktop::audio) worker: RetiredStreamWorker,
}

pub(super) enum ReaperCommand {
    Retire(Retirement),
    Barrier(Sender<()>),
}

pub(in crate::desktop::audio) struct StreamWorkerReaper {
    commands: Option<SyncSender<ReaperCommand>>,
    joined_slots: Receiver<usize>,
    handle: Option<JoinHandle<()>>,
}

impl StreamWorkerReaper {
    pub(in crate::desktop::audio) fn start() -> anyhow::Result<Self> {
        Self::start_with_capacity(STREAM_REAPER_CAPACITY)
    }

    #[cfg(test)]
    pub(super) fn start_for_test(capacity: usize) -> anyhow::Result<Self> {
        Self::start_with_capacity(capacity)
    }

    fn start_with_capacity(capacity: usize) -> anyhow::Result<Self> {
        let (commands, receiver) = mpsc::sync_channel(capacity);
        let (joined_slot_tx, joined_slots) = mpsc::sync_channel(MAX_STREAM_WORKERS);
        let handle = ThreadBuilder::new()
            .name("engine-native-audio-stream-reaper".to_owned())
            .spawn(move || run_reaper(receiver, joined_slot_tx))
            .map_err(|error| {
                anyhow::anyhow!("native audio stream reaper failed to start: {error}")
            })?;
        Ok(Self {
            commands: Some(commands),
            joined_slots,
            handle: Some(handle),
        })
    }

    pub(in crate::desktop::audio) fn try_retire(
        &self,
        retirement: Retirement,
    ) -> Result<(), Retirement> {
        let Some(commands) = self.commands.as_ref() else {
            return Err(retirement);
        };
        match commands.try_send(ReaperCommand::Retire(retirement)) {
            Ok(()) => Ok(()),
            Err(
                TrySendError::Full(ReaperCommand::Retire(retirement))
                | TrySendError::Disconnected(ReaperCommand::Retire(retirement)),
            ) => Err(retirement),
            Err(
                TrySendError::Full(ReaperCommand::Barrier(_))
                | TrySendError::Disconnected(ReaperCommand::Barrier(_)),
            ) => unreachable!(),
        }
    }

    pub(in crate::desktop::audio) fn retire_blocking(
        &self,
        retirement: Retirement,
    ) -> Result<(), Retirement> {
        let Some(commands) = &self.commands else {
            return Err(retirement);
        };
        match commands.send(ReaperCommand::Retire(retirement)) {
            Ok(()) => Ok(()),
            Err(mpsc::SendError(ReaperCommand::Retire(retirement))) => Err(retirement),
            Err(mpsc::SendError(ReaperCommand::Barrier(_))) => unreachable!(),
        }
    }

    pub(in crate::desktop::audio) fn try_recv_joined_slot(&self) -> Option<usize> {
        self.joined_slots.try_recv().ok()
    }

    pub(in crate::desktop::audio) fn shutdown(&mut self) {
        let Some(commands) = self.commands.take() else {
            return;
        };
        let (acknowledge, acknowledged) = mpsc::channel();
        commands
            .send(ReaperCommand::Barrier(acknowledge))
            .expect("stream reaper must acknowledge backend shutdown");
        acknowledged
            .recv()
            .expect("stream reaper stopped before acknowledging backend shutdown");
        drop(commands);
        if let Some(handle) = self.handle.take() {
            join_worker_with_warning(handle);
        }
    }
}

impl Drop for StreamWorkerReaper {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn run_reaper(commands: Receiver<ReaperCommand>, joined_slots: SyncSender<usize>) {
    while let Ok(command) = commands.recv() {
        match command {
            ReaperCommand::Retire(retirement) => {
                let slot = retirement.slot;
                join_worker_with_warning(retirement.worker.into_handle());
                if joined_slots.send(slot).is_err() {
                    return;
                }
            }
            ReaperCommand::Barrier(acknowledge) => {
                let _ = acknowledge.send(());
            }
        }
    }
}

#[cfg(test)]
pub(super) struct SyntheticStreamTransport {
    pub(super) messages: SyncSender<StreamMessage>,
    pub(super) recycled: Receiver<Vec<i16>>,
    control: WorkerControl,
    wake: Receiver<()>,
}

#[cfg(test)]
impl SyntheticStreamTransport {
    pub(super) fn chunk(&self, sample_rate: u32, channels: u16, samples: Vec<i16>) {
        self.chunk_for_generation(
            self.control.generation.load(Ordering::Acquire),
            sample_rate,
            channels,
            samples,
        );
    }

    pub(super) fn chunk_for_generation(
        &self,
        generation: u64,
        sample_rate: u32,
        channels: u16,
        samples: Vec<i16>,
    ) {
        self.messages
            .send(StreamMessage::Chunk(StreamChunk {
                generation,
                sample_rate,
                channels,
                samples,
            }))
            .expect("synthetic stream playback should be connected");
    }

    pub(super) fn end(&self) {
        self.messages
            .send(StreamMessage::End {
                generation: self.control.generation.load(Ordering::Acquire),
            })
            .expect("synthetic stream playback should be connected");
    }

    pub(super) fn error(&self, error: &str) {
        self.messages
            .send(StreamMessage::Error(error.to_owned()))
            .expect("synthetic stream playback should be connected");
    }

    pub(super) fn wake_count(&self) -> usize {
        let mut count = 0;
        while self.wake.try_recv().is_ok() {
            count += 1;
        }
        count
    }

    pub(super) fn cancel(&self) {
        self.control.cancel();
    }

    pub(super) fn looping(&self) -> bool {
        self.control.looping.load(Ordering::Acquire)
    }

    pub(super) fn cancelled(&self) -> bool {
        self.control.cancelled.load(Ordering::Acquire)
    }
}

#[cfg(test)]
use std::sync::atomic::AtomicUsize;

#[cfg(test)]
#[derive(Default)]
struct TestWorkerCounts {
    starts: AtomicUsize,
    live: AtomicUsize,
    max_live: AtomicUsize,
}

#[cfg(test)]
#[derive(Clone)]
pub(super) struct WorkerCountsHandle(Arc<TestWorkerCounts>);

#[cfg(test)]
impl WorkerCountsHandle {
    pub(super) fn snapshot(&self) -> (usize, usize, usize) {
        (
            self.0.starts.load(Ordering::Acquire),
            self.0.live.load(Ordering::Acquire),
            self.0.max_live.load(Ordering::Acquire),
        )
    }
}

#[cfg(test)]
struct LiveWorkerGuard;

#[cfg(test)]
impl LiveWorkerGuard {
    fn started(counts: Arc<TestWorkerCounts>) -> LiveWorkerGuardWithCounts {
        counts.starts.fetch_add(1, Ordering::AcqRel);
        let live = counts.live.fetch_add(1, Ordering::AcqRel) + 1;
        counts.max_live.fetch_max(live, Ordering::AcqRel);
        LiveWorkerGuardWithCounts { counts }
    }
}

#[cfg(test)]
struct LiveWorkerGuardWithCounts {
    counts: Arc<TestWorkerCounts>,
}

#[cfg(test)]
impl Drop for LiveWorkerGuardWithCounts {
    fn drop(&mut self) {
        self.counts.live.fetch_sub(1, Ordering::AcqRel);
    }
}

#[cfg(test)]
pub(super) fn wait_for_recycled_buffer_for_test(
    recycle: &Receiver<Vec<i16>>,
    cancelled: &AtomicBool,
) -> Option<Vec<i16>> {
    wait_for_recycled_buffer(recycle, cancelled)
}
