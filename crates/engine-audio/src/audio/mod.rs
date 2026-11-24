//! Device-independent software audio coordinator.
//!
//! The backend owns resident voices and bounded decoder workers. Hosts drive
//! `AudioBackend::fill` on the game thread and transport the returned samples
//! to their own device or frontend; no device handles belong here.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use engine_core::{
    AudioBackend, AudioConfig, BackendInstall, BackendPlay, BackendPlayDeferredReason,
    BackendPlaybackEvent, BackendPlaybackId, BackendResume, BackendSoundId, BackendStartGate,
    DecodedPcm, PlayParams, SoundPayload, StreamedAudioSource,
};

mod decoder;
mod mix_arithmetic;
mod mix_blocks;
mod mix_frames;
#[cfg(test)]
mod mix_test_support;
mod mixer;
mod pcm_ring;
mod pcm_stream;
mod stream;

use crate::diagnostics::{StreamDiagnosticsReader, StreamDiagnosticsRecorder};
use decoder::{DecodeOutcome, DecodePayload, DecodeWorker};
use mixer::{output_sample, MixFormat, Playback, ResidentSound};
use pcm_stream::{PcmStreamPlayback, PcmStreamSound};
use stream::worker::{Retirement, MAX_STREAM_WORKERS};
use stream::{StreamCodec, StreamWorkerReaper, StreamedPlayback, StreamedSound};

/// Resident PCM, bounded streamed MP3/OGG, and game-fed PCM stream mixer for
/// thread-capable std hosts.
///
/// Mixing writes into the caller buffer; the host owns playback transport.
pub struct SoftwareAudioBackend {
    diagnostics: StreamDiagnosticsRecorder,
    worker: DecodeWorker,
    stream_worker_reaper: StreamWorkerReaper,
    stream_worker_slots: [bool; MAX_STREAM_WORKERS],
    retiring_stream_workers: [Option<Retirement>; MAX_STREAM_WORKERS],
    sounds: HashMap<BackendSoundId, SoftwareSound>,
    playbacks: HashMap<BackendPlaybackId, SoftwarePlayback>,
    next_playback_id: u64,
    playback_events: VecDeque<(BackendPlaybackId, BackendPlaybackEvent)>,
    playback_scratch: Vec<BackendPlaybackId>,
    mix_format: MixFormat,
    /// The mix bus: one maximum 250 ms host tick plus rounding headroom;
    /// larger fills use chunks.
    ///
    /// Voices add their contributions to it with saturating `i32` additions,
    /// each contribution clamped to `i32` first, and `output_sample` clamps
    /// the sum to `i16`.
    ///
    /// The bound on this bus: while every single contribution and every
    /// partial sum (after each voice, in mixing order) stays inside `i32`,
    /// each sample is the exact sum, independent of the order of the voices,
    /// and so equal to the earlier `i64` bus. A full-scale sample at gain 1
    /// is at most 2^15 in magnitude, so leaving it takes more than 65,536
    /// full-scale voices at gain 1, or gains of 2^16 and above.
    ///
    /// Beyond the bound a sample is still defined, but it is not the `i64`
    /// bus's: a contribution outside `i32` is clamped before it is added,
    /// and a partial sum that leaves `i32` stops at the limit, so the later
    /// voices add to the clamped value, even where the exact sum would have
    /// come back inside `i32`. A voice of the other sign can then bring the
    /// sample back inside the `i16` range, and the result can depend on the
    /// order the voices were mixed in. The differential tests and
    /// `the_i32_bus_is_exact_inside_its_bound_and_saturates_outside` in
    /// `mixer.rs` test both sides.
    mix_scratch: Vec<i32>,
}

impl SoftwareAudioBackend {
    /// Construct a device-free mixer and its compressed decode workers.
    ///
    /// Sample rates must be in 1..=384000 and channels in 1..=32. Frontends
    /// may impose a narrower channel contract (libretro uses mono/stereo).
    pub fn new(config: AudioConfig) -> anyhow::Result<Self> {
        validate_config(config)?;
        let mix_format = MixFormat {
            sample_rate: config.sample_rate,
            channels: config.channels,
        };
        Ok(Self {
            diagnostics: StreamDiagnosticsRecorder::default(),
            worker: DecodeWorker::start()?,
            stream_worker_reaper: StreamWorkerReaper::start()?,
            stream_worker_slots: [false; MAX_STREAM_WORKERS],
            retiring_stream_workers: std::array::from_fn(|_| None),
            sounds: HashMap::new(),
            playbacks: HashMap::new(),
            next_playback_id: 1,
            playback_events: VecDeque::new(),
            playback_scratch: Vec::new(),
            mix_scratch: vec![
                0;
                (mix_format.sample_rate as usize / 4 + 1)
                    * mix_format.channels as usize
            ],
            mix_format,
        })
    }

    /// Read worker decode failures without exposing host audio devices.
    pub fn stream_diagnostics_reader(&self) -> StreamDiagnosticsReader {
        self.diagnostics.reader()
    }

    fn install_pcm(&mut self, sound_id: u64, pcm: DecodedPcm) -> BackendSoundId {
        let backend_id = BackendSoundId::new(sound_id);
        self.sounds.insert(
            backend_id,
            SoftwareSound::Resident(ResidentSound::from_pcm(pcm)),
        );
        backend_id
    }

    fn install_streamed(
        &mut self,
        sound_id: u64,
        bytes: Arc<[u8]>,
        codec: StreamCodec,
    ) -> BackendSoundId {
        let backend_id = BackendSoundId::new(sound_id);
        self.sounds.insert(
            backend_id,
            SoftwareSound::Streamed(StreamedSound::new(bytes, codec, self.diagnostics.clone())),
        );
        backend_id
    }

    fn drain_worker(&mut self) -> Vec<(u64, Result<BackendSoundId, String>)> {
        let mut installs = Vec::new();
        for completed in self.worker.drain_completions() {
            match completed.result {
                Ok(DecodeOutcome::Resident(pcm)) => {
                    let backend_id = self.install_pcm(completed.sound_id, pcm);
                    installs.push((completed.sound_id, Ok(backend_id)));
                }
                Ok(DecodeOutcome::Streamed { bytes, codec }) => {
                    eprintln!(
                        "software audio: sound #{} decodes past the resident budget; streaming it",
                        completed.sound_id
                    );
                    let backend_id = self.install_streamed(completed.sound_id, bytes, codec);
                    installs.push((completed.sound_id, Ok(backend_id)));
                }
                Err(error) => installs.push((completed.sound_id, Err(error))),
            }
        }
        installs
    }

    fn reserve_playback_scratch(&mut self) {
        let target = self.playbacks.len() + 1;
        if self.playback_scratch.capacity() < target {
            self.playback_scratch.reserve(target);
        }
        let event_target = self
            .playback_events
            .len()
            .saturating_add(self.playbacks.len())
            .saturating_add(1);
        if self.playback_events.capacity() < event_target {
            self.playback_events
                .reserve(event_target.saturating_sub(self.playback_events.len()));
        }
    }

    fn acquire_stream_worker_slot(&mut self) -> Option<usize> {
        self.drain_stream_worker_acknowledgements();
        let slot = self
            .stream_worker_slots
            .iter()
            .position(|occupied| !occupied)?;
        self.stream_worker_slots[slot] = true;
        Some(slot)
    }

    fn drain_stream_worker_acknowledgements(&mut self) {
        for _ in 0..MAX_STREAM_WORKERS {
            let Some(slot) = self.stream_worker_reaper.try_recv_joined_slot() else {
                return;
            };
            debug_assert!(slot < MAX_STREAM_WORKERS);
            debug_assert!(self.stream_worker_slots[slot]);
            debug_assert!(self.retiring_stream_workers[slot].is_none());
            self.stream_worker_slots[slot] = false;
        }
    }

    fn submit_stream_retirement(&mut self, retirement: Retirement) {
        match self.stream_worker_reaper.try_retire(retirement) {
            Ok(()) => {}
            Err(retirement) => {
                let slot = retirement.slot;
                debug_assert!(slot < MAX_STREAM_WORKERS);
                debug_assert!(self.stream_worker_slots[slot]);
                debug_assert!(self.retiring_stream_workers[slot].is_none());
                self.retiring_stream_workers[slot] = Some(retirement);
            }
        }
    }

    fn retire_playback(&mut self, playback: SoftwarePlayback) {
        let retirement = match playback {
            SoftwarePlayback::Resident(_) | SoftwarePlayback::PcmStream(_) => return,
            SoftwarePlayback::Streamed(playback) => playback
                .begin_retire()
                .map(|(slot, worker)| Retirement { slot, worker }),
        };
        if let Some(retirement) = retirement {
            self.submit_stream_retirement(retirement);
        }
    }

    fn retry_retiring_playbacks(&mut self) {
        self.drain_stream_worker_acknowledgements();
        for slot in 0..MAX_STREAM_WORKERS {
            let Some(retirement) = self.retiring_stream_workers[slot].take() else {
                continue;
            };
            if let Err(retirement) = self.stream_worker_reaper.try_retire(retirement) {
                self.retiring_stream_workers[slot] = Some(retirement);
            }
        }
        self.drain_stream_worker_acknowledgements();
    }
}

impl AudioBackend for SoftwareAudioBackend {
    fn playback_start_gate(&self) -> BackendStartGate {
        BackendStartGate::Open
    }

    fn install_sound(
        &mut self,
        sound_id: u64,
        payload: &SoundPayload,
    ) -> anyhow::Result<BackendInstall> {
        match payload {
            SoundPayload::Pcm(pcm) => {
                let backend_id = self.install_pcm(sound_id, pcm.clone());
                Ok(BackendInstall::Ready(backend_id))
            }
            SoundPayload::PcmStream(config) => {
                let backend_id = BackendSoundId::new(sound_id);
                self.sounds.insert(
                    backend_id,
                    SoftwareSound::PcmStream(PcmStreamSound::new(*config)),
                );
                Ok(BackendInstall::Ready(backend_id))
            }
            SoundPayload::Encoded { bytes, mime }
                if matches!(*mime, "audio/ogg" | "audio/mpeg") =>
            {
                // A full queue means later: the facade keeps the payload and
                // offers it again, so nothing is copied or read while it
                // waits.
                if !self.worker.has_room(bytes.len())? {
                    return Ok(BackendInstall::Deferred);
                }
                if *mime == "audio/ogg" {
                    decoder::ogg_vorbis::refuse_leading_multichannel_header(bytes)?;
                }
                let payload = if *mime == "audio/ogg" {
                    DecodePayload::Ogg(Arc::from(bytes.as_slice()))
                } else {
                    DecodePayload::Mp3(Arc::from(bytes.as_slice()))
                };
                self.worker.enqueue(sound_id, payload)?;
                Ok(BackendInstall::Pending)
            }
            SoundPayload::Streamed {
                source: StreamedAudioSource::Bytes(bytes),
                mime,
            } if matches!(*mime, "audio/mpeg" | "audio/ogg") => {
                if *mime == "audio/ogg" {
                    decoder::ogg_vorbis::refuse_leading_multichannel_header(bytes)?;
                }
                let codec = if *mime == "audio/ogg" {
                    StreamCodec::Ogg
                } else {
                    StreamCodec::Mp3
                };
                let backend_id = self.install_streamed(sound_id, bytes.clone(), codec);
                Ok(BackendInstall::Ready(backend_id))
            }
            SoundPayload::Encoded { mime, .. } => {
                anyhow::bail!("software audio does not support encoded payload MIME {mime:?}");
            }
            SoundPayload::Streamed { source, mime } => {
                anyhow::bail!(
                    "software audio does not support streamed payload source {source:?} with MIME {mime:?}"
                );
            }
        }
    }

    fn poll_installs(&mut self) -> Vec<(u64, Result<BackendSoundId, String>)> {
        self.drain_worker()
    }

    fn cancel_sound_install(&mut self, sound_id: u64) {
        self.worker.cancel(sound_id);
    }

    fn play(&mut self, sound: BackendSoundId, params: &PlayParams) -> anyhow::Result<BackendPlay> {
        self.reserve_playback_scratch();
        let Some(sound_data) = self.sounds.get(&sound) else {
            anyhow::bail!("software audio sound id {} is not installed", sound.raw());
        };
        let playback_id = BackendPlaybackId::new(self.next_playback_id);
        self.next_playback_id = self.next_playback_id.saturating_add(1);
        let streamed = matches!(sound_data, SoftwareSound::Streamed(_));
        let playback = if streamed {
            let Some(worker_slot) = self.acquire_stream_worker_slot() else {
                return Ok(BackendPlay::Deferred(BackendPlayDeferredReason::Capacity {
                    resource: "software streamed decoder workers",
                    limit: MAX_STREAM_WORKERS,
                }));
            };
            let SoftwareSound::Streamed(streamed) = self
                .sounds
                .get(&sound)
                .expect("streamed sound was validated before slot acquisition")
            else {
                unreachable!();
            };
            match streamed.play(sound, *params, worker_slot) {
                Ok(playback) => SoftwarePlayback::Streamed(playback),
                Err(error) => {
                    self.stream_worker_slots[worker_slot] = false;
                    return Err(error.context(format!(
                        "software streamed audio failed to start sound #{} in worker slot {worker_slot}",
                        sound.raw()
                    )));
                }
            }
        } else {
            match self
                .sounds
                .get(&sound)
                .expect("sound was validated before playback construction")
            {
                SoftwareSound::Resident(resident) => {
                    SoftwarePlayback::Resident(Playback::new(sound, resident, *params)?)
                }
                SoftwareSound::PcmStream(_) => {
                    SoftwarePlayback::PcmStream(PcmStreamPlayback::new(sound, *params))
                }
                SoftwareSound::Streamed(_) => unreachable!(),
            }
        };
        self.playbacks.insert(playback_id, playback);
        Ok(BackendPlay::Started(playback_id))
    }

    fn stop(&mut self, playback: BackendPlaybackId) {
        if let Some(playback_state) = self.playbacks.remove(&playback) {
            self.retire_playback(playback_state);
        }
    }

    fn pause(&mut self, playback: BackendPlaybackId) -> anyhow::Result<()> {
        if let Some(playback) = self.playbacks.get_mut(&playback) {
            playback.set_paused(true);
        }
        Ok(())
    }

    fn resume(
        &mut self,
        playback: BackendPlaybackId,
        _params: &PlayParams,
    ) -> anyhow::Result<BackendResume> {
        let Some(playback) = self.playbacks.get_mut(&playback) else {
            return Ok(BackendResume::Finished);
        };
        playback.set_paused(false);
        Ok(BackendResume::Resumed)
    }

    fn set_params(
        &mut self,
        playback: BackendPlaybackId,
        params: &PlayParams,
    ) -> anyhow::Result<()> {
        if let Some(playback) = self.playbacks.get_mut(&playback) {
            playback.set_params(*params);
        }
        Ok(())
    }

    fn poll_playback_events(&mut self) -> Vec<(BackendPlaybackId, BackendPlaybackEvent)> {
        self.retry_retiring_playbacks();
        self.playback_events.drain(..).collect()
    }

    fn drop_sound(&mut self, sound: BackendSoundId) {
        self.sounds.remove(&sound);
        self.playback_scratch.clear();
        for (playback_id, playback) in &self.playbacks {
            if playback.sound_id() == sound {
                self.playback_scratch.push(*playback_id);
            }
        }
        while let Some(playback_id) = self.playback_scratch.pop() {
            if let Some(playback) = self.playbacks.remove(&playback_id) {
                self.retire_playback(playback);
            }
        }
    }

    fn push_pcm(&mut self, sound: BackendSoundId, samples: &[i16]) -> anyhow::Result<usize> {
        match self.sounds.get_mut(&sound) {
            Some(SoftwareSound::PcmStream(stream)) => Ok(stream.push(samples)),
            _ => anyhow::bail!(
                "software audio sound id {} is not a PCM stream",
                sound.raw()
            ),
        }
    }

    fn pcm_stream_free_frames(&self, sound: BackendSoundId) -> usize {
        match self.sounds.get(&sound) {
            Some(SoftwareSound::PcmStream(stream)) => stream.free_frames(),
            _ => 0,
        }
    }

    fn fill(&mut self, buffer: &mut [i16]) {
        let channels = self.mix_format.channels as usize;
        // With every voice paused (or none), the mix below would zero the
        // scratch, skip every voice, and clamp zeros: silence, and no voice
        // removed or reported. Only a voice that is not paused can finish or
        // lose its sound.
        if channels == 0 || self.playbacks.values().all(SoftwarePlayback::paused) {
            buffer.fill(0);
            return;
        }

        // Each chunk of `buffer` is written whole by the clamp at its end.

        for chunk in buffer.chunks_mut(self.mix_scratch.len()) {
            let scratch = &mut self.mix_scratch[..chunk.len()];
            scratch.fill(0);
            self.playback_scratch.clear();
            for (playback_id, playback) in self.playbacks.iter_mut() {
                if playback.paused() {
                    continue;
                }
                let Some(sound) = self.sounds.get_mut(&playback.sound_id()) else {
                    self.playback_scratch.push(*playback_id);
                    continue;
                };
                if playback.mix_into(scratch, sound, self.mix_format) {
                    self.playback_scratch.push(*playback_id);
                }
            }

            while let Some(playback_id) = self.playback_scratch.pop() {
                let playback = self
                    .playbacks
                    .remove(&playback_id)
                    .expect("finished software playback must remain present");
                self.playback_events
                    .push_back((playback_id, BackendPlaybackEvent::Finished));
                self.retire_playback(playback);
            }

            for (sample, mixed) in chunk.iter_mut().zip(self.mix_scratch.iter()) {
                *sample = output_sample(*mixed);
            }
        }
    }
}

enum SoftwareSound {
    Resident(ResidentSound),
    Streamed(StreamedSound),
    PcmStream(PcmStreamSound),
}

enum SoftwarePlayback {
    Resident(Playback),
    Streamed(StreamedPlayback),
    PcmStream(PcmStreamPlayback),
}

impl SoftwarePlayback {
    fn sound_id(&self) -> BackendSoundId {
        match self {
            Self::Resident(playback) => playback.sound_id,
            Self::Streamed(playback) => playback.sound_id,
            Self::PcmStream(playback) => playback.sound_id,
        }
    }

    fn paused(&self) -> bool {
        match self {
            Self::Resident(playback) => playback.paused,
            Self::Streamed(playback) => playback.paused,
            Self::PcmStream(playback) => playback.paused,
        }
    }

    fn set_paused(&mut self, paused: bool) {
        match self {
            Self::Resident(playback) => playback.paused = paused,
            Self::Streamed(playback) => playback.paused = paused,
            Self::PcmStream(playback) => playback.paused = paused,
        }
    }

    fn set_params(&mut self, params: PlayParams) {
        match self {
            Self::Resident(playback) => playback.params = params,
            Self::Streamed(playback) => playback.set_params(params),
            Self::PcmStream(playback) => playback.params = params,
        }
    }

    fn mix_into(
        &mut self,
        buffer: &mut [i32],
        sound: &mut SoftwareSound,
        mix_format: MixFormat,
    ) -> bool {
        match (self, sound) {
            (Self::Resident(playback), SoftwareSound::Resident(sound)) => {
                playback.mix_into(buffer, sound, mix_format)
            }
            (Self::Streamed(playback), SoftwareSound::Streamed(_)) => {
                playback.mix_into(buffer, mix_format)
            }
            (Self::PcmStream(playback), SoftwareSound::PcmStream(sound)) => {
                playback.mix_into(buffer, sound, mix_format)
            }
            _ => true,
        }
    }
}

impl Drop for SoftwareAudioBackend {
    fn drop(&mut self) {
        for slot in 0..MAX_STREAM_WORKERS {
            let Some(retirement) = self.retiring_stream_workers[slot].take() else {
                continue;
            };
            if let Err(retirement) = self.stream_worker_reaper.retire_blocking(retirement) {
                self.retiring_stream_workers[slot] = Some(retirement);
            }
        }
        for (_, playback) in self.playbacks.drain() {
            let retirement = match playback {
                SoftwarePlayback::Streamed(playback) => playback
                    .begin_retire()
                    .map(|(slot, worker)| Retirement { slot, worker }),
                SoftwarePlayback::Resident(_) | SoftwarePlayback::PcmStream(_) => None,
            };
            if let Some(retirement) = retirement {
                let slot = retirement.slot;
                if let Err(retirement) = self.stream_worker_reaper.retire_blocking(retirement) {
                    self.retiring_stream_workers[slot] = Some(retirement);
                }
            }
        }
        self.stream_worker_reaper.shutdown();
        self.drain_stream_worker_acknowledgements();
        debug_assert!(
            self.retiring_stream_workers.iter().all(Option::is_none),
            "backend shutdown retained stream workers after reaper closure"
        );
        debug_assert!(
            self.stream_worker_slots.iter().all(|occupied| !occupied),
            "backend shutdown completed without acknowledgements for every stream worker slot"
        );
    }
}

/// Validate before allocating mix storage or starting decoder threads.
fn validate_config(config: AudioConfig) -> anyhow::Result<()> {
    if !(1..=384_000).contains(&config.sample_rate) {
        anyhow::bail!("software audio sample rate must be in 1..=384000");
    }
    if !(1..=32).contains(&config.channels) {
        anyhow::bail!("software audio channel count must be in 1..=32");
    }
    Ok(())
}

#[cfg(test)]
mod mix_output_tests;
#[cfg(test)]
mod tests;
