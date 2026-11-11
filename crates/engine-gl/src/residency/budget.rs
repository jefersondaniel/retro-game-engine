//! Texture budgets for the residency planner: bytes uploaded per frame (ADR
//! 0020) and bytes kept resident (ADR 0030).
//!
//! `TextureUploadBudget` and `TextureResidentBudget` are the planner's policy
//! values; hosts build them each frame from the game's
//! `engine_core::TextureBudget` (ADR 0042), which also owns the defaults.
//! `UploadAllowance` is the private per-frame counter the planner
//! spends in draw order. A texture a frame draws is always granted, spending
//! what is left and counting what it goes over (ADR 0069). A prewarm upload is
//! granted when it fits what is left, or when it is the frame's first upload,
//! so a texture larger than the whole budget still uploads eventually instead
//! of starving forever.
//!
//! Residents stay on the GPU until their bytes exceed the resident budget;
//! then `plan_evictions` deletes the least recently drawn ones until the rest
//! fit. Textures drawn this frame are never evicted, so a frame whose own
//! textures exceed the budget keeps them all.

use super::{push_action, GlPlanError, TextureAction, TextureResidencyScratch};

/// Maximum bytes the residency planner schedules for upload per drawable
/// frame, counted per texture format (an index texel is one byte). Uses that
/// don't fit are deferred to a later frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextureUploadBudget {
    max_bytes_per_frame: Option<u64>,
}

impl TextureUploadBudget {
    pub const DEFAULT_BYTES_PER_FRAME: u64 =
        engine_core::TextureBudget::DEFAULT_UPLOAD_BYTES_PER_FRAME;

    pub const fn bytes_per_frame(bytes: u64) -> Self {
        Self {
            max_bytes_per_frame: Some(bytes),
        }
    }

    /// Never defer uploads. Intended for tests and tools, not host frame loops.
    pub const fn unlimited() -> Self {
        Self {
            max_bytes_per_frame: None,
        }
    }

    pub const fn max_bytes_per_frame(self) -> Option<u64> {
        self.max_bytes_per_frame
    }
}

impl Default for TextureUploadBudget {
    fn default() -> Self {
        Self::bytes_per_frame(Self::DEFAULT_BYTES_PER_FRAME)
    }
}

/// Maximum bytes of textures kept resident, counted per texture format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextureResidentBudget {
    max_bytes: Option<u64>,
}

impl TextureResidentBudget {
    pub const DEFAULT_BYTES: u64 = engine_core::TextureBudget::DEFAULT_RESIDENT_BYTES;

    pub const fn bytes(bytes: u64) -> Self {
        Self {
            max_bytes: Some(bytes),
        }
    }

    /// Never evict: textures stay until their source is dropped or the
    /// context is lost. Intended for tests and tools.
    pub const fn unlimited() -> Self {
        Self { max_bytes: None }
    }

    pub const fn max_bytes(self) -> Option<u64> {
        self.max_bytes
    }
}

impl Default for TextureResidentBudget {
    fn default() -> Self {
        Self::bytes(Self::DEFAULT_BYTES)
    }
}

/// Delete least recently drawn residents until the planned residents fit
/// `budget`. Allocation-free once the scratch is warmed.
pub(super) fn plan_evictions(
    budget: TextureResidentBudget,
    scratch: &mut TextureResidencyScratch,
) -> anyhow::Result<()> {
    let Some(max_bytes) = budget.max_bytes() else {
        return Ok(());
    };
    let mut total: u64 = scratch
        .planned_residents
        .values()
        .map(|resident| resident.bytes)
        .sum();
    if total <= max_bytes {
        return Ok(());
    }
    scratch.eviction_candidates.clear();
    scratch
        .eviction_candidates
        .try_reserve(scratch.planned_residents.len())
        .map_err(|_| GlPlanError::capacity("texture eviction candidates"))?;
    for (key, resident) in &scratch.planned_residents {
        if !scratch.live_keys.contains(key) {
            scratch
                .eviction_candidates
                .push((resident.last_used, resident.bytes, *key));
        }
    }
    // Oldest first; among equally old, the largest frees most per upload
    // it may cost later.
    scratch
        .eviction_candidates
        .sort_unstable_by(|a, b| a.0.get().cmp(&b.0.get()).then(b.1.cmp(&a.1)));
    for index in 0..scratch.eviction_candidates.len() {
        if total <= max_bytes {
            break;
        }
        let (_, bytes, key) = scratch.eviction_candidates[index];
        push_action(&mut scratch.actions, TextureAction::DeleteResident { key })?;
        scratch.planned_residents.remove(&key);
        scratch.stats.delete_actions += 1;
        scratch.stats.evicted_count += 1;
        total -= bytes;
    }
    Ok(())
}

/// Whether a frame needs an upload: for a batch it draws, or only for a
/// prewarm request, which can wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum UploadPriority {
    Required,
    Speculative,
}

impl UploadPriority {
    /// That of the batch at `index` in a frame whose prewarm batches start at
    /// `first_prewarm_batch`.
    pub(super) fn of_batch(index: usize, first_prewarm_batch: usize) -> Self {
        if index < first_prewarm_batch {
            Self::Required
        } else {
            Self::Speculative
        }
    }
}

/// Remaining upload allowance for the frame being planned.
#[derive(Debug, Clone, Copy)]
pub(super) struct UploadAllowance {
    remaining_bytes: Option<u64>,
    granted_uploads: u32,
    over_budget_bytes: u64,
}

impl UploadAllowance {
    pub(super) const fn new(budget: TextureUploadBudget) -> Self {
        Self {
            remaining_bytes: budget.max_bytes_per_frame,
            granted_uploads: 0,
            over_budget_bytes: 0,
        }
    }

    /// Grant an upload of `bytes`: always when the frame draws it, else if it
    /// fits what is left or nothing was granted yet.
    pub(super) fn try_grant(&mut self, bytes: u64, priority: UploadPriority) -> bool {
        let Some(remaining) = self.remaining_bytes else {
            self.granted_uploads += 1;
            return true;
        };
        if priority == UploadPriority::Speculative && self.granted_uploads > 0 && bytes > remaining
        {
            return false;
        }
        if priority == UploadPriority::Required {
            self.over_budget_bytes = self
                .over_budget_bytes
                .saturating_add(bytes.saturating_sub(remaining));
        }
        self.remaining_bytes = Some(remaining.saturating_sub(bytes));
        self.granted_uploads += 1;
        true
    }

    /// Bytes drawn textures uploaded beyond the budget this frame.
    pub(super) fn over_budget_bytes(&self) -> u64 {
        self.over_budget_bytes
    }
}
