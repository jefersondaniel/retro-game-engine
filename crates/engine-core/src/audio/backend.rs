//! Host-runner backend seam for framework audio.
//!
//! Game code talks to `Audio`; host runners implement `AudioBackend` to install
//! payloads, start/stop/pause/resume backend-private playbacks, report async
//! install/playback events, and optionally fill software-mixer PCM buffers.

use std::fmt;

use super::{BackendPlaybackId, BackendSoundId, PlayParams, SoundPayload};
use crate::Result;

pub enum BackendInstall {
    Ready(BackendSoundId),
    Pending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendPlay {
    Started(BackendPlaybackId),
    /// The backend can start this voice later if the facade keeps it queued.
    Deferred(BackendPlayDeferredReason),
    Suppressed,
}

/// A temporary backend condition that can be retried for an accepted voice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendPlayDeferredReason {
    /// A bounded backend resource has no available slot yet.
    Capacity {
        resource: &'static str,
        limit: usize,
    },
}

impl fmt::Display for BackendPlayDeferredReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Capacity { resource, limit } => {
                write!(
                    formatter,
                    "all {limit} {resource} are active or shutting down"
                )
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendStartGate {
    Open,
    Suppress,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendResume {
    Resumed,
    Pending,
    Finished,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackendPlaybackEvent {
    ResumeCompleted,
    /// A backend resume request failed asynchronously.
    ///
    /// Backends should emit any platform-specific diagnostic before returning
    /// this event; core uses it to restore the handle to paused/resumable state.
    ResumeFailed(String),
    Finished,
}

pub trait AudioBackend: 'static {
    fn playback_start_gate(&self) -> BackendStartGate;

    /// Whether sound can play yet; `Audio::is_unlocked` reports it. Hosts that
    /// block audio until a user gesture (browsers) return false until then,
    /// and `Audio` keeps looping voices queued meanwhile. Unlike
    /// `playback_start_gate`, this is a plain query with no diagnostics.
    fn is_unlocked(&self) -> bool {
        true
    }

    fn install_sound(&mut self, sound_id: u64, payload: &SoundPayload) -> Result<BackendInstall>;

    fn poll_installs(&mut self) -> Vec<(u64, std::result::Result<BackendSoundId, String>)> {
        Vec::new()
    }

    /// Cancels backend work accepted as [`BackendInstall::Pending`].
    ///
    /// Backends without asynchronous install work may keep the default no-op.
    /// Physically cancelable resources should be released promptly. Work with
    /// no abort mechanism must remain accounted until settlement and discard
    /// its result before install, or report a materialized backend object so
    /// core can retire it exactly once.
    fn cancel_sound_install(&mut self, _sound_id: u64) {}

    /// Attempts to start one backend voice.
    ///
    /// Return [`BackendPlay::Deferred`] only for a temporary condition. The
    /// facade turns it into an actionable error for direct play of a ready
    /// sound, while a voice accepted during loading remains queued for bounded
    /// prepare-time retries.
    fn play(&mut self, sound: BackendSoundId, params: &PlayParams) -> Result<BackendPlay>;

    fn stop(&mut self, _playback: BackendPlaybackId) {}

    fn pause(&mut self, playback: BackendPlaybackId) -> Result<()>;

    fn resume(&mut self, playback: BackendPlaybackId, params: &PlayParams)
        -> Result<BackendResume>;

    /// Applies a complete live parameter update atomically.
    ///
    /// On `Err`, preserve the voice's previous parameters and transport state.
    /// Core commits its parameters (including group membership) only after
    /// success; validate fallible host operations before mutating a live voice.
    fn set_params(&mut self, _playback: BackendPlaybackId, _params: &PlayParams) -> Result<()> {
        Ok(())
    }

    fn poll_playback_events(&mut self) -> Vec<(BackendPlaybackId, BackendPlaybackEvent)> {
        Vec::new()
    }

    fn drop_sound(&mut self, _sound: BackendSoundId) {}

    fn fill(&mut self, buffer: &mut [i16]) {
        buffer.fill(0);
    }
}

#[derive(Debug, Default)]
pub(super) struct SilentAudioBackend {
    next_playback_id: u64,
}

impl AudioBackend for SilentAudioBackend {
    fn playback_start_gate(&self) -> BackendStartGate {
        BackendStartGate::Open
    }

    fn install_sound(&mut self, sound_id: u64, _payload: &SoundPayload) -> Result<BackendInstall> {
        Ok(BackendInstall::Ready(BackendSoundId::new(sound_id)))
    }

    fn play(&mut self, _sound: BackendSoundId, _params: &PlayParams) -> Result<BackendPlay> {
        self.next_playback_id += 1;
        Ok(BackendPlay::Started(BackendPlaybackId::new(
            self.next_playback_id,
        )))
    }

    fn pause(&mut self, _playback: BackendPlaybackId) -> Result<()> {
        Ok(())
    }

    fn resume(
        &mut self,
        _playback: BackendPlaybackId,
        _params: &PlayParams,
    ) -> Result<BackendResume> {
        Ok(BackendResume::Resumed)
    }
}
