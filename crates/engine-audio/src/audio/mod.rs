//! Device-independent software audio coordinator.
//!
//! The backend owns the sounds and the bounded decoder workers, and starts and
//! stops the voices that its mixer (`software_mixer`) mixes. A host takes the
//! mixer to a thread of its own (`SoftwareAudioBackend::split`, `SoundThread`)
//! or drives `AudioBackend::fill` on the game thread, and transports the samples
//! to its own device or frontend; no device handles belong here.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use engine_core::{
    AudioBackend, AudioConfig, BackendInstall, BackendPlay, BackendPlayDeferredReason,
    BackendPlaybackEvent, BackendPlaybackId, BackendResume, BackendSoundId, BackendStartGate,
    DecodedPcm, PlayParams, SoundPayload, StreamedAudioSource,
};

mod cushion;
mod decoder;
mod mix_arithmetic;
mod mix_blocks;
mod mix_frames;
#[cfg(test)]
mod mix_test_support;
mod mixer;
mod pcm_ring;
mod pcm_stream;
mod software_mixer;
mod sound_thread;
mod stream;
mod unheard;

use crate::diagnostics::{StreamDiagnosticsReader, StreamDiagnosticsRecorder};
pub use cushion::Cushion;
use decoder::{DecodeOutcome, DecodePayload, DecodeWorker};
use mixer::{MixFormat, Playback, ResidentSound};
use pcm_stream::{pcm_stream, PcmStreamPlayback, PcmStreamWriter};
use ringbuf::traits::{Consumer, Observer, Producer};
use ringbuf::{HeapCons, HeapProd};
use software_mixer::{mixer, Command, Mixer, Returned, Room, Voice, VoiceKind};
use sound_thread::Home;
pub use sound_thread::{SoftwareMixer, SoundThread};
use stream::worker::{Retirement, MAX_STREAM_WORKERS};
use stream::{StreamCodec, StreamWorkerReaper, StreamedSound};
pub use unheard::UnheardMix;

/// Voices and PCM streams a new mixer has room for. It is given longer lists
/// before there are more.
const FIRST_VOICES: usize = 64;
const FIRST_STREAMS: usize = 4;

/// Resident PCM, bounded streamed MP3/OGG, and game-fed PCM stream mixer for
/// thread-capable std hosts.
///
/// Mixing writes into the caller buffer; the host owns playback transport.
/// The voices are in the mixer, which [`Self::split`] gives to a
/// [`SoundThread`] and which otherwise mixes here, in `AudioBackend::fill`.
pub struct SoftwareAudioBackend {
    diagnostics: StreamDiagnosticsRecorder,
    worker: DecodeWorker,
    stream_worker_reaper: StreamWorkerReaper,
    stream_worker_slots: [bool; MAX_STREAM_WORKERS],
    retiring_stream_workers: [Option<Retirement>; MAX_STREAM_WORKERS],
    sounds: HashMap<BackendSoundId, SoftwareSound>,
    /// The voices that the game may still hold, and their sounds.
    playbacks: HashMap<BackendPlaybackId, BackendSoundId>,
    next_playback_id: u64,
    playback_events: VecDeque<(BackendPlaybackId, BackendPlaybackEvent)>,
    commands: HeapProd<Command>,
    /// Commands that did not fit into the queue, in order.
    waiting_commands: VecDeque<Command>,
    returned: HeapCons<Returned>,
    /// What was given to the mixer and has not come back, and what its lists
    /// hold at most.
    mixed_voices: usize,
    mixed_streams: usize,
    room: (usize, usize),
    /// The mixer, while no thread has it.
    mixer: Option<Mixer>,
    home: Arc<Home>,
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
        let room = (FIRST_VOICES, FIRST_STREAMS);
        let (mixer, commands, returned) = mixer(mix_format, Room::new(room.0, room.1));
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
            commands,
            waiting_commands: VecDeque::new(),
            returned,
            mixed_voices: 0,
            mixed_streams: 0,
            room,
            mixer: Some(mixer),
            home: Arc::default(),
        })
    }

    /// A backend for the game thread and its mixer for a [`SoundThread`].
    ///
    /// Until the thread ends, `AudioBackend::fill` writes silence.
    pub fn split(config: AudioConfig) -> anyhow::Result<(Self, SoftwareMixer)> {
        let mut backend = Self::new(config)?;
        let mixer = backend.mixer.take().expect("a new backend has its mixer");
        let mixer = SoftwareMixer::new(mixer, Arc::clone(&backend.home));
        Ok((backend, mixer))
    }

    /// Read worker decode failures without exposing host audio devices.
    pub fn stream_diagnostics_reader(&self) -> StreamDiagnosticsReader {
        self.diagnostics.reader()
    }

    fn install_pcm(&mut self, sound_id: u64, pcm: DecodedPcm) -> BackendSoundId {
        let backend_id = BackendSoundId::new(sound_id);
        self.sounds.insert(
            backend_id,
            SoftwareSound::Resident(Arc::new(ResidentSound::from_pcm(pcm))),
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

    /// Gives a voice to the mixer. What has to grow for it grows here, so that
    /// neither mixing nor its end allocates.
    fn start_voice(&mut self, id: BackendPlaybackId, sound: BackendSoundId, kind: VoiceKind) {
        self.playbacks.insert(id, sound);
        self.playback_events.reserve(self.playbacks.len());
        self.mixed_voices += 1;
        self.make_room();
        self.send(Command::Start(Box::new(Voice { id, kind })));
    }

    #[cfg(test)]
    fn start_streamed_for_test(
        &mut self,
        id: BackendPlaybackId,
        playback: stream::StreamedPlayback,
    ) {
        self.start_voice(id, BackendSoundId::new(1), VoiceKind::Streamed(playback));
    }

    fn make_room(&mut self) {
        let grown = |needed: usize, room: usize| match needed > room {
            true => needed.max(room * 2),
            false => room,
        };
        let room = (
            grown(self.mixed_voices, self.room.0),
            grown(self.mixed_streams, self.room.1),
        );
        if room != self.room {
            self.room = room;
            self.send(Command::MoveInto(Room::new(room.0, room.1)));
        }
    }

    fn send(&mut self, command: Command) {
        self.waiting_commands.push_back(command);
        self.exchange();
    }

    /// Hands over the commands that fit and takes back what the mixer is done
    /// with. A mixer that no thread has obeys at once.
    fn exchange(&mut self) {
        loop {
            while let Some(command) = self.waiting_commands.pop_front() {
                if let Err(command) = self.commands.try_push(command) {
                    self.waiting_commands.push_front(command);
                    break;
                }
            }
            if let Some(mixer) = &mut self.mixer {
                mixer.obey();
            }
            self.take_returned();
            // One round is enough unless a queue was full.
            if self.mixer.is_none() || self.waiting_commands.is_empty() && self.commands.is_empty()
            {
                return;
            }
        }
    }

    fn take_returned(&mut self) {
        while let Some(returned) = self.returned.try_pop() {
            match returned {
                Returned::Voice(voice) => {
                    self.mixed_voices -= 1;
                    // One that the game stopped is not there any more.
                    if self.playbacks.remove(&voice.id).is_some() {
                        self.playback_events
                            .push_back((voice.id, BackendPlaybackEvent::Finished));
                    }
                    self.retire(*voice);
                }
                Returned::Stream(_) => self.mixed_streams -= 1,
                Returned::Lists(_) => {}
            }
        }
    }

    /// Stops the decoder of a voice that the mixer no longer has.
    fn retire(&mut self, voice: Voice) {
        let VoiceKind::Streamed(playback) = voice.kind else {
            return;
        };
        if let Some((slot, worker)) = playback.begin_retire() {
            self.submit_stream_retirement(Retirement { slot, worker });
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
                let (writer, sound) = pcm_stream(backend_id, *config);
                self.sounds
                    .insert(backend_id, SoftwareSound::PcmStream(writer));
                self.mixed_streams += 1;
                self.make_room();
                self.send(Command::AddStream(Box::new(sound)));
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
        let streamed = match self.sounds.get(&sound) {
            Some(sound) => matches!(sound, SoftwareSound::Streamed(_)),
            None => anyhow::bail!("software audio sound id {} is not installed", sound.raw()),
        };
        let playback_id = BackendPlaybackId::new(self.next_playback_id);
        self.next_playback_id = self.next_playback_id.saturating_add(1);
        let worker_slot = if streamed {
            // Voices that ended give their slots back.
            self.exchange();
            let Some(slot) = self.acquire_stream_worker_slot() else {
                return Ok(BackendPlay::Deferred(BackendPlayDeferredReason::Capacity {
                    resource: "software streamed decoder workers",
                    limit: MAX_STREAM_WORKERS,
                }));
            };
            slot
        } else {
            0
        };
        let kind = match self
            .sounds
            .get(&sound)
            .expect("sound was validated before playback construction")
        {
            SoftwareSound::Resident(resident) => {
                VoiceKind::Resident(Playback::new(resident, *params)?, Arc::clone(resident))
            }
            SoftwareSound::PcmStream(_) => {
                VoiceKind::PcmStream(PcmStreamPlayback::new(sound, *params))
            }
            SoftwareSound::Streamed(streamed) => match streamed.play(*params, worker_slot) {
                Ok(playback) => VoiceKind::Streamed(playback),
                Err(error) => {
                    self.stream_worker_slots[worker_slot] = false;
                    return Err(error.context(format!(
                        "software streamed audio failed to start sound #{} in worker slot {worker_slot}",
                        sound.raw()
                    )));
                }
            },
        };
        self.start_voice(playback_id, sound, kind);
        Ok(BackendPlay::Started(playback_id))
    }

    fn stop(&mut self, playback: BackendPlaybackId) {
        if self.playbacks.remove(&playback).is_some() {
            self.send(Command::Stop(playback));
        }
    }

    fn pause(&mut self, playback: BackendPlaybackId) -> anyhow::Result<()> {
        if self.playbacks.contains_key(&playback) {
            self.send(Command::SetPaused(playback, true));
        }
        Ok(())
    }

    fn resume(
        &mut self,
        playback: BackendPlaybackId,
        _params: &PlayParams,
    ) -> anyhow::Result<BackendResume> {
        if !self.playbacks.contains_key(&playback) {
            return Ok(BackendResume::Finished);
        }
        self.send(Command::SetPaused(playback, false));
        Ok(BackendResume::Resumed)
    }

    fn set_params(
        &mut self,
        playback: BackendPlaybackId,
        params: &PlayParams,
    ) -> anyhow::Result<()> {
        if self.playbacks.contains_key(&playback) {
            self.send(Command::SetParams(playback, *params));
        }
        Ok(())
    }

    fn poll_playback_events(&mut self) -> Vec<(BackendPlaybackId, BackendPlaybackEvent)> {
        self.exchange();
        self.retry_retiring_playbacks();
        self.playback_events.drain(..).collect()
    }

    fn drop_sound(&mut self, sound: BackendSoundId) {
        let playbacks: Vec<_> = self
            .playbacks
            .iter()
            .filter(|(_, played)| **played == sound)
            .map(|(playback, _)| *playback)
            .collect();
        for playback in playbacks {
            self.stop(playback);
        }
        if let Some(SoftwareSound::PcmStream(_)) = self.sounds.remove(&sound) {
            self.send(Command::RemoveStream(sound));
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
        if self.mixer.is_none() {
            self.mixer = self.home.take();
            self.exchange();
        }
        match &mut self.mixer {
            Some(mixer) => mixer.fill(buffer),
            None => buffer.fill(0),
        }
        self.take_returned();
    }
}

enum SoftwareSound {
    /// Shared with the voices that play it.
    Resident(Arc<ResidentSound>),
    Streamed(StreamedSound),
    /// The mixer has the other end.
    PcmStream(PcmStreamWriter),
}

impl Drop for SoftwareAudioBackend {
    fn drop(&mut self) {
        if self.mixer.is_none() {
            self.mixer = self.home.call();
        }
        // The decoders of the voices in the queues and in the mixer.
        self.exchange();
        let Some(mut mixer) = self.mixer.take() else {
            engine_core::log::error!("audio: the sound thread did not end, so its decoders run on");
            return;
        };
        for voice in mixer.take_voices() {
            self.retire(*voice);
        }
        for slot in 0..MAX_STREAM_WORKERS {
            let Some(retirement) = self.retiring_stream_workers[slot].take() else {
                continue;
            };
            if let Err(retirement) = self.stream_worker_reaper.retire_blocking(retirement) {
                self.retiring_stream_workers[slot] = Some(retirement);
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
mod sound_thread_tests;
#[cfg(test)]
mod tests;
