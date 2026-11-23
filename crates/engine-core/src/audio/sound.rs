//! Owner-tagged sound handles and pure Rust sound payload types.
//!
//! `Sound` carries identity only; all readiness and lifecycle access goes
//! through the owning `Audio` facade. Payloads remain backend-neutral so they
//! can cross loader channels while backend-native IDs stay in audio sidecars.

use std::{fmt, sync::Arc};

use crate::resources::{
    foreign_handle_error, OwnedIndex, ResourceOwnerId, SoundState, StoreHandle,
};
use crate::{HandleKind, ResourceStatus, Result, StaleHandle};

use super::{Audio, BackendInstall, BackendSoundId, PcmStreamConfig};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Sound {
    owned: OwnedIndex,
}

impl Sound {
    #[deprecated(note = "use debug_id(); sound identifiers are not stable or persistable")]
    pub fn id(&self) -> u64 {
        self.debug_id()
    }

    pub fn debug_id(self) -> u64 {
        self.owned.index().to_bits()
    }

    pub(crate) fn owner(self) -> ResourceOwnerId {
        self.owned.owner()
    }
}

impl fmt::Debug for Sound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sound")
            .field("owner", &self.owner().debug_fingerprint())
            .field("debug_id", &self.debug_id())
            .finish_non_exhaustive()
    }
}

impl StoreHandle for Sound {
    fn from_owned_index(owned: OwnedIndex) -> Self {
        Self { owned }
    }

    fn owned_index(self) -> OwnedIndex {
        self.owned
    }
}

impl Audio {
    #[doc(hidden)]
    pub fn install_sound(&mut self, sound: Sound, data: SoundData) -> Result<()> {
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
        match &data.payload {
            SoundPayload::Pcm(pcm) => pcm.validate()?,
            SoundPayload::PcmStream(config) => config.validate()?,
            SoundPayload::Encoded { .. } | SoundPayload::Streamed { .. } => {}
        }
        let install = self
            .backend
            .install_sound(sound.debug_id(), &data.payload)?;
        if let Some(deferred) = self.place_install(sound, data, install) {
            self.deferred_installs.push_back(deferred);
        }
        Ok(())
    }

    /// Records what the backend did with an install; gives the sound and its
    /// data back when the backend had no room for it.
    fn place_install(
        &mut self,
        sound: Sound,
        data: SoundData,
        install: BackendInstall,
    ) -> Option<(Sound, SoundData)> {
        match install {
            BackendInstall::Ready(backend_id) => {
                if self.set_sound_ready(sound, data, backend_id) {
                    self.mark_sound_ready_candidates(sound.debug_id());
                }
            }
            BackendInstall::Pending => {
                self.pending_installs
                    .insert(sound.debug_id(), (sound, data));
            }
            BackendInstall::Deferred => return Some((sound, data)),
        }
        None
    }

    /// Offers every deferred install again, oldest first; those the backend
    /// defers again keep waiting, in order. Each is offered once per
    /// `prepare`, so one the backend can't take yet (a large payload) does
    /// not hold back one it can. A sound stays `Loading` while it waits.
    pub(crate) fn retry_deferred_installs(&mut self) {
        for _ in 0..self.deferred_installs.len() {
            let Some((sound, data)) = self.deferred_installs.pop_front() else {
                return;
            };
            match self.backend.install_sound(sound.debug_id(), &data.payload) {
                Ok(install) => {
                    if let Some(deferred) = self.place_install(sound, data, install) {
                        self.deferred_installs.push_back(deferred);
                    }
                }
                Err(error) => self.fail_sound(sound, error.to_string()),
            }
        }
    }

    pub(crate) fn fail_sound(&mut self, sound: Sound, error: String) {
        if sound.owner() != self.owner.id() {
            return;
        }
        self.owner.with_store_mut(|stores| {
            if let Some(state) = stores.sound_mut(sound) {
                *state = SoundState::Failed(error);
            }
        });
        self.pending_installs.remove(&sound.debug_id());
        self.deferred_installs
            .retain(|(deferred, _)| *deferred != sound);
        if let Some(backend_id) = self.backend_sounds.remove(&sound) {
            self.backend.drop_sound(backend_id);
        }
        self.remove_waiting_playbacks_for_sound(sound.debug_id());
    }

    pub fn create_sound(&mut self, payload: SoundPayload) -> Result<Sound> {
        let sound = self
            .owner
            .with_store_mut(|stores| stores.insert_loading_sound());
        if let Err(error) = self.install_sound(sound, SoundData { payload }) {
            self.owner
                .with_store_mut(|stores| stores.remove_sound(sound));
            self.pending_installs.remove(&sound.debug_id());
            self.deferred_installs
                .retain(|(deferred, _)| *deferred != sound);
            return Err(error);
        }
        Ok(sound)
    }

    pub fn sound_status(&self, sound: Sound) -> Result<ResourceStatus> {
        self.validate_sound_owner(sound)?;
        self.owner.with_store(|stores| match stores.sound(sound) {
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

    pub fn sound_error(&self, sound: Sound) -> Result<Option<String>> {
        self.validate_sound_owner(sound)?;
        self.owner.with_store(|stores| match stores.sound(sound) {
            Some(SoundState::Failed(error)) => Ok(Some(error.clone())),
            Some(SoundState::Loading | SoundState::Installing(_) | SoundState::Ready(_)) => {
                Ok(None)
            }
            None => Err(StaleHandle {
                kind: HandleKind::Sound,
                id: sound.debug_id(),
            }
            .into()),
        })
    }

    pub fn unload_sound(&mut self, sound: Sound) -> Result<()> {
        if sound.owner() != self.owner.id() {
            return Ok(());
        }
        if let Some(state) = self
            .owner
            .with_store_mut(|stores| stores.remove_sound(sound))
        {
            if matches!(state, SoundState::Ready(_)) {
                if let Some(backend_id) = self.backend_sounds.remove(&sound) {
                    self.backend.drop_sound(backend_id);
                }
            }
            let handles = self.playbacks.handles_for_sound(sound);
            for handle in handles {
                self.stop(handle);
            }
            if self.pending_installs.remove(&sound.debug_id()).is_some() {
                self.backend.cancel_sound_install(sound.debug_id());
            }
            self.deferred_installs
                .retain(|(deferred, _)| *deferred != sound);
        }
        Ok(())
    }

    pub(super) fn validate_sound_owner(&self, sound: Sound) -> Result<()> {
        if sound.owner() != self.owner.id() {
            return Err(foreign_handle_error(
                HandleKind::Sound,
                sound.debug_id(),
                "Sound",
                "Audio",
            ));
        }
        Ok(())
    }

    pub(super) fn sound_backend_id(&self, sound: Sound) -> Option<BackendSoundId> {
        self.backend_sounds.get(&sound).copied()
    }

    pub(super) fn set_sound_ready(
        &mut self,
        sound: Sound,
        data: SoundData,
        backend_id: BackendSoundId,
    ) -> bool {
        let data = data.without_encoded_bytes();
        let installed = self.owner.with_store_mut(|stores| {
            if let Some(state) = stores.sound_mut(sound) {
                *state = SoundState::Ready(data);
                true
            } else {
                false
            }
        });
        if installed {
            if let Some(previous) = self.backend_sounds.insert(sound, backend_id) {
                self.backend.drop_sound(previous);
            }
        } else {
            self.backend.drop_sound(backend_id);
        }
        installed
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

    /// The data a ready sound keeps: encoded bytes go, since the backend
    /// installed its own decoded or streamed copy and nothing reads them
    /// again; the MIME stays. Other payloads are kept as they are.
    fn without_encoded_bytes(self) -> Self {
        match self.payload {
            SoundPayload::Encoded { mime, .. } => Self {
                payload: SoundPayload::Encoded {
                    bytes: Vec::new(),
                    mime,
                },
            },
            payload => Self { payload },
        }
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
                source: StreamedAudioSource::Bytes(Arc::<[u8]>::from(bytes)),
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
    /// A game-fed stream (`Audio::create_pcm_stream`): the backend keeps a
    /// buffer of this format that `AudioBackend::push_pcm` fills.
    PcmStream(PcmStreamConfig),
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
    Bytes(Arc<[u8]>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedPcm {
    pub sample_rate: u32,
    pub channels: u16,
    pub samples: Vec<i16>,
}

impl DecodedPcm {
    pub fn new(sample_rate: u32, channels: u16, samples: Vec<i16>) -> Result<Self> {
        let pcm = Self {
            sample_rate,
            channels,
            samples,
        };
        pcm.validate()?;
        Ok(pcm)
    }

    fn validate(&self) -> Result<()> {
        let Self {
            sample_rate,
            channels,
            samples,
        } = self;
        if *sample_rate == 0 {
            anyhow::bail!("PCM sample rate must be non-zero");
        }
        if *channels == 0 {
            anyhow::bail!("PCM channel count must be non-zero");
        }
        if samples.len() % *channels as usize != 0 {
            anyhow::bail!(
                "PCM sample count {} is not divisible by channel count {channels}",
                samples.len()
            );
        }
        Ok(())
    }
}
