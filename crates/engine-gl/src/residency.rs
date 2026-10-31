//! Backend-neutral texture residency policy for OpenGL-family hosts.
//!
//! This module plans pure texture lifecycle actions from `BatchFrame` batches. It
//! tracks resident identity, upload revisions, sampler state, drawable-frame
//! grace pruning, the per-frame upload budget (`budget.rs`, ADR 0020), and
//! context-loss cleanup without storing or returning any backend-native
//! GL/WebGL/libretro handles. Host renderers interpret the action plan through
//! their platform APIs, skip draws the plan marks as deferred, and then commit
//! only the side effects that actually succeeded.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use engine_core::TextureFilter;

use crate::batch::Batch;
use crate::capabilities::GlPlanError;
use crate::submission::{DrawOrdinal, DrawableBatch};
use crate::texture::{TextureIdentity, TextureRevision, TextureSize, TextureUploadSource};

mod budget;

pub use budget::TextureUploadBudget;
use budget::UploadAllowance;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DrawableFrameIndex(u64);

impl DrawableFrameIndex {
    pub const fn new(index: u64) -> Self {
        Self(index)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TextureUseOrdinal(u32);

impl TextureUseOrdinal {
    pub const fn new(index: u32) -> Self {
        Self(index)
    }

    pub const fn get(self) -> u32 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UnusedFrameGrace(u32);

impl UnusedFrameGrace {
    pub const fn frames(frames: u32) -> Self {
        Self(frames)
    }

    pub const fn get(self) -> u32 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct TextureUploadBytes(u64);

impl TextureUploadBytes {
    pub const fn new(bytes: u64) -> Self {
        Self(bytes)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppliedTextureActionPrefix(usize);

impl AppliedTextureActionPrefix {
    const fn new(actions: usize) -> Self {
        Self(actions)
    }

    pub const fn none() -> Self {
        Self(0)
    }

    pub const fn get(self) -> usize {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ResidentTextureKey {
    identity: TextureIdentity,
}

impl ResidentTextureKey {
    pub const fn new(identity: TextureIdentity) -> Self {
        Self { identity }
    }

    pub const fn identity(self) -> TextureIdentity {
        self.identity
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SamplerKey {
    filter: TextureFilter,
}

impl SamplerKey {
    pub const fn new(filter: TextureFilter) -> Self {
        Self { filter }
    }

    pub const fn filter(self) -> TextureFilter {
        self.filter
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextureResidencyPolicy {
    unused_grace: UnusedFrameGrace,
    upload_budget: TextureUploadBudget,
}

impl TextureResidencyPolicy {
    pub const fn new(unused_grace: UnusedFrameGrace) -> Self {
        Self {
            unused_grace,
            upload_budget: TextureUploadBudget::bytes_per_frame(
                TextureUploadBudget::DEFAULT_BYTES_PER_FRAME,
            ),
        }
    }

    pub const fn with_upload_budget(mut self, upload_budget: TextureUploadBudget) -> Self {
        self.upload_budget = upload_budget;
        self
    }

    pub const fn unused_grace(self) -> UnusedFrameGrace {
        self.unused_grace
    }

    pub const fn upload_budget(self) -> TextureUploadBudget {
        self.upload_budget
    }
}

impl Default for TextureResidencyPolicy {
    fn default() -> Self {
        Self::new(UnusedFrameGrace::frames(2))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextureUploadReason {
    FirstUse,
    RevisionChanged,
    ResetRebuild,
}

#[derive(Debug, Clone)]
pub enum TextureAction {
    CreateAndUpload {
        key: ResidentTextureKey,
        ordinal: TextureUseOrdinal,
        upload: TextureUploadSource,
        reason: TextureUploadReason,
    },
    UploadExisting {
        key: ResidentTextureKey,
        ordinal: TextureUseOrdinal,
        upload: TextureUploadSource,
        reason: TextureUploadReason,
    },
    SetSampler {
        key: ResidentTextureKey,
        sampler: SamplerKey,
        ordinal: TextureUseOrdinal,
    },
    DeleteResident {
        key: ResidentTextureKey,
    },
    ForgetResident {
        key: ResidentTextureKey,
    },
    ForgetAllResidents,
}

impl TextureAction {
    pub const fn key(&self) -> Option<ResidentTextureKey> {
        match self {
            Self::CreateAndUpload { key, .. }
            | Self::UploadExisting { key, .. }
            | Self::SetSampler { key, .. }
            | Self::DeleteResident { key }
            | Self::ForgetResident { key } => Some(*key),
            Self::ForgetAllResidents => None,
        }
    }

    pub const fn ordinal(&self) -> Option<TextureUseOrdinal> {
        match self {
            Self::CreateAndUpload { ordinal, .. }
            | Self::UploadExisting { ordinal, .. }
            | Self::SetSampler { ordinal, .. } => Some(*ordinal),
            Self::DeleteResident { .. }
            | Self::ForgetResident { .. }
            | Self::ForgetAllResidents => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TextureUploadStats {
    pub planned_uploads: u32,
    pub planned_upload_bytes: TextureUploadBytes,
    pub first_use_uploads: u32,
    pub revision_uploads: u32,
    pub reset_rebuild_uploads: u32,
    /// Textures whose upload did not fit the frame budget; their draws are skipped.
    pub deferred_uploads: u32,
    pub deferred_upload_bytes: TextureUploadBytes,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TextureResidencyStats {
    pub resident_count: u32,
    pub live_count: u32,
    pub expired_count: u32,
    pub delete_actions: u32,
    pub sampler_updates: u32,
    pub uploads: TextureUploadStats,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TextureResidencyScratchCapacities {
    pub uses: usize,
    pub actions: usize,
    pub planned_residents: usize,
    pub live_keys: usize,
    pub expired_keys: usize,
    pub deferred: usize,
}

/// Textures one batch can sample: its texture, plus a palette page for
/// indexed batches (ADR 0030).
const MAX_TEXTURES_PER_BATCH: usize = 2;

impl TextureResidencyScratchCapacities {
    pub const fn for_batches(batches: usize) -> Self {
        let uses = batches.saturating_mul(MAX_TEXTURES_PER_BATCH);
        Self {
            uses,
            actions: uses.saturating_mul(3),
            planned_residents: uses,
            live_keys: uses,
            expired_keys: uses,
            deferred: uses,
        }
    }

    pub const fn for_frame(batches: usize, residents: usize) -> Self {
        let uses = batches.saturating_mul(MAX_TEXTURES_PER_BATCH);
        Self {
            uses,
            actions: uses.saturating_mul(3).saturating_add(residents),
            planned_residents: uses.saturating_add(residents),
            live_keys: uses,
            expired_keys: residents,
            deferred: uses,
        }
    }
}

#[derive(Debug, Default)]
pub struct TextureResidencyScratch {
    uses: Vec<TextureFrameUse>,
    actions: Vec<TextureAction>,
    planned_residents: HashMap<ResidentTextureKey, ResidentTexture>,
    live_keys: HashSet<ResidentTextureKey>,
    expired_keys: Vec<ResidentTextureKey>,
    /// Textures deferred this frame; later uses of them are deferred too.
    deferred_keys: HashSet<ResidentTextureKey>,
    /// Use ordinals whose draws hosts must skip this frame.
    deferred_uses: HashSet<TextureUseOrdinal>,
    pending_frame: Option<DrawableFrameIndex>,
    stats: TextureResidencyStats,
}

impl TextureResidencyScratch {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_capacities(capacities: TextureResidencyScratchCapacities) -> anyhow::Result<Self> {
        let mut scratch = Self::new();
        scratch.reserve(capacities)?;
        Ok(scratch)
    }

    pub fn reserve(&mut self, capacities: TextureResidencyScratchCapacities) -> anyhow::Result<()> {
        reserve_vec(&mut self.uses, capacities.uses, "texture frame uses")?;
        reserve_vec(&mut self.actions, capacities.actions, "texture actions")?;
        reserve_map(
            &mut self.planned_residents,
            capacities.planned_residents,
            "planned texture residents",
        )?;
        reserve_set(
            &mut self.live_keys,
            capacities.live_keys,
            "live texture keys",
        )?;
        reserve_vec(
            &mut self.expired_keys,
            capacities.expired_keys,
            "expired texture keys",
        )?;
        reserve_set(
            &mut self.deferred_keys,
            capacities.deferred,
            "deferred texture keys",
        )?;
        reserve_set(
            &mut self.deferred_uses,
            capacities.deferred,
            "deferred texture uses",
        )?;
        Ok(())
    }

    pub fn clear(&mut self) {
        self.uses.clear();
        self.actions.clear();
        self.planned_residents.clear();
        self.live_keys.clear();
        self.expired_keys.clear();
        self.deferred_keys.clear();
        self.deferred_uses.clear();
        self.pending_frame = None;
        self.stats = TextureResidencyStats::default();
    }

    pub fn release_capacity(&mut self) {
        self.uses = Vec::new();
        self.actions = Vec::new();
        self.planned_residents = HashMap::new();
        self.live_keys = HashSet::new();
        self.expired_keys = Vec::new();
        self.deferred_keys = HashSet::new();
        self.deferred_uses = HashSet::new();
        self.pending_frame = None;
        self.stats = TextureResidencyStats::default();
    }

    pub fn capacities(&self) -> TextureResidencyScratchCapacities {
        TextureResidencyScratchCapacities {
            uses: self.uses.capacity(),
            actions: self.actions.capacity(),
            planned_residents: self.planned_residents.capacity(),
            live_keys: self.live_keys.capacity(),
            expired_keys: self.expired_keys.capacity(),
            deferred: self
                .deferred_keys
                .capacity()
                .min(self.deferred_uses.capacity()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ResidentTexture {
    revision: TextureRevision,
    size: TextureSize,
    sampler: Option<SamplerKey>,
    last_used: DrawableFrameIndex,
}

#[derive(Debug, Clone)]
struct TextureFrameUse {
    key: ResidentTextureKey,
    revision: TextureRevision,
    size: TextureSize,
    upload: TextureUploadSource,
    sampler: SamplerKey,
    ordinal: TextureUseOrdinal,
}

#[derive(Debug, Default)]
pub struct TextureResidency {
    residents: HashMap<ResidentTextureKey, ResidentTexture>,
    reset_rebuild_pending: bool,
    last_committed_frame: Option<DrawableFrameIndex>,
}

impl TextureResidency {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn resident_count(&self) -> usize {
        self.residents.len()
    }

    pub fn contains(&self, key: ResidentTextureKey) -> bool {
        self.residents.contains_key(&key)
    }

    pub fn plan_drawable_batch_frame_into<'a>(
        &self,
        frame: DrawableFrameIndex,
        batches: &[Batch],
        policy: &TextureResidencyPolicy,
        scratch: &'a mut TextureResidencyScratch,
    ) -> anyhow::Result<TextureActionPlan<'a>> {
        scratch.clear();
        if self
            .last_committed_frame
            .is_some_and(|last_frame| frame.get() <= last_frame.get())
        {
            return Err(GlPlanError::InvalidFrameOrder(
                "drawable frames must be strictly increasing after commit",
            )
            .into());
        }
        if let Err(error) = self.plan_drawable_batch_frame_inner(frame, batches, policy, scratch) {
            scratch.clear();
            return Err(error);
        }
        Ok(TextureActionPlan { scratch })
    }

    pub fn plan_submission_drawable_batches_into<'a>(
        &self,
        frame: DrawableFrameIndex,
        batches: &[Batch],
        drawable_batches: &[DrawableBatch],
        policy: &TextureResidencyPolicy,
        scratch: &'a mut TextureResidencyScratch,
    ) -> anyhow::Result<TextureActionPlan<'a>> {
        scratch.clear();
        if self
            .last_committed_frame
            .is_some_and(|last_frame| frame.get() <= last_frame.get())
        {
            return Err(GlPlanError::InvalidFrameOrder(
                "drawable frames must be strictly increasing after commit",
            )
            .into());
        }
        if let Err(error) = self.plan_submission_drawable_batches_inner(
            frame,
            batches,
            drawable_batches,
            policy,
            scratch,
        ) {
            scratch.clear();
            return Err(error);
        }
        Ok(TextureActionPlan { scratch })
    }

    fn plan_drawable_batch_frame_inner(
        &self,
        frame: DrawableFrameIndex,
        batches: &[Batch],
        policy: &TextureResidencyPolicy,
        scratch: &mut TextureResidencyScratch,
    ) -> anyhow::Result<()> {
        scratch.reserve(TextureResidencyScratchCapacities::for_frame(
            batches.len(),
            self.residents.len(),
        ))?;
        scratch.pending_frame = Some(frame);

        clone_residents_into(&self.residents, &mut scratch.planned_residents)?;
        collect_uses(batches, scratch)?;
        plan_usage_actions(
            self.reset_rebuild_pending,
            frame,
            policy.upload_budget(),
            scratch,
        )?;
        plan_prune_actions(frame, *policy, scratch)?;
        finish_stats(&self.residents, scratch);
        Ok(())
    }

    fn plan_submission_drawable_batches_inner(
        &self,
        frame: DrawableFrameIndex,
        batches: &[Batch],
        drawable_batches: &[DrawableBatch],
        policy: &TextureResidencyPolicy,
        scratch: &mut TextureResidencyScratch,
    ) -> anyhow::Result<()> {
        scratch.reserve(TextureResidencyScratchCapacities::for_frame(
            drawable_batches.len(),
            self.residents.len(),
        ))?;
        scratch.pending_frame = Some(frame);

        clone_residents_into(&self.residents, &mut scratch.planned_residents)?;
        collect_submission_uses(batches, drawable_batches, scratch)?;
        plan_usage_actions(
            self.reset_rebuild_pending,
            frame,
            policy.upload_budget(),
            scratch,
        )?;
        plan_prune_actions(frame, *policy, scratch)?;
        finish_stats(&self.residents, scratch);
        Ok(())
    }

    pub fn skip_surface_unavailable(&self, scratch: &mut TextureResidencyScratch) {
        scratch.clear();
    }

    pub fn forget_all_after_context_loss(&mut self, scratch: &mut TextureResidencyScratch) {
        self.residents.clear();
        self.reset_rebuild_pending = true;
        scratch.clear();
    }

    pub fn plan_destroy_with_context_into<'a>(
        &self,
        scratch: &'a mut TextureResidencyScratch,
    ) -> anyhow::Result<TextureActionPlan<'a>> {
        scratch.clear();
        if let Err(error) = scratch.reserve(TextureResidencyScratchCapacities {
            actions: self.residents.len(),
            planned_residents: self.residents.len(),
            expired_keys: self.residents.len(),
            ..TextureResidencyScratchCapacities::default()
        }) {
            scratch.clear();
            return Err(error);
        }
        for key in self.residents.keys().copied() {
            scratch.actions.push(TextureAction::DeleteResident { key });
        }
        scratch.stats.resident_count = self.residents.len() as u32;
        scratch.stats.delete_actions = scratch.actions.len() as u32;
        Ok(TextureActionPlan { scratch })
    }

    pub fn commit_applied_texture_actions(
        &mut self,
        scratch: &TextureResidencyScratch,
        applied_actions: AppliedTextureActionPrefix,
    ) {
        let count = applied_actions.get().min(scratch.actions.len());
        for action in &scratch.actions[..count] {
            self.commit_action(action, scratch.pending_frame);
        }
    }

    pub fn commit_planned_frame(&mut self, scratch: &TextureResidencyScratch) {
        let Some(frame) = scratch.pending_frame else {
            return;
        };
        for use_record in &scratch.uses {
            if let Some(resident) = self.residents.get_mut(&use_record.key) {
                resident.last_used = frame;
            }
        }
        self.last_committed_frame = Some(frame);
        // A paced rebuild keeps reporting `ResetRebuild` until every texture
        // drawn in a frame is resident again.
        if scratch.stats.uploads.reset_rebuild_uploads > 0
            && scratch.stats.uploads.deferred_uploads == 0
        {
            self.reset_rebuild_pending = false;
        }
    }

    pub fn discard_unapplied_texture_actions(&self, scratch: &mut TextureResidencyScratch) {
        scratch.clear();
    }

    fn commit_action(&mut self, action: &TextureAction, frame: Option<DrawableFrameIndex>) {
        match action {
            TextureAction::CreateAndUpload {
                key,
                upload,
                reason: _,
                ..
            }
            | TextureAction::UploadExisting {
                key,
                upload,
                reason: _,
                ..
            } => {
                let last_used = frame.unwrap_or(DrawableFrameIndex::new(0));
                self.residents.insert(
                    *key,
                    ResidentTexture {
                        revision: upload.revision(),
                        size: upload.size(),
                        sampler: self
                            .residents
                            .get(key)
                            .and_then(|resident| resident.sampler),
                        last_used,
                    },
                );
            }
            TextureAction::SetSampler { key, sampler, .. } => {
                if let Some(resident) = self.residents.get_mut(key) {
                    resident.sampler = Some(*sampler);
                }
            }
            TextureAction::DeleteResident { key } | TextureAction::ForgetResident { key } => {
                self.residents.remove(key);
            }
            TextureAction::ForgetAllResidents => {
                self.residents.clear();
                self.reset_rebuild_pending = true;
            }
        }
    }
}

#[derive(Debug)]
pub struct TextureActionPlan<'a> {
    scratch: &'a TextureResidencyScratch,
}

impl TextureActionPlan<'_> {
    pub fn actions(&self) -> &[TextureAction] {
        &self.scratch.actions
    }

    pub fn stats(&self) -> TextureResidencyStats {
        self.scratch.stats
    }

    pub fn applied_prefix(&self, actions: usize) -> AppliedTextureActionPrefix {
        AppliedTextureActionPrefix::new(actions.min(self.scratch.actions.len()))
    }

    pub fn all_actions_applied(&self) -> AppliedTextureActionPrefix {
        AppliedTextureActionPrefix::new(self.scratch.actions.len())
    }

    /// Whether the host must skip this draw because its texture upload was
    /// deferred by the frame budget. Draw ordinals equal texture use ordinals.
    pub fn is_draw_deferred(&self, draw: DrawOrdinal) -> bool {
        self.is_use_deferred(TextureUseOrdinal::new(draw.get()))
    }

    pub fn is_use_deferred(&self, ordinal: TextureUseOrdinal) -> bool {
        self.scratch.deferred_uses.contains(&ordinal)
    }
}

fn collect_uses(batches: &[Batch], scratch: &mut TextureResidencyScratch) -> anyhow::Result<()> {
    scratch
        .uses
        .try_reserve(batches.len() * MAX_TEXTURES_PER_BATCH)
        .map_err(|_| GlPlanError::capacity("texture frame uses"))?;
    for (index, batch) in batches.iter().enumerate() {
        let ordinal = TextureUseOrdinal::new(index as u32);
        collect_one_use(batch, ordinal, scratch);
    }
    Ok(())
}

fn collect_submission_uses(
    batches: &[Batch],
    drawable_batches: &[DrawableBatch],
    scratch: &mut TextureResidencyScratch,
) -> anyhow::Result<()> {
    scratch
        .uses
        .try_reserve(drawable_batches.len() * MAX_TEXTURES_PER_BATCH)
        .map_err(|_| GlPlanError::capacity("texture frame uses"))?;
    for drawable in drawable_batches {
        let batch =
            batches
                .get(drawable.batch_index().get())
                .ok_or(GlPlanError::InvalidSubmission(
                    "drawable batch index outside batch frame",
                ))?;
        collect_one_use(batch, drawable.texture_ordinal(), scratch);
    }
    Ok(())
}

/// Record the textures one draw samples: its texture and, for indexed
/// batches, the palette page. Both share the draw's ordinal, so if either is
/// deferred the draw is skipped.
fn collect_one_use(
    batch: &Batch,
    ordinal: TextureUseOrdinal,
    scratch: &mut TextureResidencyScratch,
) {
    let uploads = std::iter::once((batch.texture.upload_source(), batch.key.filter)).chain(
        batch
            .texture
            .palette_upload_source()
            .map(|upload| (upload, TextureFilter::Nearest)),
    );
    for (upload, filter) in uploads {
        let key = ResidentTextureKey::new(upload.identity());
        scratch.live_keys.insert(key);
        scratch.uses.push(TextureFrameUse {
            key,
            revision: upload.revision(),
            size: upload.size(),
            upload,
            sampler: SamplerKey::new(filter),
            ordinal,
        });
    }
}

fn plan_usage_actions(
    reset_rebuild_pending: bool,
    frame: DrawableFrameIndex,
    upload_budget: TextureUploadBudget,
    scratch: &mut TextureResidencyScratch,
) -> anyhow::Result<()> {
    let mut allowance = UploadAllowance::new(upload_budget);
    for index in 0..scratch.uses.len() {
        let use_record = scratch.uses[index].clone();
        if scratch.deferred_keys.contains(&use_record.key) {
            scratch.deferred_uses.insert(use_record.ordinal);
            continue;
        }
        let resident = scratch.planned_residents.get(&use_record.key).copied();
        let upload_reason = match resident {
            None => Some(if reset_rebuild_pending {
                TextureUploadReason::ResetRebuild
            } else {
                TextureUploadReason::FirstUse
            }),
            Some(resident)
                if resident.revision != use_record.revision || resident.size != use_record.size =>
            {
                Some(TextureUploadReason::RevisionChanged)
            }
            Some(_) => None,
        };

        if let Some(reason) = upload_reason {
            let bytes = use_record.upload.bytes();
            if !allowance.try_grant(bytes) {
                // Keep the old resident (if any) alive: the key stays live, so
                // pruning skips it, and the upload is planned again next frame.
                scratch.deferred_keys.insert(use_record.key);
                scratch.deferred_uses.insert(use_record.ordinal);
                record_deferral(&mut scratch.stats.uploads, bytes);
                continue;
            }
            let action = if resident.is_some() {
                TextureAction::UploadExisting {
                    key: use_record.key,
                    ordinal: use_record.ordinal,
                    upload: use_record.upload.clone(),
                    reason,
                }
            } else {
                TextureAction::CreateAndUpload {
                    key: use_record.key,
                    ordinal: use_record.ordinal,
                    upload: use_record.upload.clone(),
                    reason,
                }
            };
            push_action(&mut scratch.actions, action)?;
            record_upload(&mut scratch.stats.uploads, bytes, reason);
            scratch.planned_residents.insert(
                use_record.key,
                ResidentTexture {
                    revision: use_record.revision,
                    size: use_record.size,
                    sampler: resident.and_then(|resident| resident.sampler),
                    last_used: frame,
                },
            );
        }

        let sampler = scratch
            .planned_residents
            .get(&use_record.key)
            .and_then(|resident| resident.sampler);
        if sampler != Some(use_record.sampler) {
            push_action(
                &mut scratch.actions,
                TextureAction::SetSampler {
                    key: use_record.key,
                    sampler: use_record.sampler,
                    ordinal: use_record.ordinal,
                },
            )?;
            scratch.stats.sampler_updates += 1;
            if let Some(resident) = scratch.planned_residents.get_mut(&use_record.key) {
                resident.sampler = Some(use_record.sampler);
            }
        }
    }
    Ok(())
}

fn plan_prune_actions(
    frame: DrawableFrameIndex,
    policy: TextureResidencyPolicy,
    scratch: &mut TextureResidencyScratch,
) -> anyhow::Result<()> {
    let grace = policy.unused_grace().get() as u64;
    scratch.expired_keys.clear();
    scratch
        .expired_keys
        .try_reserve(scratch.planned_residents.len())
        .map_err(|_| GlPlanError::capacity("expired texture keys"))?;
    for (key, resident) in &scratch.planned_residents {
        if scratch.live_keys.contains(key) {
            continue;
        }
        let unused_frames = frame.get().saturating_sub(resident.last_used.get());
        if unused_frames > grace {
            scratch.expired_keys.push(*key);
        }
    }
    scratch.stats.expired_count = scratch.expired_keys.len() as u32;
    for index in 0..scratch.expired_keys.len() {
        let key = scratch.expired_keys[index];
        push_action(&mut scratch.actions, TextureAction::DeleteResident { key })?;
        scratch.stats.delete_actions += 1;
        scratch.planned_residents.remove(&key);
    }
    Ok(())
}

fn finish_stats(
    residents: &HashMap<ResidentTextureKey, ResidentTexture>,
    scratch: &mut TextureResidencyScratch,
) {
    scratch.stats.resident_count = residents.len() as u32;
    scratch.stats.live_count = scratch.live_keys.len() as u32;
}

fn record_upload(stats: &mut TextureUploadStats, bytes: u64, reason: TextureUploadReason) {
    stats.planned_uploads += 1;
    stats.planned_upload_bytes =
        TextureUploadBytes::new(stats.planned_upload_bytes.get().saturating_add(bytes));
    match reason {
        TextureUploadReason::FirstUse => stats.first_use_uploads += 1,
        TextureUploadReason::RevisionChanged => stats.revision_uploads += 1,
        TextureUploadReason::ResetRebuild => stats.reset_rebuild_uploads += 1,
    }
}

fn record_deferral(stats: &mut TextureUploadStats, bytes: u64) {
    stats.deferred_uploads += 1;
    stats.deferred_upload_bytes =
        TextureUploadBytes::new(stats.deferred_upload_bytes.get().saturating_add(bytes));
}

fn push_action(actions: &mut Vec<TextureAction>, action: TextureAction) -> anyhow::Result<()> {
    actions
        .try_reserve(1)
        .map_err(|_| GlPlanError::capacity("texture actions"))?;
    actions.push(action);
    Ok(())
}

fn clone_residents_into(
    residents: &HashMap<ResidentTextureKey, ResidentTexture>,
    planned: &mut HashMap<ResidentTextureKey, ResidentTexture>,
) -> anyhow::Result<()> {
    planned.clear();
    planned
        .try_reserve(residents.len())
        .map_err(|_| GlPlanError::capacity("planned texture residents"))?;
    planned.extend(residents.iter().map(|(key, resident)| (*key, *resident)));
    Ok(())
}

fn reserve_vec<T>(vec: &mut Vec<T>, desired: usize, what: &'static str) -> anyhow::Result<()> {
    let additional = additional_to_reach(vec.len(), vec.capacity(), desired);
    vec.try_reserve(additional)
        .map_err(|_| GlPlanError::capacity(what))?;
    Ok(())
}

fn reserve_map<K, V>(
    map: &mut HashMap<K, V>,
    desired: usize,
    what: &'static str,
) -> anyhow::Result<()>
where
    K: Eq + Hash,
{
    let additional = additional_to_reach(map.len(), map.capacity(), desired);
    map.try_reserve(additional)
        .map_err(|_| GlPlanError::capacity(what))?;
    Ok(())
}

fn reserve_set<T>(set: &mut HashSet<T>, desired: usize, what: &'static str) -> anyhow::Result<()>
where
    T: Eq + Hash,
{
    let additional = additional_to_reach(set.len(), set.capacity(), desired);
    set.try_reserve(additional)
        .map_err(|_| GlPlanError::capacity(what))?;
    Ok(())
}

fn additional_to_reach(len: usize, capacity: usize, desired: usize) -> usize {
    if capacity >= desired {
        0
    } else {
        desired.saturating_sub(len)
    }
}

#[cfg(test)]
mod budget_tests;
#[cfg(test)]
mod tests;
