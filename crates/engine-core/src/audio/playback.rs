//! Private playback lifecycle storage for the direct-call audio API.
//!
//! The parent `audio` module owns public types and backend dispatch. This module
//! keeps per-`PlaybackHandle` state, queued-start indexes, and reverse backend-id
//! lookup together so `Audio::prepare` work stays proportional to completed
//! installs, start candidates, and backend playback events.

use std::collections::{HashMap, HashSet, VecDeque};

use super::{AudioGroupId, BackendPlaybackId, LoopRegion, PlayParams, PlaybackHandle, Sound};

#[derive(Debug, Default)]
pub(super) struct PlaybackRegistry {
    instances: HashMap<PlaybackHandle, PlaybackInstance>,
    queued_by_sound: HashMap<u64, Vec<PlaybackHandle>>,
    queued_entry_by_handle: HashMap<PlaybackHandle, QueuedPlaybackEntry>,
    queued_waiting_set: HashSet<PlaybackHandle>,
    start_candidates: VecDeque<PlaybackHandle>,
    start_candidate_set: HashSet<PlaybackHandle>,
    backend_playbacks: HashMap<BackendPlaybackId, PlaybackHandle>,
}

impl PlaybackRegistry {
    pub(super) fn len(&self) -> usize {
        self.instances.len()
    }

    pub(super) fn insert(&mut self, handle: PlaybackHandle, playback: PlaybackInstance) {
        self.instances.insert(handle, playback);
    }

    pub(super) fn get(&self, handle: PlaybackHandle) -> Option<&PlaybackInstance> {
        self.instances.get(&handle)
    }

    pub(super) fn get_mut(&mut self, handle: PlaybackHandle) -> Option<&mut PlaybackInstance> {
        self.instances.get_mut(&handle)
    }

    pub(super) fn remove(&mut self, handle: PlaybackHandle) -> Option<PlaybackInstance> {
        self.start_candidate_set.remove(&handle);
        self.remove_waiting_playback(handle);
        let playback = self.instances.remove(&handle)?;
        if let Some(backend_playback) = playback.state.backend_playback() {
            self.backend_playbacks.remove(&backend_playback);
        }
        Some(playback)
    }

    pub(super) fn handles(&self) -> Vec<PlaybackHandle> {
        self.instances.keys().copied().collect()
    }

    pub(super) fn handles_for_group(&self, group: AudioGroupId) -> Vec<PlaybackHandle> {
        self.instances
            .iter()
            .filter_map(|(handle, playback)| {
                (playback.params.group == Some(group)).then_some(*handle)
            })
            .collect()
    }

    pub(super) fn handles_for_sound(&self, sound: Sound) -> Vec<PlaybackHandle> {
        self.instances
            .iter()
            .filter_map(|(handle, playback)| (playback.sound == sound).then_some(*handle))
            .collect()
    }

    pub(super) fn handle_for_backend(
        &self,
        backend_playback: BackendPlaybackId,
    ) -> Option<PlaybackHandle> {
        self.backend_playbacks.get(&backend_playback).copied()
    }

    pub(super) fn insert_backend_playback(
        &mut self,
        backend_playback: BackendPlaybackId,
        handle: PlaybackHandle,
    ) {
        self.backend_playbacks.insert(backend_playback, handle);
    }

    pub(super) fn mark_sound_ready_candidates(&mut self, sound_id: u64) {
        let handles = self.take_waiting_playbacks_for_sound(sound_id);
        for handle in handles {
            if !matches!(
                self.instances.get(&handle).map(|playback| playback.state),
                Some(PlaybackState::Queued { paused: false })
            ) {
                continue;
            }
            self.mark_start_candidate(handle);
        }
    }

    pub(super) fn take_waiting_playbacks_for_sound(
        &mut self,
        sound_id: u64,
    ) -> Vec<PlaybackHandle> {
        let Some(handles) = self.queued_by_sound.remove(&sound_id) else {
            return Vec::new();
        };
        for handle in &handles {
            self.queued_waiting_set.remove(handle);
            self.queued_entry_by_handle.remove(handle);
        }
        handles
    }

    pub(super) fn mark_start_candidate(&mut self, handle: PlaybackHandle) {
        if self.start_candidate_set.insert(handle) {
            self.start_candidates.push_back(handle);
        }
    }

    pub(super) fn pop_start_candidate(&mut self) -> Option<PlaybackHandle> {
        let handle = self.start_candidates.pop_front()?;
        self.start_candidate_set.remove(&handle);
        Some(handle)
    }

    pub(super) fn start_candidate_count(&self) -> usize {
        self.start_candidates.len()
    }

    pub(super) fn queue_waiting_playback(&mut self, handle: PlaybackHandle) {
        let Some(playback) = self.instances.get(&handle) else {
            return;
        };
        if !matches!(playback.state, PlaybackState::Queued { .. }) {
            return;
        }
        let sound_id = playback.sound.debug_id();
        if !self.queued_waiting_set.insert(handle) {
            return;
        }
        let handles = self.queued_by_sound.entry(sound_id).or_default();
        self.queued_entry_by_handle.insert(
            handle,
            QueuedPlaybackEntry {
                sound_id,
                index: handles.len(),
            },
        );
        handles.push(handle);
    }

    fn remove_waiting_playback(&mut self, handle: PlaybackHandle) {
        if !self.queued_waiting_set.remove(&handle) {
            return;
        }
        let Some(entry) = self.queued_entry_by_handle.remove(&handle) else {
            return;
        };
        if let Some(handles) = self.queued_by_sound.get_mut(&entry.sound_id) {
            let swapped = handles.swap_remove(entry.index);
            debug_assert_eq!(swapped, handle);
            if let Some(moved) = handles.get(entry.index).copied() {
                if let Some(moved_entry) = self.queued_entry_by_handle.get_mut(&moved) {
                    moved_entry.index = entry.index;
                }
            }
            if handles.is_empty() {
                self.queued_by_sound.remove(&entry.sound_id);
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct QueuedPlaybackEntry {
    sound_id: u64,
    index: usize,
}

#[derive(Debug, Clone)]
pub(super) struct PlaybackInstance {
    pub(super) sound: Sound,
    pub(super) params: PlayParams,
    pub(super) captured_loop_region: Option<LoopRegion>,
    pub(super) state: PlaybackState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PlaybackState {
    Queued {
        paused: bool,
    },
    Active {
        backend_playback: BackendPlaybackId,
        paused: bool,
    },
    ResumePending {
        backend_playback: BackendPlaybackId,
    },
}

impl PlaybackState {
    pub(super) fn backend_playback(self) -> Option<BackendPlaybackId> {
        match self {
            PlaybackState::Queued { .. } => None,
            PlaybackState::Active {
                backend_playback, ..
            }
            | PlaybackState::ResumePending { backend_playback } => Some(backend_playback),
        }
    }
}

pub(super) fn effective_play_params(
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
