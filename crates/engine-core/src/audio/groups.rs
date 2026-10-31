//! Audio groups: stop a set of playbacks together and scale their volume.
//!
//! A group's volume multiplies the volume of every playback in it. The facade
//! applies it to the parameters it sends the backend, so backends see one
//! plain volume per voice and need no bus support.

use std::collections::HashMap;

use super::{Audio, AudioGroupId, PlayParams};
use crate::resources::{foreign_handle_error, OwnedId};
use crate::{HandleKind, Result, StaleHandle};

#[derive(Debug, Clone)]
pub(super) struct AudioGroup {
    volume: f32,
}

/// `params` as the backend should play them: volume scaled by the group's.
pub(super) fn group_scaled(
    groups: &HashMap<AudioGroupId, AudioGroup>,
    mut params: PlayParams,
) -> PlayParams {
    if let Some(group) = params.group.and_then(|group| groups.get(&group)) {
        params.volume *= group.volume;
    }
    params
}

impl Audio {
    pub fn create_group(&mut self) -> Result<AudioGroupId> {
        let id = AudioGroupId(OwnedId::new(self.owner.id(), self.next_group_id));
        self.next_group_id += 1;
        self.groups.insert(id, AudioGroup { volume: 1.0 });
        Ok(id)
    }

    pub fn destroy_group(&mut self, group: AudioGroupId) -> Result<()> {
        if group.owner() != self.owner.id() {
            return Ok(());
        }
        if self.groups.remove(&group).is_some() {
            let handles = self.playbacks.handles_for_group(group);
            for handle in handles {
                self.stop(handle);
            }
        }
        Ok(())
    }

    pub fn stop_group(&mut self, group: AudioGroupId) -> Result<()> {
        if group.owner() != self.owner.id() {
            return Err(foreign_handle_error(
                HandleKind::AudioGroup,
                group.raw(),
                "AudioGroupId",
                "Audio",
            ));
        }
        if !self.groups.contains_key(&group) {
            return Err(StaleHandle {
                kind: HandleKind::AudioGroup,
                id: group.raw(),
            }
            .into());
        }

        let handles = self.playbacks.handles_for_group(group);
        for handle in handles {
            self.stop(handle);
        }
        Ok(())
    }

    pub(super) fn validate_playback_group(&self, group: Option<AudioGroupId>) -> Result<()> {
        if let Some(group) = group {
            if group.owner() != self.owner.id() {
                return Err(foreign_handle_error(
                    HandleKind::AudioGroup,
                    group.raw(),
                    "AudioGroupId",
                    "Audio",
                ));
            }
            if !self.groups.contains_key(&group) {
                return Err(StaleHandle {
                    kind: HandleKind::AudioGroup,
                    id: group.raw(),
                }
                .into());
            }
        }
        Ok(())
    }

    /// Sets the volume of every playback in `group`, now and for later
    /// `play` calls: each voice plays at its own volume times the group's.
    /// The default is 1. Use one group for music and one for sound effects to
    /// give players separate volume settings.
    pub fn set_group_volume(&mut self, group: AudioGroupId, volume: f32) -> Result<()> {
        self.validate_playback_group(Some(group))?;
        if let Some(entry) = self.groups.get_mut(&group) {
            entry.volume = volume.max(0.0);
        }
        for handle in self.playbacks.handles_for_group(group) {
            let Some(playback) = self.playbacks.get(handle) else {
                continue;
            };
            if let Some(backend_playback) = playback.state.backend_playback() {
                let params = group_scaled(&self.groups, playback.params);
                self.backend.set_params(backend_playback, &params)?;
            }
        }
        Ok(())
    }

    /// The volume set with `set_group_volume`; 1 by default.
    pub fn group_volume(&self, group: AudioGroupId) -> Result<f32> {
        self.validate_playback_group(Some(group))?;
        Ok(self.groups.get(&group).map_or(1.0, |entry| entry.volume))
    }
}
