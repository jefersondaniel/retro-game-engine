//! Direct-call audio API and host-runner backend seam.
//!
//! Game code owns high-level playback through `Audio`, `Sound`, and params.
//! Host runners provide an `AudioBackend`; backend-native handles stay private
//! to the backend and are represented here only by opaque IDs.

use std::collections::HashMap;
use std::fmt;
use std::marker::PhantomData;
use std::ops::Range;
use std::rc::Rc;

use thunderdome::Index;

use crate::resources::{
    with_resources, with_resources_mut, InstalledSound, SoundState, StoreHandle,
};
use crate::{HandleKind, ResourceStatus, Result, StaleHandle};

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

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Sound {
    index: Index,
}

impl Sound {
    pub(crate) fn loading() -> Self {
        with_resources_mut(|stores| stores.insert_loading_sound())
    }

    #[deprecated(note = "use debug_id(); sound identifiers are not stable or persistable")]
    pub fn id(&self) -> u64 {
        self.debug_id()
    }

    pub fn debug_id(self) -> u64 {
        self.index.to_bits()
    }

    pub fn is_ready(&self) -> bool {
        with_resources(|stores| matches!(stores.sound(*self), Some(SoundState::Ready(_))))
    }

    pub fn is_loading(&self) -> bool {
        with_resources(|stores| {
            matches!(
                stores.sound(*self),
                Some(SoundState::Loading | SoundState::Installing(_))
            )
        })
    }

    pub fn error(&self) -> Option<String> {
        with_resources(|stores| match stores.sound(*self) {
            Some(SoundState::Failed(error)) => Some(error.clone()),
            Some(SoundState::Loading | SoundState::Installing(_) | SoundState::Ready(_)) | None => {
                None
            }
        })
    }

    fn backend_id(&self) -> Option<BackendSoundId> {
        with_resources(|stores| match stores.sound(*self) {
            Some(SoundState::Ready(installed)) => Some(installed.backend_id),
            Some(SoundState::Loading | SoundState::Installing(_) | SoundState::Failed(_))
            | None => None,
        })
    }

    pub(crate) fn set_installing(&self, data: SoundData) {
        with_resources_mut(|stores| {
            if let Some(state) = stores.sound_mut(*self) {
                *state = SoundState::Installing(data);
            }
        });
    }

    pub(crate) fn take_installing(&self) -> Option<SoundData> {
        with_resources_mut(|stores| {
            let state = stores.sound_mut(*self)?;
            let SoundState::Installing(data) = &*state else {
                return None;
            };
            let data = data.clone();
            *state = SoundState::Loading;
            Some(data)
        })
    }

    fn set_ready(&self, data: SoundData, backend_id: BackendSoundId) {
        with_resources_mut(|stores| {
            if let Some(state) = stores.sound_mut(*self) {
                *state = SoundState::Ready(InstalledSound { data, backend_id });
            }
        });
    }

    pub(crate) fn set_failed(&self, error: String) {
        with_resources_mut(|stores| {
            if let Some(state) = stores.sound_mut(*self) {
                *state = SoundState::Failed(error);
            }
        });
    }

    pub(crate) fn is_alive(self) -> bool {
        with_resources(|stores| stores.sound(self).is_some())
    }
}

impl fmt::Debug for Sound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sound")
            .field("debug_id", &self.debug_id())
            .finish_non_exhaustive()
    }
}

impl StoreHandle for Sound {
    fn from_index(index: Index) -> Self {
        Self { index }
    }

    fn index(self) -> Index {
        self.index
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundData {
    pub payload: SoundPayload,
}

impl SoundData {
    pub fn encoded(bytes: Vec<u8>, mime: &'static str) -> Result<Self> {
        if bytes.is_empty() {
            anyhow::bail!("encoded sound payload is empty");
        }
        Ok(Self {
            payload: SoundPayload::Encoded { bytes, mime },
        })
    }

    pub fn pcm(pcm: DecodedPcm) -> Self {
        Self {
            payload: SoundPayload::Pcm(pcm),
        }
    }

    #[doc(hidden)]
    pub fn streamed_bytes(bytes: Vec<u8>, mime: &'static str) -> Result<Self> {
        if bytes.is_empty() {
            anyhow::bail!("streamed sound byte source is empty");
        }
        Ok(Self {
            payload: SoundPayload::Streamed {
                source: StreamedAudioSource::Bytes(bytes),
                mime,
            },
        })
    }

    #[doc(hidden)]
    pub fn streamed_url(url: String, mime: &'static str) -> Result<Self> {
        if url.is_empty() {
            anyhow::bail!("streamed sound URL source is empty");
        }
        Ok(Self {
            payload: SoundPayload::Streamed {
                source: StreamedAudioSource::Url(url),
                mime,
            },
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoundPayload {
    Pcm(DecodedPcm),
    Encoded {
        bytes: Vec<u8>,
        mime: &'static str,
    },
    #[doc(hidden)]
    Streamed {
        source: StreamedAudioSource,
        mime: &'static str,
    },
}

#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamedAudioSource {
    Url(String),
    Bytes(Vec<u8>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedPcm {
    pub sample_rate: u32,
    pub channels: u16,
    pub samples: Vec<i16>,
}

impl DecodedPcm {
    pub fn new(sample_rate: u32, channels: u16, samples: Vec<i16>) -> Result<Self> {
        if sample_rate == 0 {
            anyhow::bail!("PCM sample rate must be non-zero");
        }
        if channels == 0 {
            anyhow::bail!("PCM channel count must be non-zero");
        }
        if samples.len() % channels as usize != 0 {
            anyhow::bail!(
                "PCM sample count {} is not divisible by channel count {channels}",
                samples.len()
            );
        }
        Ok(Self {
            sample_rate,
            channels,
            samples,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PlaybackHandle(u64);

impl PlaybackHandle {
    pub fn raw(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AudioGroupId(u64);

impl AudioGroupId {
    pub fn raw(self) -> u64 {
        self.0
    }
}

/// A playback loop region expressed in seconds from the start of a resident sound.
///
/// Loop regions are chosen when `Audio::play` is called. Later
/// `Audio::set_params` calls can adjust live parameters, but cannot add,
/// replace, or clear a loop region for an existing queued or active voice.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoopRegion {
    start_seconds: f32,
    end_seconds: f32,
}

impl LoopRegion {
    /// Builds a loop region from `start..end` seconds.
    ///
    /// Both bounds must be finite, `start` must be non-negative, and `start`
    /// must be less than `end`. Duration-relative checks happen in the backend
    /// when the resident sound's decoded duration is known.
    pub fn seconds(range: Range<f32>) -> Result<Self> {
        if !range.start.is_finite() || !range.end.is_finite() {
            anyhow::bail!("loop region bounds must be finite seconds");
        }
        if range.start < 0.0 {
            anyhow::bail!("loop region start must be non-negative");
        }
        if range.start >= range.end {
            anyhow::bail!("loop region start must be before end");
        }
        Ok(Self {
            start_seconds: range.start,
            end_seconds: range.end,
        })
    }

    /// Returns the loop start in seconds from the beginning of the sound.
    pub fn start_seconds(self) -> f32 {
        self.start_seconds
    }

    /// Returns the loop end in seconds from the beginning of the sound.
    pub fn end_seconds(self) -> f32 {
        self.end_seconds
    }

    /// Returns `end_seconds - start_seconds`.
    pub fn duration_seconds(self) -> f32 {
        self.end_seconds - self.start_seconds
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

    /// Selects a resident intro-to-loop region and implies looping.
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

pub enum BackendInstall {
    Ready(BackendSoundId),
    Pending,
}

pub enum BackendPlay {
    Started(BackendPlaybackId),
    Suppressed,
}

pub trait AudioBackend: 'static {
    fn install_sound(&mut self, sound_id: u64, payload: &SoundPayload) -> Result<BackendInstall>;

    fn poll_installs(&mut self) -> Vec<(u64, std::result::Result<BackendSoundId, String>)> {
        Vec::new()
    }

    fn play(&mut self, sound: BackendSoundId, params: &PlayParams) -> Result<BackendPlay>;

    fn stop(&mut self, _playback: BackendPlaybackId) {}

    fn set_params(&mut self, _playback: BackendPlaybackId, _params: &PlayParams) -> Result<()> {
        Ok(())
    }

    fn drop_sound(&mut self, _sound: BackendSoundId) {}

    fn fill(&mut self, buffer: &mut [i16]) {
        buffer.fill(0);
    }
}

pub struct Audio {
    config: AudioConfig,
    backend: Box<dyn AudioBackend>,
    next_group_id: u64,
    next_playback_id: u64,
    groups: HashMap<AudioGroupId, AudioGroup>,
    playback_instances: HashMap<PlaybackHandle, PlaybackInstance>,
    pending_installs: HashMap<u64, (Sound, SoundData)>,
    _not_send_sync: PhantomData<Rc<()>>,
}

impl Audio {
    pub fn new(config: AudioConfig) -> Result<Self> {
        Self::with_backend(config, Box::new(SilentAudioBackend::default()))
    }

    pub fn with_backend(config: AudioConfig, backend: Box<dyn AudioBackend>) -> Result<Self> {
        Ok(Self {
            config,
            backend,
            next_group_id: 1,
            next_playback_id: 1,
            groups: HashMap::new(),
            playback_instances: HashMap::new(),
            pending_installs: HashMap::new(),
            _not_send_sync: PhantomData,
        })
    }

    pub fn config(&self) -> AudioConfig {
        self.config
    }

    pub fn prepare(&mut self) -> Result<()> {
        for (sound_id, result) in self.backend.poll_installs() {
            if let Some((sound, data)) = self.pending_installs.remove(&sound_id) {
                match result {
                    Ok(backend_id) => sound.set_ready(data, backend_id),
                    Err(error) => sound.set_failed(error),
                }
            }
        }

        let handles = self.playback_instances.keys().copied().collect::<Vec<_>>();
        for handle in handles {
            if let Err(error) = self.start_playback_if_ready(handle) {
                self.remove_finished_playback(handle);
                return Err(error);
            }
            self.remove_finished_playback(handle);
        }
        Ok(())
    }

    pub fn fill(&mut self, buffer: &mut [i16]) {
        self.backend.fill(buffer);
    }

    #[doc(hidden)]
    pub fn install_sound(&mut self, sound: Sound, data: SoundData) -> Result<()> {
        if !sound.is_alive() {
            return Err(StaleHandle {
                kind: HandleKind::Sound,
                id: sound.debug_id(),
            }
            .into());
        }
        match self
            .backend
            .install_sound(sound.debug_id(), &data.payload)?
        {
            BackendInstall::Ready(backend_id) => sound.set_ready(data, backend_id),
            BackendInstall::Pending => {
                self.pending_installs
                    .insert(sound.debug_id(), (sound, data));
            }
        }
        Ok(())
    }

    pub fn create_sound(&mut self, payload: SoundPayload) -> Result<Sound> {
        let sound = Sound::loading();
        self.install_sound(sound, SoundData { payload })?;
        Ok(sound)
    }

    pub fn create_group(&mut self) -> Result<AudioGroupId> {
        let id = AudioGroupId(self.next_group_id);
        self.next_group_id += 1;
        self.groups.insert(id, AudioGroup);
        Ok(id)
    }

    pub fn destroy_group(&mut self, group: AudioGroupId) -> Result<()> {
        if self.groups.remove(&group).is_some() {
            let handles = self
                .playback_instances
                .iter()
                .filter_map(|(handle, playback)| {
                    (playback.params.group == Some(group)).then_some(*handle)
                })
                .collect::<Vec<_>>();
            for handle in handles {
                self.stop(handle);
            }
        }
        Ok(())
    }

    pub fn stop_group(&mut self, group: AudioGroupId) -> Result<()> {
        if !self.groups.contains_key(&group) {
            return Err(StaleHandle {
                kind: HandleKind::AudioGroup,
                id: group.raw(),
            }
            .into());
        }

        let handles = self
            .playback_instances
            .iter()
            .filter_map(|(handle, playback)| {
                (playback.params.group == Some(group)).then_some(*handle)
            })
            .collect::<Vec<_>>();
        for handle in handles {
            self.stop(handle);
        }
        Ok(())
    }

    pub fn play(&mut self, sound: Sound, params: PlayParams) -> Result<PlaybackHandle> {
        if !sound.is_alive() {
            return Err(StaleHandle {
                kind: HandleKind::Sound,
                id: sound.debug_id(),
            }
            .into());
        }
        if let Some(group) = params.group {
            if !self.groups.contains_key(&group) {
                return Err(StaleHandle {
                    kind: HandleKind::AudioGroup,
                    id: group.raw(),
                }
                .into());
            }
        }

        let handle = PlaybackHandle(self.next_playback_id);
        self.next_playback_id += 1;
        self.playback_instances.insert(
            handle,
            PlaybackInstance {
                sound,
                params: effective_play_params(params, params.loop_region),
                captured_loop_region: params.loop_region,
                backend_playback: None,
                finished: false,
            },
        );
        if let Err(error) = self.start_playback_if_ready(handle) {
            self.playback_instances.remove(&handle);
            return Err(error);
        }
        self.remove_finished_playback(handle);
        Ok(handle)
    }

    pub fn sound_status(&self, sound: Sound) -> Result<ResourceStatus> {
        with_resources(|stores| match stores.sound(sound) {
            Some(SoundState::Loading) => Ok(ResourceStatus::Loading),
            Some(SoundState::Installing(_)) => Ok(ResourceStatus::Installing),
            Some(SoundState::Ready(_)) => Ok(ResourceStatus::Ready),
            Some(SoundState::Failed(_)) => Ok(ResourceStatus::Failed),
            None => Err(StaleHandle {
                kind: HandleKind::Sound,
                id: sound.debug_id(),
            }
            .into()),
        })
    }

    pub fn unload_sound(&mut self, sound: Sound) -> Result<()> {
        if let Some(state) = with_resources_mut(|stores| stores.remove_sound(sound)) {
            match state {
                SoundState::Ready(installed) => self.backend.drop_sound(installed.backend_id),
                SoundState::Installing(_) | SoundState::Loading | SoundState::Failed(_) => {
                    self.backend
                        .drop_sound(BackendSoundId::new(sound.debug_id()));
                }
            }
            let handles = self
                .playback_instances
                .iter()
                .filter_map(|(handle, playback)| (playback.sound == sound).then_some(*handle))
                .collect::<Vec<_>>();
            for handle in handles {
                self.stop(handle);
            }
            self.pending_installs.remove(&sound.debug_id());
        }
        Ok(())
    }

    pub fn stop(&mut self, handle: PlaybackHandle) {
        if let Some(playback) = self.playback_instances.remove(&handle) {
            if let Some(backend_playback) = playback.backend_playback {
                self.backend.stop(backend_playback);
            }
        }
    }

    pub fn set_params(&mut self, handle: PlaybackHandle, params: PlayParams) -> Result<()> {
        let Some(playback) = self.playback_instances.get_mut(&handle) else {
            return Ok(());
        };
        playback.params = effective_play_params(params, playback.captured_loop_region);
        if let Some(backend_playback) = playback.backend_playback {
            self.backend
                .set_params(backend_playback, &playback.params)?;
        }
        Ok(())
    }

    fn start_playback_if_ready(&mut self, handle: PlaybackHandle) -> Result<()> {
        let Some(playback) = self.playback_instances.get_mut(&handle) else {
            return Ok(());
        };
        if playback.backend_playback.is_some() || playback.finished {
            return Ok(());
        }

        if let Some(backend_id) = playback.sound.backend_id() {
            match self.backend.play(backend_id, &playback.params) {
                Err(error) => {
                    playback.finished = true;
                    return Err(error);
                }
                Ok(BackendPlay::Started(backend_playback)) => {
                    playback.backend_playback = Some(backend_playback)
                }
                Ok(BackendPlay::Suppressed) => playback.finished = true,
            }
            return Ok(());
        }

        if playback.sound.error().is_some() {
            playback.finished = true;
        }
        Ok(())
    }

    fn remove_finished_playback(&mut self, handle: PlaybackHandle) {
        if self
            .playback_instances
            .get(&handle)
            .is_some_and(|playback| playback.finished)
        {
            self.playback_instances.remove(&handle);
        }
    }
}

impl fmt::Debug for Audio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Audio")
            .field("config", &self.config)
            .field("groups", &self.groups.len())
            .field("playback_instances", &self.playback_instances.len())
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone)]
struct AudioGroup;

#[derive(Debug, Clone)]
struct PlaybackInstance {
    sound: Sound,
    params: PlayParams,
    captured_loop_region: Option<LoopRegion>,
    backend_playback: Option<BackendPlaybackId>,
    finished: bool,
}

fn effective_play_params(
    mut params: PlayParams,
    captured_loop_region: Option<LoopRegion>,
) -> PlayParams {
    let requested_loop_region = params.loop_region;
    params.loop_region = captured_loop_region;
    if captured_loop_region.is_some() {
        params.looping = true;
    } else if requested_loop_region.is_some() {
        params.looping = false;
    }
    params
}

#[derive(Debug, Default)]
struct SilentAudioBackend {
    next_playback_id: u64,
}

impl AudioBackend for SilentAudioBackend {
    fn install_sound(&mut self, sound_id: u64, _payload: &SoundPayload) -> Result<BackendInstall> {
        Ok(BackendInstall::Ready(BackendSoundId::new(sound_id)))
    }

    fn play(&mut self, _sound: BackendSoundId, _params: &PlayParams) -> Result<BackendPlay> {
        self.next_playback_id += 1;
        Ok(BackendPlay::Started(BackendPlaybackId::new(
            self.next_playback_id,
        )))
    }
}
