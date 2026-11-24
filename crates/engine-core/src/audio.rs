//! Direct-call audio API and host-runner backend seam.
//!
//! Game code owns high-level playback through `Audio`, `Sound`, and params.
//! Host runners provide an `AudioBackend`; backend-native handles stay private
//! to the backend and are represented here only by opaque IDs.

use std::collections::{HashMap, VecDeque};
use std::fmt;

use crate::resources::{OwnedId, ResourceOwner, SoundState};
use crate::{HandleKind, Result, StaleHandle};

mod backend;
mod groups;
mod loop_region;
mod pcm_stream;
mod playback;
mod sound;

use backend::SilentAudioBackend;
pub use backend::{
    AudioBackend, BackendInstall, BackendPlay, BackendPlayDeferredReason, BackendPlaybackEvent,
    BackendResume, BackendStartGate,
};
use groups::{group_scaled, AudioGroup};
pub use loop_region::LoopRegion;
pub use pcm_stream::PcmStreamConfig;
use playback::{effective_play_params, PlaybackInstance, PlaybackRegistry, PlaybackState};
pub use sound::{DecodedPcm, Sound, SoundData, SoundPayload, StreamedAudioSource};

/// The software mix's format. On desktop and iOS the sample rate is a
/// request: a default output device that can't play it is opened at the rate
/// it prefers, and the mix runs at that rate instead (ADR 0067). Android and
/// libretro mix at the requested rate, and the browser chooses its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioConfig {
    pub sample_rate: u32,
    pub channels: u16,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000,
            channels: 2,
        }
    }
}

impl AudioConfig {
    fn validate(self) -> Result<()> {
        if self.sample_rate == 0 {
            anyhow::bail!("audio sample rate must be non-zero");
        }
        if self.channels == 0 {
            anyhow::bail!("audio channel count must be non-zero");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PlaybackHandle(OwnedId);

impl PlaybackHandle {
    pub fn raw(self) -> u64 {
        self.0.id()
    }

    fn owner(self) -> crate::resources::ResourceOwnerId {
        self.0.owner()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AudioGroupId(OwnedId);

impl AudioGroupId {
    pub fn raw(self) -> u64 {
        self.0.id()
    }

    fn owner(self) -> crate::resources::ResourceOwnerId {
        self.0.owner()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayParams {
    pub volume: f32,
    pub pan: f32,
    pub pitch: f32,
    pub looping: bool,
    pub loop_region: Option<LoopRegion>,
    pub group: Option<AudioGroupId>,
}

impl Default for PlayParams {
    fn default() -> Self {
        Self {
            volume: 1.0,
            pan: 0.0,
            pitch: 1.0,
            looping: false,
            loop_region: None,
            group: None,
        }
    }
}

impl PlayParams {
    pub fn volume(mut self, volume: f32) -> Self {
        self.volume = volume;
        self
    }

    pub fn pan(mut self, pan: f32) -> Self {
        self.pan = pan;
        self
    }

    pub fn pitch(mut self, pitch: f32) -> Self {
        self.pitch = pitch;
        self
    }

    pub fn group(mut self, group: AudioGroupId) -> Self {
        self.group = Some(group);
        self
    }

    /// Loops the whole sound and clears any previously selected loop region.
    pub fn looped(mut self) -> Self {
        self.looping = true;
        self.loop_region = None;
        self
    }

    /// Plays an intro, then loops `region` until stopped; implies looping.
    /// Works on resident and streamed sounds.
    ///
    /// The region is captured only by `Audio::play`. Calling
    /// `Audio::set_params(handle, params.loop_region(...))` on an existing
    /// voice cannot add or replace the region; use this builder in the original
    /// `play` call.
    pub fn loop_region(mut self, region: LoopRegion) -> Self {
        self.looping = true;
        self.loop_region = Some(region);
        self
    }

    /// Plays the sound once and clears any previously selected loop region.
    pub fn one_shot(mut self) -> Self {
        self.looping = false;
        self.loop_region = None;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BackendSoundId(u64);

impl BackendSoundId {
    pub fn new(id: u64) -> Self {
        Self(id)
    }

    pub fn raw(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BackendPlaybackId(u64);

impl BackendPlaybackId {
    pub fn new(id: u64) -> Self {
        Self(id)
    }

    pub fn raw(self) -> u64 {
        self.0
    }
}

/// The lifecycle of one playback (`Audio::playback_status`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlaybackStatus {
    /// Accepted while its sound is still loading; starts when it is ready.
    Queued,
    /// Producing sound, or resuming.
    Playing,
    /// Paused with its position kept; `resume` continues it.
    Paused,
    /// Finished, stopped, failed, or never started. The handle is dead: a
    /// later `play` returns a new one.
    Stopped,
}

impl PlaybackStatus {
    /// Queued, playing, or paused: the voice still holds its place.
    pub const fn is_alive(self) -> bool {
        !matches!(self, Self::Stopped)
    }
}

pub struct Audio {
    owner: ResourceOwner,
    config: AudioConfig,
    backend: Box<dyn AudioBackend>,
    next_group_id: u64,
    next_playback_id: u64,
    groups: HashMap<AudioGroupId, AudioGroup>,
    playbacks: PlaybackRegistry,
    /// Looping voices and PCM streams requested while the host blocked sound;
    /// they start once it unlocks (`Audio::is_unlocked`).
    awaiting_unlock: Vec<PlaybackHandle>,
    pending_installs: HashMap<u64, (Sound, SoundData)>,
    /// Installs the backend had no room for yet, oldest first, offered again
    /// each `prepare` (`BackendInstall::Deferred`).
    deferred_installs: VecDeque<(Sound, SoundData)>,
    backend_sounds: HashMap<Sound, BackendSoundId>,
}

pub(crate) const MAX_START_ATTEMPTS_PER_PREPARE: usize = 64;

#[derive(Clone, Copy)]
enum DeferredStartPolicy {
    ReturnError,
    KeepQueued,
}

impl Audio {
    pub(crate) fn from_owner(owner: ResourceOwner, config: AudioConfig) -> Result<Self> {
        Self::from_owner_with_backend(owner, config, Box::new(SilentAudioBackend::default()))
    }

    pub(crate) fn from_owner_with_backend(
        owner: ResourceOwner,
        config: AudioConfig,
        backend: Box<dyn AudioBackend>,
    ) -> Result<Self> {
        config.validate()?;
        Ok(Self {
            owner,
            config,
            backend,
            next_group_id: 1,
            next_playback_id: 1,
            groups: HashMap::new(),
            playbacks: PlaybackRegistry::default(),
            awaiting_unlock: Vec::new(),
            pending_installs: HashMap::new(),
            deferred_installs: VecDeque::new(),
            backend_sounds: HashMap::new(),
        })
    }

    pub(crate) fn owner(&self) -> &ResourceOwner {
        &self.owner
    }

    pub fn config(&self) -> AudioConfig {
        self.config
    }

    pub fn prepare(&mut self) -> Result<()> {
        self.process_playback_events();

        for (sound_id, result) in self.backend.poll_installs() {
            if let Some((sound, data)) = self.pending_installs.remove(&sound_id) {
                match result {
                    Ok(backend_id) => {
                        if self.set_sound_ready(sound, data, backend_id) {
                            self.mark_sound_ready_candidates(sound_id);
                        }
                    }
                    Err(error) => {
                        self.fail_sound(sound, error);
                    }
                }
            } else if let Ok(backend_id) = result {
                // The sound was unloaded while its asynchronous installation
                // was pending. Retire the backend object as soon as it arrives.
                self.backend.drop_sound(backend_id);
            }
        }
        // Completions polled above gave their places back.
        self.retry_deferred_installs();

        if !self.awaiting_unlock.is_empty() && self.backend.is_unlocked() {
            for handle in std::mem::take(&mut self.awaiting_unlock) {
                self.playbacks.mark_start_candidate(handle);
            }
        }
        self.process_start_candidates()?;
        Ok(())
    }

    pub fn fill(&mut self, buffer: &mut [i16]) {
        self.backend.fill(buffer);
    }

    /// Whether the host lets sound play yet. Browsers block audio until the
    /// player's first click, tap, or key press; every other host is always
    /// unlocked. While locked, `play` keeps looping voices (music) queued and
    /// starts them on unlock, and drops one-shot voices, since a sound effect
    /// that plays late would be wrong. Games decide whether to prompt.
    pub fn is_unlocked(&self) -> bool {
        self.backend.is_unlocked()
    }

    /// Stops every playback, queued, playing, or paused. Groups keep their
    /// volume.
    pub fn stop_all(&mut self) {
        self.awaiting_unlock.clear();
        for handle in self.playbacks.handles() {
            self.stop(handle);
        }
    }

    pub fn play(&mut self, sound: Sound, params: PlayParams) -> Result<PlaybackHandle> {
        self.validate_sound_owner(sound)?;
        if self
            .owner
            .with_store(|stores| stores.sound(sound).is_none())
        {
            return Err(StaleHandle {
                kind: HandleKind::Sound,
                id: sound.debug_id(),
            }
            .into());
        }
        self.validate_playback_group(params.group)?;
        let pcm_stream = self.pcm_stream_config(sound).is_some();
        if pcm_stream {
            if params.loop_region.is_some() {
                anyhow::bail!("a PCM stream has no end, so it cannot take a loop region");
            }
            if !self.playbacks.handles_for_sound(sound).is_empty() {
                anyhow::bail!("a PCM stream plays one voice at a time; stop its voice first");
            }
        }

        let handle = PlaybackHandle(OwnedId::new(self.owner.id(), self.next_playback_id));
        self.next_playback_id += 1;

        let locked = matches!(
            self.backend.playback_start_gate(),
            BackendStartGate::Suppress
        );
        // Long-lived voices wait for the unlock; one-shots would play late.
        if locked && !params.looping && !pcm_stream {
            return Ok(handle);
        }

        self.playbacks.insert(
            handle,
            PlaybackInstance {
                sound,
                params: effective_play_params(params, params.loop_region),
                captured_loop_region: params.loop_region,
                state: PlaybackState::Queued { paused: false },
            },
        );
        if locked {
            self.awaiting_unlock.push(handle);
            return Ok(handle);
        }
        if let Err(error) = self.try_start_candidate(handle, DeferredStartPolicy::ReturnError) {
            self.remove_playback(handle, false);
            return Err(error);
        }
        Ok(handle)
    }

    pub fn stop(&mut self, handle: PlaybackHandle) {
        if handle.owner() != self.owner.id() {
            return;
        }
        self.remove_playback(handle, true);
    }

    /// Where a playback is in its life, as of the last `prepare` (which the
    /// host runs before every frame). A non-looping voice becomes
    /// [`PlaybackStatus::Stopped`] on every backend once it has played to
    /// its end; so does a stopped, failed, or suppressed voice, and a handle
    /// from another `Audio`. Use it to sequence music, keep a sound from
    /// interrupting itself, or reuse a limited set of voices.
    pub fn playback_status(&self, handle: PlaybackHandle) -> PlaybackStatus {
        if handle.owner() != self.owner.id() {
            return PlaybackStatus::Stopped;
        }
        match self.playbacks.get(handle).map(|playback| playback.state) {
            None => PlaybackStatus::Stopped,
            Some(PlaybackState::Queued { paused: true })
            | Some(PlaybackState::Active { paused: true, .. }) => PlaybackStatus::Paused,
            Some(PlaybackState::Queued { paused: false }) => PlaybackStatus::Queued,
            Some(PlaybackState::Active { paused: false, .. })
            | Some(PlaybackState::ResumePending { .. }) => PlaybackStatus::Playing,
        }
    }

    pub fn set_params(&mut self, handle: PlaybackHandle, params: PlayParams) -> Result<()> {
        if handle.owner() != self.owner.id() || self.playbacks.get(handle).is_none() {
            return Ok(());
        }
        self.validate_playback_group(params.group)?;
        let Some(playback) = self.playbacks.get_mut(handle) else {
            return Ok(());
        };
        let effective = effective_play_params(params, playback.captured_loop_region);
        if let Some(backend_playback) = playback.state.backend_playback() {
            self.backend
                .set_params(backend_playback, &group_scaled(&self.groups, effective))?;
        }
        playback.params = effective;
        Ok(())
    }

    /// Pauses a playback handle without destroying its playback position.
    ///
    /// Missing, stopped, failed, or host-suppressed handles are accepted no-ops.
    /// Pausing a queued playback gates backend start until `resume` is called.
    /// This is a runtime control, not a guaranteed initial-paused constructor:
    /// `play(); pause();` can briefly start an already-ready sound.
    pub fn pause(&mut self, handle: PlaybackHandle) -> Result<()> {
        if handle.owner() != self.owner.id() {
            return Ok(());
        }
        let Some(playback) = self.playbacks.get_mut(handle) else {
            return Ok(());
        };
        match playback.state {
            PlaybackState::Queued { ref mut paused } => {
                *paused = true;
            }
            PlaybackState::Active {
                backend_playback,
                paused: false,
            }
            | PlaybackState::ResumePending { backend_playback } => {
                self.backend.pause(backend_playback)?;
                playback.state = PlaybackState::Active {
                    backend_playback,
                    paused: true,
                };
            }
            PlaybackState::Active { paused: true, .. } => {}
        }
        Ok(())
    }

    /// Resumes a paused playback handle from its preserved playback position.
    ///
    /// Missing, stopped, failed, or host-suppressed handles are accepted no-ops.
    /// Resuming a queued playback allows it to start once the sound is ready;
    /// resuming after `stop` does not resurrect the stopped voice.
    /// For streamed wasm media, `Ok(())` means the browser resume request was
    /// accepted; audible playback can still resolve asynchronously.
    pub fn resume(&mut self, handle: PlaybackHandle) -> Result<()> {
        if handle.owner() != self.owner.id() {
            return Ok(());
        }
        let Some(playback) = self.playbacks.get_mut(handle) else {
            return Ok(());
        };

        let mut remove_after_resume = false;
        match playback.state {
            PlaybackState::Queued { ref mut paused } => {
                *paused = false;
            }
            PlaybackState::Active {
                backend_playback,
                paused: true,
            } => match self.backend.resume(
                backend_playback,
                &group_scaled(&self.groups, playback.params),
            )? {
                BackendResume::Resumed => {
                    playback.state = PlaybackState::Active {
                        backend_playback,
                        paused: false,
                    };
                }
                BackendResume::Pending => {
                    playback.state = PlaybackState::ResumePending { backend_playback };
                }
                BackendResume::Finished => {
                    remove_after_resume = true;
                }
            },
            PlaybackState::Active { paused: false, .. } | PlaybackState::ResumePending { .. } => {
                return Ok(())
            }
        }
        if remove_after_resume {
            self.remove_playback(handle, false);
            return Ok(());
        }

        self.try_start_candidate(handle, DeferredStartPolicy::KeepQueued)
            .inspect_err(|_| {
                self.remove_playback(handle, false);
            })
    }

    fn process_playback_events(&mut self) {
        for (backend_playback, event) in self.backend.poll_playback_events() {
            let Some(handle) = self.playbacks.handle_for_backend(backend_playback) else {
                continue;
            };
            match event {
                BackendPlaybackEvent::ResumeCompleted => {
                    if let Some(playback) = self.playbacks.get_mut(handle) {
                        if matches!(playback.state, PlaybackState::ResumePending { backend_playback: id } if id == backend_playback)
                        {
                            playback.state = PlaybackState::Active {
                                backend_playback,
                                paused: false,
                            };
                        }
                    }
                }
                BackendPlaybackEvent::ResumeFailed(_error) => {
                    if let Some(playback) = self.playbacks.get_mut(handle) {
                        if matches!(playback.state, PlaybackState::ResumePending { backend_playback: id } if id == backend_playback)
                        {
                            playback.state = PlaybackState::Active {
                                backend_playback,
                                paused: true,
                            };
                        }
                    }
                }
                BackendPlaybackEvent::Finished => {
                    self.remove_playback(handle, false);
                }
            }
        }
    }

    fn mark_sound_ready_candidates(&mut self, sound_id: u64) {
        self.playbacks.mark_sound_ready_candidates(sound_id);
    }

    fn process_start_candidates(&mut self) -> Result<()> {
        let attempts = self
            .playbacks
            .start_candidate_count()
            .min(MAX_START_ATTEMPTS_PER_PREPARE);
        for _ in 0..attempts {
            let Some(handle) = self.playbacks.pop_start_candidate() else {
                break;
            };
            if let Err(error) = self.try_start_candidate(handle, DeferredStartPolicy::KeepQueued) {
                self.remove_playback(handle, false);
                return Err(error);
            }
        }
        Ok(())
    }

    fn remove_waiting_playbacks_for_sound(&mut self, sound_id: u64) {
        let handles = self.playbacks.take_waiting_playbacks_for_sound(sound_id);
        for handle in handles {
            self.remove_playback(handle, false);
        }
    }

    fn try_start_candidate(
        &mut self,
        handle: PlaybackHandle,
        deferred_policy: DeferredStartPolicy,
    ) -> Result<()> {
        let Some(playback) = self.playbacks.get(handle) else {
            return Ok(());
        };
        let PlaybackState::Queued { paused } = playback.state else {
            return Ok(());
        };
        if paused {
            return Ok(());
        }
        let sound = playback.sound;
        let params = group_scaled(&self.groups, playback.params);
        let waits_for_unlock = params.looping || self.pcm_stream_config(sound).is_some();

        if let Some(backend_id) = self.sound_backend_id(sound) {
            match self.backend.play(backend_id, &params) {
                Err(error) => {
                    return Err(error);
                }
                Ok(BackendPlay::Started(backend_playback)) => {
                    if let Some(playback) = self.playbacks.get_mut(handle) {
                        playback.state = PlaybackState::Active {
                            backend_playback,
                            paused: false,
                        };
                    }
                    self.playbacks
                        .insert_backend_playback(backend_playback, handle);
                }
                Ok(BackendPlay::Deferred(reason)) => match deferred_policy {
                    DeferredStartPolicy::ReturnError => {
                        anyhow::bail!(
                            "audio playback cannot start because {reason}; stop an existing playback that uses this resource or wait for one to finish, then call Audio::play again"
                        );
                    }
                    DeferredStartPolicy::KeepQueued => {
                        self.playbacks.mark_start_candidate(handle);
                    }
                },
                Ok(BackendPlay::Suppressed) if waits_for_unlock => {
                    self.awaiting_unlock.push(handle);
                }
                Ok(BackendPlay::Suppressed) => self.remove_playback(handle, false),
            }
            return Ok(());
        }

        if self
            .owner
            .with_store(|stores| matches!(stores.sound(sound), Some(SoundState::Failed(_))))
        {
            self.remove_playback(handle, false);
        } else {
            self.playbacks.queue_waiting_playback(handle);
        }
        Ok(())
    }

    fn remove_playback(&mut self, handle: PlaybackHandle, stop_backend: bool) {
        if let Some(playback) = self.playbacks.remove(handle) {
            if let Some(backend_playback) = playback.state.backend_playback() {
                if stop_backend {
                    self.backend.stop(backend_playback);
                }
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn playback_count(&self) -> usize {
        self.playbacks.len()
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        for (sound_id, _) in self.pending_installs.drain() {
            self.backend.cancel_sound_install(sound_id);
        }
        self.deferred_installs.clear();
        for backend_id in self.backend_sounds.drain().map(|(_, id)| id) {
            self.backend.drop_sound(backend_id);
        }
    }
}

impl fmt::Debug for Audio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Audio")
            .field("config", &self.config)
            .field("groups", &self.groups.len())
            .field("playback_instances", &self.playbacks.len())
            .finish_non_exhaustive()
    }
}
