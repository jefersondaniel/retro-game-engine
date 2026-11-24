//! Host-runner backend seam for framework audio.
//!
//! Game code talks to `Audio`; host runners implement `AudioBackend` to install
//! payloads, start/stop/pause/resume backend-private playbacks, report async
//! install/playback events, and optionally fill software-mixer PCM buffers.

use std::fmt;

use std::collections::HashMap;

use super::{BackendPlaybackId, BackendSoundId, PcmStreamConfig, PlayParams, SoundPayload};
use crate::Result;

pub enum BackendInstall {
    Ready(BackendSoundId),
    Pending,
    /// The backend has no room for this install now (a bounded decode
    /// queue is full). Nothing was kept; `Audio` offers the payload again on
    /// each later `prepare`, after the backend's completed installs are
    /// polled, offering every waiting sound in the order they came, so a
    /// payload the backend can take is not held back by one it can't yet.
    Deferred,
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

    /// Appends interleaved samples to a stream installed from
    /// [`SoundPayload::PcmStream`] and returns the frames accepted, at most
    /// its free space. `Audio` checks that `samples` holds whole frames.
    fn push_pcm(&mut self, _sound: BackendSoundId, _samples: &[i16]) -> Result<usize> {
        anyhow::bail!("this audio backend does not support PCM streams")
    }

    /// Frames a PCM stream can take now.
    fn pcm_stream_free_frames(&self, _sound: BackendSoundId) -> usize {
        0
    }

    fn fill(&mut self, buffer: &mut [i16]) {
        buffer.fill(0);
    }
}

#[derive(Debug, Default)]
pub(super) struct SilentAudioBackend {
    next_playback_id: u64,
    /// PCM streams discard what they are given, so they never fill up.
    pcm_streams: HashMap<BackendSoundId, PcmStreamConfig>,
}

impl AudioBackend for SilentAudioBackend {
    fn playback_start_gate(&self) -> BackendStartGate {
        BackendStartGate::Open
    }

    fn install_sound(&mut self, sound_id: u64, payload: &SoundPayload) -> Result<BackendInstall> {
        let sound = BackendSoundId::new(sound_id);
        if let SoundPayload::PcmStream(config) = payload {
            self.pcm_streams.insert(sound, *config);
        }
        Ok(BackendInstall::Ready(sound))
    }

    fn drop_sound(&mut self, sound: BackendSoundId) {
        self.pcm_streams.remove(&sound);
    }

    fn push_pcm(&mut self, sound: BackendSoundId, samples: &[i16]) -> Result<usize> {
        let config = self
            .pcm_streams
            .get(&sound)
            .ok_or_else(|| anyhow::anyhow!("sound {} is not a PCM stream", sound.raw()))?;
        Ok((samples.len() / config.channels as usize).min(config.buffer_frames as usize))
    }

    fn pcm_stream_free_frames(&self, sound: BackendSoundId) -> usize {
        self.pcm_streams
            .get(&sound)
            .map_or(0, |config| config.buffer_frames as usize)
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
