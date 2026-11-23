//! Background decoder worker for software host audio installs.
//!
//! The `AudioBackend` install path can return `Pending`; this worker keeps
//! resident OGG and MP3 decoding off the game thread. A bounded shared queue owns queued,
//! active, and completed jobs; the backend polls completed `DecodedPcm` payloads
//! during `Audio::prepare`. Cancellation never waits for decoder work.
//!
//! The decoders themselves (`symphonia`'s) are opened in the child modules,
//! which the streamed passes in `stream/codecs.rs` share: [`ogg_vorbis`] for
//! OGG Vorbis, [`mp3`] for MP3, and [`planar`] for the conversion of decoded
//! buffers to `i16`.

mod audio_bytes;
pub(in crate::audio) mod frame_positions;
#[cfg(test)]
mod install_tests;
pub(in crate::audio) mod mp3;
#[cfg(test)]
pub(in crate::audio) mod mp3_reference_tests;
#[cfg(test)]
pub(in crate::audio) mod mp3_tests;
mod multichannel_ogg;
pub(in crate::audio) mod ogg_vorbis;
pub(in crate::audio) mod planar;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{Builder as ThreadBuilder, JoinHandle};

use engine_core::DecodedPcm;

use super::stream::StreamCodec;
use crate::diagnostics::{catch_decoder_panic, join_worker_with_warning};
use mp3::Mp3Reader;
use ogg_vorbis::OggVorbisReader;
use planar::PlanarFrames;

pub(super) const MAX_PENDING_DECODE_JOBS: usize = 8;
pub(super) const MAX_PENDING_DECODE_BYTES: usize = 16 * 1024 * 1024;

pub(super) struct DecodeWorker {
    shared: Arc<(Mutex<DecodeQueueState>, Condvar)>,
    handle: Option<JoinHandle<()>>,
}

impl DecodeWorker {
    pub(super) fn start() -> anyhow::Result<Self> {
        Self::start_with_decoder(Arc::new(decode_resident))
    }

    fn start_with_decoder(decoder: Arc<DecodeFn>) -> anyhow::Result<Self> {
        let shared = Arc::new((Mutex::new(DecodeQueueState::new()), Condvar::new()));
        let worker_shared = Arc::clone(&shared);
        let handle = ThreadBuilder::new()
            .name("engine-audio-audio-decode-worker".to_owned())
            .spawn(move || run_worker(worker_shared, decoder))
            .map_err(|error| {
                anyhow::anyhow!("software audio decode worker failed to start: {error}")
            })?;
        Ok(Self {
            shared,
            handle: Some(handle),
        })
    }

    /// Whether a payload of `encoded_bytes` fits in the queue now. Errors when
    /// it never would: larger than the whole byte budget, or the worker
    /// stopped.
    pub(super) fn has_room(&self, encoded_bytes: usize) -> anyhow::Result<bool> {
        if encoded_bytes > MAX_PENDING_DECODE_BYTES {
            anyhow::bail!(
                "software audio decode payload of {encoded_bytes} bytes exceeds the queue budget of {MAX_PENDING_DECODE_BYTES}"
            );
        }
        let (state, _) = &*self.shared;
        let state = state.lock().expect("software decode queue poisoned");
        if state.shutdown {
            anyhow::bail!("software audio decode worker stopped");
        }
        Ok(state.accepted_jobs() < MAX_PENDING_DECODE_JOBS
            && state.encoded_bytes + encoded_bytes <= MAX_PENDING_DECODE_BYTES)
    }

    /// The jobs and encoded bytes the worker holds.
    #[cfg(test)]
    pub(super) fn load(&self) -> (usize, usize) {
        let (state, _) = &*self.shared;
        let state = state.lock().expect("software decode queue poisoned");
        (state.accepted_jobs(), state.encoded_bytes)
    }

    pub(super) fn enqueue(&self, sound_id: u64, payload: DecodePayload) -> anyhow::Result<()> {
        let encoded_bytes = payload.encoded_bytes();
        let (state, wake) = &*self.shared;
        let mut state = state.lock().expect("software decode queue poisoned");
        if state.shutdown {
            anyhow::bail!("software audio decode worker stopped before sound #{sound_id} enqueue");
        }
        if state
            .queued
            .iter()
            .any(|request| request.sound_id == sound_id)
            || state
                .active
                .as_ref()
                .is_some_and(|active| active.sound_id == sound_id)
            || state
                .completions
                .iter()
                .any(|completion| completion.sound_id == sound_id)
        {
            anyhow::bail!("software audio decode job already exists for sound #{sound_id}");
        }
        if state.accepted_jobs() >= MAX_PENDING_DECODE_JOBS {
            anyhow::bail!(
                "software audio decode queue is full for sound #{sound_id}: max in-flight jobs {MAX_PENDING_DECODE_JOBS}"
            );
        }
        let total_bytes = state
            .encoded_bytes
            .checked_add(encoded_bytes)
            .ok_or_else(|| anyhow::anyhow!("software audio decode byte accounting overflow"))?;
        if total_bytes > MAX_PENDING_DECODE_BYTES {
            anyhow::bail!(
                "software audio decode byte budget exceeded for sound #{sound_id}: current {} + requested {encoded_bytes} > max {MAX_PENDING_DECODE_BYTES}",
                state.encoded_bytes
            );
        }
        state.queued.push_back(DecodeRequest {
            sound_id,
            payload,
            encoded_bytes,
            cancelled: Arc::new(AtomicBool::new(false)),
        });
        state.encoded_bytes = total_bytes;
        #[cfg(test)]
        {
            state.job_high_water = state.job_high_water.max(state.accepted_jobs());
            state.byte_high_water = state.byte_high_water.max(state.encoded_bytes);
        }
        wake.notify_one();
        Ok(())
    }

    pub(super) fn cancel(&self, sound_id: u64) -> bool {
        let (state, wake) = &*self.shared;
        let mut state = state.lock().expect("software decode queue poisoned");
        if let Some(index) = state
            .queued
            .iter()
            .position(|request| request.sound_id == sound_id)
        {
            let request = state
                .queued
                .remove(index)
                .expect("queued decode index was just found");
            request.cancelled.store(true, Ordering::Release);
            state.encoded_bytes = state.encoded_bytes.saturating_sub(request.encoded_bytes);
            wake.notify_all();
            return true;
        }
        if let Some(active) = &state.active {
            if active.sound_id == sound_id {
                active.cancelled.store(true, Ordering::Release);
                wake.notify_all();
                return true;
            }
        }
        if let Some(index) = state
            .completions
            .iter()
            .position(|completion| completion.sound_id == sound_id)
        {
            let completion = state
                .completions
                .remove(index)
                .expect("completion index was just found");
            state.encoded_bytes = state.encoded_bytes.saturating_sub(completion.held_bytes);
            wake.notify_all();
            return true;
        }
        false
    }

    pub(super) fn drain_completions(&self) -> Vec<DecodeCompletion> {
        let (state, wake) = &*self.shared;
        let mut state = state.lock().expect("software decode queue poisoned");
        let mut completions = Vec::with_capacity(state.completions.len());
        while let Some(completion) = state.completions.pop_front() {
            state.encoded_bytes = state.encoded_bytes.saturating_sub(completion.held_bytes);
            completions.push(completion);
        }
        wake.notify_all();
        completions
    }

    #[cfg(test)]
    pub(super) fn stop_accepting_for_test(&self) {
        let (state, wake) = &*self.shared;
        state
            .lock()
            .expect("software decode queue poisoned")
            .shutdown = true;
        wake.notify_all();
    }
}

impl Drop for DecodeWorker {
    fn drop(&mut self) {
        let (state, wake) = &*self.shared;
        {
            let mut state = state.lock().expect("software decode queue poisoned");
            state.shutdown = true;
            for request in state.queued.drain(..) {
                request.cancelled.store(true, Ordering::Release);
            }
            state.encoded_bytes = state
                .active
                .as_ref()
                .map_or(0, |active| active.encoded_bytes);
            if let Some(active) = &state.active {
                active.cancelled.store(true, Ordering::Release);
            }
            state.completions.clear();
        }
        wake.notify_all();
        if let Some(handle) = self.handle.take() {
            join_worker_with_warning(handle);
        }
    }
}

pub(super) struct DecodeRequest {
    pub(super) sound_id: u64,
    pub(super) payload: DecodePayload,
    encoded_bytes: usize,
    cancelled: Arc<AtomicBool>,
}

pub(super) enum DecodePayload {
    Ogg(Arc<[u8]>),
    /// An MP3's frames as the loader found them, back to back.
    Mp3(Arc<[u8]>),
}

/// What a resident decode gives the backend to install.
#[derive(Debug)]
pub(super) enum DecodeOutcome {
    /// The sound fits the resident budget.
    Resident(DecodedPcm),
    /// The sound decoded past the resident budget, which the loader could
    /// not foresee (its length from the headers is not exact): it is
    /// installed as a streamed sound over the same bytes instead of failing.
    Streamed {
        bytes: Arc<[u8]>,
        codec: StreamCodec,
    },
}

pub(super) struct DecodeCompletion {
    pub(super) sound_id: u64,
    pub(super) result: Result<DecodeOutcome, String>,
    /// Encoded bytes the completion still holds and the queue still
    /// charges: a fallback's payload, until it is drained or cancelled.
    held_bytes: usize,
}

impl DecodePayload {
    fn encoded_bytes(&self) -> usize {
        match self {
            Self::Ogg(bytes) | Self::Mp3(bytes) => bytes.len(),
        }
    }
}

struct ActiveDecode {
    sound_id: u64,
    encoded_bytes: usize,
    cancelled: Arc<AtomicBool>,
}

struct DecodeQueueState {
    queued: VecDeque<DecodeRequest>,
    active: Option<ActiveDecode>,
    completions: VecDeque<DecodeCompletion>,
    encoded_bytes: usize,
    shutdown: bool,
    #[cfg(test)]
    job_high_water: usize,
    #[cfg(test)]
    byte_high_water: usize,
    #[cfg(test)]
    actual_starts: usize,
    #[cfg(test)]
    completion_high_water: usize,
}

impl DecodeQueueState {
    fn new() -> Self {
        Self {
            queued: VecDeque::with_capacity(MAX_PENDING_DECODE_JOBS),
            active: None,
            completions: VecDeque::with_capacity(MAX_PENDING_DECODE_JOBS),
            encoded_bytes: 0,
            shutdown: false,
            #[cfg(test)]
            job_high_water: 0,
            #[cfg(test)]
            byte_high_water: 0,
            #[cfg(test)]
            actual_starts: 0,
            #[cfg(test)]
            completion_high_water: 0,
        }
    }

    fn accepted_jobs(&self) -> usize {
        self.queued.len() + usize::from(self.active.is_some()) + self.completions.len()
    }
}

type DecodeFn =
    dyn Fn(DecodePayload, &AtomicBool) -> anyhow::Result<DecodeOutcome> + Send + Sync + 'static;

/// Decodes a resident payload, or hands it on to be streamed when it
/// decodes past the budget. The decode stops before its samples grow past
/// the budget and drops them, so at most the budget (30 s or 8 MiB of
/// `i16`) is held besides the payload.
pub(super) fn decode_resident(
    payload: DecodePayload,
    cancelled: &AtomicBool,
) -> anyhow::Result<DecodeOutcome> {
    let (bytes, codec) = match payload {
        DecodePayload::Ogg(bytes) => (bytes, StreamCodec::Ogg),
        DecodePayload::Mp3(bytes) => (bytes, StreamCodec::Mp3),
    };
    let decoded = match codec {
        StreamCodec::Ogg => decode_ogg(Arc::clone(&bytes), cancelled),
        StreamCodec::Mp3 => decode_mp3(Arc::clone(&bytes), cancelled),
    };
    match decoded {
        Ok(pcm) => Ok(DecodeOutcome::Resident(pcm)),
        Err(error) if error.downcast_ref::<ExceedsResidentBudget>().is_some() => {
            Ok(DecodeOutcome::Streamed { bytes, codec })
        }
        Err(error) => Err(error),
    }
}

/// A resident decode reached the resident budget.
#[derive(Debug)]
pub(in crate::audio) struct ExceedsResidentBudget;

impl std::fmt::Display for ExceedsResidentBudget {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("audio exceeds the resident sound budget of 30 s or 8,388,608 bytes")
    }
}

impl std::error::Error for ExceedsResidentBudget {}

fn run_worker(shared: Arc<(Mutex<DecodeQueueState>, Condvar)>, decoder: Arc<DecodeFn>) {
    loop {
        let request = {
            let (state, wake) = &*shared;
            let mut state = state.lock().expect("software decode queue poisoned");
            while state.queued.is_empty() && !state.shutdown {
                state = wake.wait(state).expect("software decode queue poisoned");
            }
            if state.shutdown {
                return;
            }
            let request = state
                .queued
                .pop_front()
                .expect("worker woke for a queued decode");
            state.active = Some(ActiveDecode {
                sound_id: request.sound_id,
                encoded_bytes: request.encoded_bytes,
                cancelled: Arc::clone(&request.cancelled),
            });
            #[cfg(test)]
            {
                state.actual_starts += 1;
            }
            wake.notify_all();
            request
        };

        let result = if request.cancelled.load(Ordering::Acquire) {
            Err(anyhow::anyhow!("software audio decode was cancelled"))
        } else {
            catch_decoder_panic(|| decoder(request.payload, &request.cancelled))
        }
        .map_err(|error| error.to_string());

        let (state, wake) = &*shared;
        let mut state = state.lock().expect("software decode queue poisoned");
        let active = state
            .active
            .take()
            .expect("worker completion has an active decode");
        // A fallback hands its payload on in the completion, which keeps it
        // charged until drained; anything else frees it now.
        let held_bytes = match &result {
            Ok(DecodeOutcome::Streamed { .. }) => active.encoded_bytes,
            _ => 0,
        };
        state.encoded_bytes = state.encoded_bytes.saturating_sub(active.encoded_bytes);
        if !state.shutdown && !active.cancelled.load(Ordering::Acquire) {
            debug_assert!(state.accepted_jobs() < MAX_PENDING_DECODE_JOBS);
            if state.completions.len() < MAX_PENDING_DECODE_JOBS {
                state.encoded_bytes += held_bytes;
                state.completions.push_back(DecodeCompletion {
                    sound_id: active.sound_id,
                    result,
                    held_bytes,
                });
                #[cfg(test)]
                {
                    state.completion_high_water =
                        state.completion_high_water.max(state.completions.len());
                }
            }
        }
        wake.notify_all();
    }
}

/// The longest resident sound, as the loader routes by (`engine-core`'s
/// `RESIDENT_MAX_SECONDS`).
const RESIDENT_MAX_SECONDS: u64 = 30;
/// The most `i16` bytes a resident sound holds (`engine-core`'s
/// `RESIDENT_MAX_I16_BYTES`).
const RESIDENT_MAX_I16_BYTES: usize = 8 * 1024 * 1024;

/// The resident budget in samples: whichever of the two limits comes first.
fn resident_sample_limit(sample_rate: u32, channels: u16) -> usize {
    let by_length = u64::from(sample_rate) * u64::from(channels) * RESIDENT_MAX_SECONDS;
    by_length.min((RESIDENT_MAX_I16_BYTES / std::mem::size_of::<i16>()) as u64) as usize
}

pub(in crate::audio) fn decode_ogg(
    bytes: impl Into<Arc<[u8]>>,
    cancelled: &AtomicBool,
) -> anyhow::Result<DecodedPcm> {
    if cancelled.load(Ordering::Acquire) {
        anyhow::bail!("software audio decode was cancelled");
    }
    let bytes = bytes.into();
    let mut reader = OggVorbisReader::open(std::sync::Arc::clone(&bytes))
        .map_err(|error| anyhow::anyhow!("failed to decode OGG audio: {error:#}"))?;
    let (sample_rate, channels) = (reader.sample_rate(), reader.channels());
    if channels > 2 {
        drop(reader);
        return multichannel_ogg::decode_ogg_with_lewton(&bytes, cancelled);
    }
    let limit = resident_sample_limit(sample_rate, channels);
    let mut samples = Vec::new();
    loop {
        if cancelled.load(Ordering::Acquire) {
            anyhow::bail!("software audio decode was cancelled");
        }
        let Some(packet) = reader
            .next_frames(None)
            .map_err(|error| anyhow::anyhow!("failed to read OGG audio packet: {error:#}"))?
        else {
            break;
        };
        append_resident_frames(&mut samples, &packet.frames, channels, limit)?;
    }
    if samples.is_empty() {
        anyhow::bail!("OGG decoded no audio");
    }
    DecodedPcm::new(sample_rate, channels, samples)
}

/// Decodes a resident MP3: the frames the loader found, back to back.
pub(in crate::audio) fn decode_mp3(
    bytes: impl Into<Arc<[u8]>>,
    cancelled: &AtomicBool,
) -> anyhow::Result<DecodedPcm> {
    if cancelled.load(Ordering::Acquire) {
        anyhow::bail!("software audio decode was cancelled");
    }
    // The loader's frames start with no tag, so none is skipped.
    let mut reader = Mp3Reader::open_shared(bytes.into(), "MP3")
        .map_err(|error| anyhow::anyhow!("failed to decode MP3 audio: {error:#}"))?;
    let (sample_rate, channels) = (reader.sample_rate(), reader.channels());
    let limit = resident_sample_limit(sample_rate, channels);
    let mut samples = Vec::new();
    loop {
        if cancelled.load(Ordering::Acquire) {
            anyhow::bail!("software audio decode was cancelled");
        }
        let Some(packet) = reader
            .next_frames(None)
            .map_err(|error| anyhow::anyhow!("failed to decode MP3 audio: {error:#}"))?
        else {
            break;
        };
        append_resident_frames(&mut samples, &packet.frames, channels, limit)?;
    }
    // As a streamed pass that produced nothing fails its stream.
    if samples.is_empty() {
        anyhow::bail!(
            "MP3 decoded no audio: {} packets failed to decode",
            reader.skipped_packets()
        );
    }
    DecodedPcm::new(sample_rate, channels, samples)
}

/// Appends one decoded packet, the budget checked before the vector grows.
fn append_resident_frames(
    samples: &mut Vec<i16>,
    frames: &PlanarFrames<'_>,
    channels: u16,
    limit: usize,
) -> anyhow::Result<()> {
    if frames.channels() != channels {
        anyhow::bail!("audio changed its channel count");
    }
    reserve_resident_samples(samples, frames.frames() * usize::from(channels), limit)?;
    frames.extend_interleaved(samples, 0..frames.frames());
    Ok(())
}

// Reject before allocation so compressed OGG cannot escape the resident policy.
fn reserve_resident_samples(
    samples: &mut Vec<i16>,
    additional: usize,
    limit: usize,
) -> anyhow::Result<()> {
    if additional > limit.saturating_sub(samples.len()) {
        return Err(ExceedsResidentBudget.into());
    }
    let required = samples.len() + additional;
    if required > samples.capacity() {
        let capacity = samples
            .capacity()
            .saturating_mul(2)
            .max(required)
            .min(limit);
        samples.reserve_exact(capacity - samples.len());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn wait_for_state(worker: &DecodeWorker, predicate: impl Fn(&DecodeQueueState) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(2);
        let (state, wake) = &*worker.shared;
        let mut state = state.lock().expect("software decode queue poisoned");
        while !predicate(&state) {
            // Panics only after releasing the lock, so that a timeout fails
            // the test instead of poisoning the queue the worker's drop needs.
            let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                drop(state);
                panic!("timed out waiting for deterministic decode state");
            };
            let (next, timeout) = wake
                .wait_timeout(state, remaining)
                .expect("software decode queue poisoned");
            state = next;
            if timeout.timed_out() && !predicate(&state) {
                drop(state);
                panic!("timed out waiting for decode state");
            }
        }
    }

    fn test_pcm() -> anyhow::Result<DecodeOutcome> {
        DecodedPcm::new(1, 1, vec![1]).map(DecodeOutcome::Resident)
    }

    #[test]
    fn decodes_committed_ogg_fixture() -> anyhow::Result<()> {
        let bytes = include_bytes!(
            "../../../../examples/assets/kenney-new-platformer-pack/sounds/sfx_jump.ogg"
        );
        let pcm = decode_ogg(bytes.to_vec(), &AtomicBool::new(false))?;

        assert_eq!((pcm.sample_rate, pcm.channels), (44_100, 1));
        assert!(!pcm.samples.is_empty());
        assert!(pcm.samples.iter().any(|sample| *sample != 0));
        Ok(())
    }

    #[test]
    fn resident_ogg_ignores_text_after_the_last_page() -> anyhow::Result<()> {
        let bytes = include_bytes!(
            "../../../../examples/assets/kenney-new-platformer-pack/sounds/sfx_jump.ogg"
        );
        let clean = decode_ogg(bytes.to_vec(), &AtomicBool::new(false))?;
        let mut tailed = bytes.to_vec();
        tailed.extend_from_slice(b"<br />\n<b>Warning</b>: text appended by a download<br />\n");

        // Through the backend's decode worker, as an installed sound is.
        let worker = DecodeWorker::start()?;
        worker.enqueue(1, DecodePayload::Ogg(tailed.into()))?;
        wait_for_state(&worker, |state| !state.completions.is_empty());
        let completion = worker.drain_completions().pop().expect("one completion");

        let Ok(DecodeOutcome::Resident(decoded)) = completion.result else {
            panic!("the sound decodes resident");
        };
        assert_eq!(decoded.samples, clean.samples);
        Ok(())
    }

    #[test]
    fn bounded_queue_removes_payloads_and_cancel_does_not_wait_for_active_decode(
    ) -> anyhow::Result<()> {
        let entered = Arc::new((Mutex::new(false), Condvar::new()));
        let release = Arc::new(AtomicBool::new(false));
        let decoder_entered = Arc::clone(&entered);
        let decoder_release = Arc::clone(&release);
        let worker = DecodeWorker::start_with_decoder(Arc::new(move |_payload, cancelled| {
            let (entered, wake) = &*decoder_entered;
            let mut guard = entered.lock().expect("test gate poisoned");
            *guard = true;
            wake.notify_all();
            while !decoder_release.load(Ordering::Acquire) {
                guard = wake
                    .wait_timeout(guard, Duration::from_millis(10))
                    .expect("test gate poisoned")
                    .0;
            }
            if cancelled.load(Ordering::Acquire) {
                anyhow::bail!("cancelled test decode");
            }
            test_pcm()
        }))?;

        let half_budget = MAX_PENDING_DECODE_BYTES / 2;
        worker.enqueue(1, DecodePayload::Ogg(vec![0; half_budget].into()))?;
        {
            let (entered, wake) = &*entered;
            let guard = entered.lock().expect("test gate poisoned");
            let (guard, timeout) = wake
                .wait_timeout_while(guard, Duration::from_secs(2), |entered| !*entered)
                .expect("test gate poisoned");
            assert!(
                *guard && !timeout.timed_out(),
                "decode did not become active"
            );
        }

        worker.enqueue(2, DecodePayload::Ogg(vec![0; half_budget].into()))?;
        let byte_error = worker
            .enqueue(99, DecodePayload::Ogg(vec![0].into()))
            .expect_err("encoded-byte budget must include active and queued payloads");
        assert!(byte_error.to_string().contains("byte budget exceeded"));
        for sound_id in 3..=MAX_PENDING_DECODE_JOBS as u64 {
            worker.enqueue(sound_id, DecodePayload::Ogg(Vec::new().into()))?;
        }
        let job_error = worker
            .enqueue(100, DecodePayload::Ogg(Vec::new().into()))
            .expect_err("job budget must be nonblocking and bounded");
        assert!(job_error.to_string().contains("max in-flight jobs"));

        assert!(worker.cancel(2));
        {
            let state = worker
                .shared
                .0
                .lock()
                .expect("software decode queue poisoned");
            assert_eq!(state.encoded_bytes, half_budget);
            assert_eq!(state.queued.len(), MAX_PENDING_DECODE_JOBS - 2);
            assert_eq!(state.job_high_water, MAX_PENDING_DECODE_JOBS);
            assert_eq!(state.byte_high_water, MAX_PENDING_DECODE_BYTES);
        }
        worker.enqueue(101, DecodePayload::Ogg(vec![0; half_budget].into()))?;
        assert!(worker.cancel(101));
        for sound_id in 3..=MAX_PENDING_DECODE_JOBS as u64 {
            assert!(worker.cancel(sound_id));
        }

        // The decoder deliberately ignores cancellation until this thread opens
        // its gate. Reaching the next line proves cancel did not wait for it.
        assert!(worker.cancel(1));
        {
            let state = worker
                .shared
                .0
                .lock()
                .expect("software decode queue poisoned");
            assert_eq!(state.encoded_bytes, half_budget);
            assert!(state
                .active
                .as_ref()
                .is_some_and(|active| active.cancelled.load(Ordering::Acquire)));
        }
        release.store(true, Ordering::Release);
        entered.1.notify_all();
        wait_for_state(&worker, |state| state.accepted_jobs() == 0);
        assert_eq!(
            worker
                .shared
                .0
                .lock()
                .expect("software decode queue poisoned")
                .actual_starts,
            1
        );
        Ok(())
    }

    #[test]
    fn worker_caps_actual_starts_and_completion_storage_until_drain() -> anyhow::Result<()> {
        let worker = DecodeWorker::start_with_decoder(Arc::new(|_, _| test_pcm()))?;
        for sound_id in 1..=MAX_PENDING_DECODE_JOBS as u64 {
            worker.enqueue(sound_id, DecodePayload::Ogg(vec![0].into()))?;
        }
        wait_for_state(&worker, |state| {
            state.completions.len() == MAX_PENDING_DECODE_JOBS
        });
        {
            let state = worker
                .shared
                .0
                .lock()
                .expect("software decode queue poisoned");
            assert_eq!(state.actual_starts, MAX_PENDING_DECODE_JOBS);
            assert_eq!(state.completion_high_water, MAX_PENDING_DECODE_JOBS);
            assert_eq!(state.accepted_jobs(), MAX_PENDING_DECODE_JOBS);
        }
        assert!(worker
            .enqueue(99, DecodePayload::Ogg(Vec::new().into()))
            .is_err());
        assert_eq!(worker.drain_completions().len(), MAX_PENDING_DECODE_JOBS);
        worker.enqueue(99, DecodePayload::Ogg(Vec::new().into()))?;
        Ok(())
    }

    #[test]
    fn a_completed_fallback_keeps_its_bytes_charged_until_drained() -> anyhow::Result<()> {
        // Every decode falls back to streaming, handing its payload on.
        let worker = DecodeWorker::start_with_decoder(Arc::new(|payload, _| {
            let (DecodePayload::Ogg(bytes) | DecodePayload::Mp3(bytes)) = payload;
            Ok(DecodeOutcome::Streamed {
                bytes,
                codec: StreamCodec::Ogg,
            })
        }))?;
        let large = 9 * 1024 * 1024;
        worker.enqueue(1, DecodePayload::Ogg(vec![0; large].into()))?;
        wait_for_state(&worker, |state| state.completions.len() == 1);
        // Its completion still holds the 9 MiB, so another 9 MiB waits:
        // the backend's install answers `Deferred` when this is false.
        assert!(!worker.has_room(large)?, "the held fallback is charged");
        assert_eq!(worker.load(), (1, large));
        assert_eq!(worker.drain_completions().len(), 1);
        assert!(worker.has_room(large)?, "drained, the bytes are free");

        // A cancelled completion frees its bytes too.
        worker.enqueue(2, DecodePayload::Ogg(vec![0; large].into()))?;
        wait_for_state(&worker, |state| state.completions.len() == 1);
        assert!(worker.cancel(2));
        assert_eq!(worker.load(), (0, 0));
        Ok(())
    }

    #[test]
    fn a_decoder_panic_fails_only_that_sound() -> anyhow::Result<()> {
        // A hostile file can reach a panic inside a decoder. It must fail
        // that one sound, and the worker must go on decoding the next.
        let worker = DecodeWorker::start_with_decoder(Arc::new(|payload, _| match payload {
            DecodePayload::Ogg(bytes) | DecodePayload::Mp3(bytes) if bytes.is_empty() => {
                panic!("decoder bug")
            }
            DecodePayload::Ogg(_) | DecodePayload::Mp3(_) => test_pcm(),
        }))?;
        worker.enqueue(1, DecodePayload::Ogg(Vec::new().into()))?;
        worker.enqueue(2, DecodePayload::Ogg(vec![0].into()))?;
        wait_for_state(&worker, |state| state.completions.len() == 2);

        let completions = worker.drain_completions();
        let failed = completions
            .iter()
            .find(|completion| completion.sound_id == 1);
        let decoded = completions
            .iter()
            .find(|completion| completion.sound_id == 2);
        let error = failed
            .expect("sound 1 completes")
            .result
            .as_ref()
            .unwrap_err();
        assert!(
            error.contains("panicked") && error.contains("decoder bug"),
            "{error}"
        );
        assert!(decoded.expect("sound 2 completes").result.is_ok());
        Ok(())
    }

    #[test]
    fn worker_shutdown_cancels_active_decode_and_joins() -> anyhow::Result<()> {
        let (entered_tx, entered_rx) = std::sync::mpsc::channel();
        let exited = Arc::new(AtomicBool::new(false));
        let decoder_exited = Arc::clone(&exited);
        let worker = DecodeWorker::start_with_decoder(Arc::new(move |_, cancelled| {
            entered_tx.send(())?;
            while !cancelled.load(Ordering::Acquire) {
                std::thread::park_timeout(Duration::from_millis(1));
            }
            decoder_exited.store(true, Ordering::Release);
            anyhow::bail!("cancelled test decode")
        }))?;
        worker.enqueue(1, DecodePayload::Ogg(vec![0; 1024].into()))?;
        // Queue activation precedes the cancellation check and decoder call.
        // Wait for the decoder itself so shutdown exercises an in-flight decode.
        entered_rx.recv_timeout(Duration::from_secs(2))?;

        drop(worker);

        assert!(exited.load(Ordering::Acquire));
        Ok(())
    }
}

#[cfg(test)]
mod resident_budget_regressions {
    use super::reserve_resident_samples;

    fn append_resident_packet(
        samples: &mut Vec<i16>,
        packet: &[i16],
        limit: usize,
    ) -> anyhow::Result<()> {
        reserve_resident_samples(samples, packet.len(), limit)?;
        samples.extend_from_slice(packet);
        Ok(())
    }

    #[test]
    fn ogg_packet_crossing_budget_is_rejected_before_growth() {
        let mut samples = Vec::new();
        append_resident_packet(&mut samples, &[1, 2, 3], 5).unwrap();
        append_resident_packet(&mut samples, &[4, 5], 5).unwrap();
        let capacity = samples.capacity();
        assert!(capacity <= 5);
        let error = append_resident_packet(&mut samples, &[6, 7], 5).unwrap_err();
        assert!(error.to_string().contains("resident sound budget"));
        assert_eq!(samples, [1, 2, 3, 4, 5]);
        assert_eq!(samples.capacity(), capacity);
    }
}
