//! Backend-neutral texture residency policy for OpenGL-family hosts.
//!
//! This module plans pure texture lifecycle actions from `BatchFrame` batches. It
//! tracks resident identity, upload revisions, sampler state, the resident
//! byte budget with least-recently-drawn eviction (`budget.rs`, ADR 0030), the
//! per-frame upload budget (`budget.rs`, ADR 0020, ADR 0069), region uploads of
//! textures that changed in place (`TextureAction::UploadRegions`, ADR 0045),
//! and
//! context-loss cleanup without storing or returning any backend-native
//! GL/WebGL/libretro handles. Host renderers interpret the action plan through
//! their platform APIs, skip draws the plan marks as deferred, and then commit
//! only the side effects that actually succeeded.
//!
//! What a frame draws always uploads that frame, over the upload budget if it
//! must: a frame may come late, but never without a sprite it draws (ADR
//! 0069). Only prewarm requests, upload-only batches after the drawn ones,
//! wait for what the budget has left, so only their uses are ever deferred.
//!
//! A texture's upload goes before its first use in the frame, carrying the
//! newest revision any use of it wants (ADR 0071). A draw kept from an
//! earlier frame may want an older revision than a later draw does; were the
//! upload placed at the later draw, the frame would sample the texture and
//! then write into it, which tile-based GPUs pay for with a copy of the whole
//! texture. A drawn use makes the whole upload required, prewarm texels
//! included, so none of it waits for a later frame either.
//!
//! Residents live in a dense table of slots (`table.rs`). A frame that needs
//! no action, almost every frame, is planned by `steady.rs` from those slots
//! alone. Any other frame is planned in full below, on a copy of the
//! residents that only a commit makes real.

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hash};

use engine_core::TextureFilter;

use crate::batch::{Batch, BatchFrame};
use crate::capabilities::GlPlanError;
use crate::submission::{DrawOrdinal, DrawableBatch};
use crate::texture::{
    SampledTexture, TextureIdentity, TextureRevision, TextureSize, TextureUploadSource,
};

mod budget;
mod steady;
mod table;

use budget::{plan_evictions, UploadAllowance, UploadPriority};
pub use budget::{TextureResidentBudget, TextureUploadBudget};
use steady::{plan_steady_frame, FrameTexture};
use table::{ResidentSlot, ResidentTable};
pub use table::{ResidentTextureMap, TextureKeyHasher};

/// The full plan's maps and sets, hashed as the resident table's key map is
/// (`table.rs`).
type KeyMap<K, V> = HashMap<K, V, BuildHasherDefault<TextureKeyHasher>>;
type KeySet<K> = HashSet<K, BuildHasherDefault<TextureKeyHasher>>;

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
    resident_budget: TextureResidentBudget,
    upload_budget: TextureUploadBudget,
}

impl TextureResidencyPolicy {
    pub const fn new(resident_budget: TextureResidentBudget) -> Self {
        Self {
            resident_budget,
            upload_budget: TextureUploadBudget::bytes_per_frame(
                TextureUploadBudget::DEFAULT_BYTES_PER_FRAME,
            ),
        }
    }

    pub const fn with_upload_budget(mut self, upload_budget: TextureUploadBudget) -> Self {
        self.upload_budget = upload_budget;
        self
    }

    pub const fn resident_budget(self) -> TextureResidentBudget {
        self.resident_budget
    }

    pub const fn upload_budget(self) -> TextureUploadBudget {
        self.upload_budget
    }
}

impl Default for TextureResidencyPolicy {
    fn default() -> Self {
        Self::new(TextureResidentBudget::default())
    }
}

/// The game's `TextureBudget`, which hosts read from the renderer each frame.
impl From<engine_core::TextureBudget> for TextureResidencyPolicy {
    fn from(budget: engine_core::TextureBudget) -> Self {
        Self::new(TextureResidentBudget::bytes(budget.resident_bytes)).with_upload_budget(
            TextureUploadBudget::bytes_per_frame(budget.upload_bytes_per_frame),
        )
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
    /// Upload only the rectangles of `upload` written after the resident's
    /// revision `since` (`TextureUploadSource::regions_since`), with
    /// `glTexSubImage2D` (ADR 0045).
    UploadRegions {
        key: ResidentTextureKey,
        ordinal: TextureUseOrdinal,
        upload: TextureUploadSource,
        since: TextureRevision,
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
            | Self::UploadRegions { key, .. }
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
            | Self::UploadRegions { ordinal, .. }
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
    /// Revision uploads that send only the changed rectangles (ADR 0045).
    pub region_uploads: u32,
    pub reset_rebuild_uploads: u32,
    /// Prewarm uploads that did not fit what the frame budget left; their
    /// upload-only draws are skipped, and they upload on a later frame. What a
    /// frame draws is never deferred (ADR 0069).
    pub deferred_uploads: u32,
    pub deferred_upload_bytes: TextureUploadBytes,
    /// Bytes the frame's drawn textures uploaded beyond the budget, which they
    /// may: 0 when the budget held them.
    pub over_budget_bytes: TextureUploadBytes,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TextureResidencyStats {
    pub resident_count: u32,
    /// Bytes resident once this frame's uploads and evictions apply.
    pub resident_bytes: u64,
    pub live_count: u32,
    /// Residents deleted to bring resident bytes within the budget.
    pub evicted_count: u32,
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
    pub eviction_candidates: usize,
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
            eviction_candidates: uses,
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
            eviction_candidates: residents,
            deferred: uses,
        }
    }
}

#[derive(Debug, Default)]
pub struct TextureResidencyScratch {
    /// The frame's uses, for the full plan only.
    uses: Vec<TextureFrameUse>,
    actions: Vec<TextureAction>,
    planned_residents: KeyMap<ResidentTextureKey, ResidentTexture>,
    live_keys: KeySet<ResidentTextureKey>,
    /// Residents not drawn this frame, oldest first once sorted.
    eviction_candidates: Vec<EvictionCandidate>,
    /// Textures deferred this frame; later uses of them are deferred too.
    deferred_keys: KeySet<ResidentTextureKey>,
    /// Use ordinals whose draws hosts must skip this frame.
    deferred_uses: KeySet<TextureUseOrdinal>,
    /// Each texture's first use this frame and the use wanting its newest
    /// revision (`plan_each_use`).
    first_uses: KeyMap<ResidentTextureKey, FirstUse>,
    /// Every texture the frame samples, once each, from either plan.
    frame_textures: Vec<FrameTexture>,
    /// The slot of each use of a steady frame, which the next frame tries
    /// first (`steady.rs`); empty after a full plan.
    use_slots: Vec<ResidentSlot>,
    /// Per resident slot, the `slot_mark` of the last plan that counted it.
    slot_marks: Vec<u32>,
    slot_mark: u32,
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
        reserve_vec(&mut self.use_slots, capacities.uses, "texture use slots")?;
        // A table has a slot per resident, and more only after deletes.
        reserve_vec(
            &mut self.slot_marks,
            capacities.planned_residents,
            "resident slot marks",
        )?;
        reserve_vec(
            &mut self.frame_textures,
            capacities.live_keys,
            "textures of the frame",
        )?;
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
            &mut self.eviction_candidates,
            capacities.eviction_candidates,
            "texture eviction candidates",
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
        self.eviction_candidates.clear();
        self.deferred_keys.clear();
        self.deferred_uses.clear();
        self.first_uses.clear();
        self.frame_textures.clear();
        self.use_slots.clear();
        self.pending_frame = None;
        self.stats = TextureResidencyStats::default();
    }

    pub fn release_capacity(&mut self) {
        *self = Self::default();
    }

    /// The engine ids of the textures the planned frame's draws and prewarm
    /// requests sample, each once. Hosts report them with each submission
    /// (ADR 0071), whether or not it was applied whole: a draw that ran
    /// before a failure may still be on the GPU.
    pub fn sampled_texture_ids(&self) -> impl Iterator<Item = u64> + '_ {
        self.frame_textures
            .iter()
            .filter_map(|texture| texture.key.identity().engine_id())
    }

    /// Start counting the textures of a plan, for a table of `slots` slots:
    /// a slot counts once per plan, when its mark is not this plan's.
    fn begin_slot_marks(&mut self, slots: usize) -> anyhow::Result<()> {
        if self.slot_marks.len() < slots {
            reserve_vec(&mut self.slot_marks, slots, "resident slot marks")?;
            self.slot_marks.resize(slots, 0);
        }
        self.slot_mark = self.slot_mark.wrapping_add(1);
        if self.slot_mark == 0 {
            // Marks from 2^32 plans ago would look current.
            self.slot_marks.fill(0);
            self.slot_mark = 1;
        }
        Ok(())
    }

    /// Mark `slot` as counted by this plan; true if it was not yet.
    fn mark_slot(&mut self, slot: ResidentSlot) -> bool {
        let mark = &mut self.slot_marks[slot.index()];
        let first = *mark != self.slot_mark;
        *mark = self.slot_mark;
        first
    }

    pub fn capacities(&self) -> TextureResidencyScratchCapacities {
        TextureResidencyScratchCapacities {
            uses: self.uses.capacity(),
            actions: self.actions.capacity(),
            planned_residents: self.planned_residents.capacity(),
            live_keys: self.live_keys.capacity(),
            eviction_candidates: self.eviction_candidates.capacity(),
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
    /// GPU bytes, counted per format, against the resident budget.
    bytes: u64,
    sampler: Option<SamplerKey>,
    last_used: DrawableFrameIndex,
}

/// Bytes of a resident entry's value and of a frame use, which planning
/// walks every frame, for measuring tools (`tools/frame-planning-bench`).
/// Not an API: they follow the private structs.
#[doc(hidden)]
pub const RESIDENT_TEXTURE_BYTES: usize = std::mem::size_of::<ResidentTexture>();
#[doc(hidden)]
pub const TEXTURE_FRAME_USE_BYTES: usize = std::mem::size_of::<TextureFrameUse>();

/// A resident not drawn this frame: when it was last drawn, its bytes, key.
type EvictionCandidate = (DrawableFrameIndex, u64, ResidentTextureKey);

/// Where a texture is first used in a frame (`index` into the frame's uses),
/// which use wants its newest revision, and whether a drawn batch uses it.
#[derive(Debug, Clone, Copy)]
struct FirstUse {
    index: usize,
    newest: usize,
    drawn: bool,
}

#[derive(Debug, Clone)]
struct TextureFrameUse {
    key: ResidentTextureKey,
    revision: TextureRevision,
    size: TextureSize,
    upload: TextureUploadSource,
    sampler: SamplerKey,
    ordinal: TextureUseOrdinal,
    /// Whether a drawn batch samples it, or only a prewarm request.
    priority: UploadPriority,
}

#[derive(Debug)]
pub struct TextureResidency {
    residents: ResidentTable,
    /// The slot of each use of the last steady frame committed, which the
    /// next frame's same use tries first (`steady.rs`).
    use_slot_hints: Vec<ResidentSlot>,
    reset_rebuild_pending: bool,
    last_committed_frame: Option<DrawableFrameIndex>,
    /// Residents whose source the game freed (`queue_released_textures`);
    /// the next planned frames delete them until a delete is applied.
    released: Vec<ResidentTextureKey>,
    /// Plan every frame in full, for tests that compare the steady plan
    /// with it.
    #[cfg(test)]
    always_plan_in_full: bool,
    /// See `epoch`.
    epoch: u64,
}

impl Default for TextureResidency {
    fn default() -> Self {
        Self {
            residents: ResidentTable::default(),
            use_slot_hints: Vec::new(),
            reset_rebuild_pending: false,
            last_committed_frame: None,
            released: Vec::new(),
            #[cfg(test)]
            always_plan_in_full: false,
            // Its own from the start: a residency that only ever adds
            // residents keeps it, and must not share it with another.
            epoch: next_residency_epoch(),
        }
    }
}

impl TextureResidency {
    pub fn new() -> Self {
        Self::default()
    }

    /// Moves whenever residents may have changed in a way that turns a
    /// `holds_current` answer from yes to no: a frame's texture actions
    /// removed or replaced a resident (`commit_action`), or a context was
    /// lost. While it stays, a batch that held current still does, so
    /// `LayerRunCache` checks a kept run once per change, not once per
    /// frame. Epochs are unique in the process, from a residency's creation
    /// on: no two residencies, nor two states of one, share an epoch.
    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    pub fn resident_count(&self) -> usize {
        self.residents.len()
    }

    pub fn contains(&self, key: ResidentTextureKey) -> bool {
        self.residents.contains(key)
    }

    /// Whether every texture `texture` samples is resident, at the same
    /// size and at its revision or a newer one, so drawing it uploads
    /// nothing (`TextureRevision::covers`). Batches kept from an earlier
    /// frame have dropped their pixels, so they are only drawn while this
    /// holds.
    pub fn holds_current(&self, texture: &crate::BatchTexture) -> bool {
        let current = |sampled: SampledTexture| {
            self.residents
                .get(ResidentTextureKey::new(sampled.identity))
                .is_some_and(|resident| {
                    resident.size == sampled.size && resident.revision.covers(sampled.revision)
                })
        };
        current(texture.sampled()) && texture.sampled_palette().is_none_or(current)
    }

    /// Delete the GPU textures of freed sources in the next planned frame,
    /// rather than waiting for the resident budget to evict them. `ids` are
    /// engine texture ids (`engine_core::host::take_released_textures`): an
    /// unloaded image's texture, a destroyed atlas's pages, and their tiles,
    /// the glyph pages an unloaded font took with it, and a bitmap font's id,
    /// for all of its pages.
    /// Ids that are not resident are ignored.
    pub fn queue_released_textures(&mut self, ids: &[u64]) {
        for &id in ids {
            for identity in [
                TextureIdentity::Image { id },
                TextureIdentity::IndexedImage { id },
                TextureIdentity::GlyphAtlas { id },
            ] {
                let key = ResidentTextureKey::new(identity);
                if self.residents.contains(key) && !self.released.contains(&key) {
                    self.released.push(key);
                }
            }
        }
        if ids.is_empty() {
            return;
        }
        for key in self.residents.keys() {
            let TextureIdentity::BitmapFontPage { font_id, .. } = key.identity() else {
                continue;
            };
            if ids.contains(&font_id) && !self.released.contains(&key) {
                self.released.push(key);
            }
        }
    }

    /// Plan the uploads of `batches`, drawn in order; those from
    /// `first_prewarm_batch` on are prewarm requests.
    pub fn plan_drawable_batch_frame_into<'a>(
        &self,
        frame: DrawableFrameIndex,
        batches: &[Batch],
        first_prewarm_batch: usize,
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
        if let Err(error) = self.plan_drawable_batch_frame_inner(
            frame,
            batches,
            first_prewarm_batch,
            policy,
            scratch,
        ) {
            scratch.clear();
            return Err(error);
        }
        Ok(TextureActionPlan { scratch })
    }

    /// Plan the uploads of `batch_frame`'s batches that `drawable_batches`
    /// submit, its prewarm batches as prewarm requests.
    pub fn plan_submission_drawable_batches_into<'a>(
        &self,
        frame: DrawableFrameIndex,
        batch_frame: &BatchFrame,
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
            batch_frame,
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
        first_prewarm_batch: usize,
        policy: &TextureResidencyPolicy,
        scratch: &mut TextureResidencyScratch,
    ) -> anyhow::Result<()> {
        scratch.reserve(TextureResidencyScratchCapacities::for_frame(
            batches.len(),
            self.residents.len(),
        ))?;
        scratch.pending_frame = Some(frame);
        if self.plan_steady(batches.iter().map(Some), policy, scratch)? {
            return Ok(());
        }

        clone_residents_into(&self.residents, &mut scratch.planned_residents)?;
        forget_released(&self.released, scratch);
        collect_uses(batches, first_prewarm_batch, scratch)?;
        plan_usage_actions(
            self.reset_rebuild_pending,
            frame,
            policy.upload_budget(),
            scratch,
        )?;
        plan_releases(&self.released, &self.residents, scratch)?;
        plan_evictions(policy.resident_budget(), scratch)?;
        finish_stats(&self.residents, scratch);
        Ok(())
    }

    fn plan_submission_drawable_batches_inner(
        &self,
        frame: DrawableFrameIndex,
        batch_frame: &BatchFrame,
        drawable_batches: &[DrawableBatch],
        policy: &TextureResidencyPolicy,
        scratch: &mut TextureResidencyScratch,
    ) -> anyhow::Result<()> {
        scratch.reserve(TextureResidencyScratchCapacities::for_frame(
            drawable_batches.len(),
            self.residents.len(),
        ))?;
        scratch.pending_frame = Some(frame);
        let batches = batch_frame.batches();
        let drawn = drawable_batches
            .iter()
            .map(|drawable| batches.get(drawable.batch_index().get()));
        if self.plan_steady(drawn, policy, scratch)? {
            return Ok(());
        }

        clone_residents_into(&self.residents, &mut scratch.planned_residents)?;
        forget_released(&self.released, scratch);
        collect_submission_uses(
            batch_frame.batches(),
            drawable_batches,
            batch_frame.first_prewarm_batch,
            scratch,
        )?;
        plan_usage_actions(
            self.reset_rebuild_pending,
            frame,
            policy.upload_budget(),
            scratch,
        )?;
        plan_releases(&self.released, &self.residents, scratch)?;
        plan_evictions(policy.resident_budget(), scratch)?;
        finish_stats(&self.residents, scratch);
        Ok(())
    }

    /// Plan the frame whose batches are `batches` from the resident slots
    /// alone, if it needs no action (`steady.rs`). When it does, leave
    /// `scratch` as it found it for the full plan, and answer false.
    fn plan_steady<'b>(
        &self,
        batches: impl Iterator<Item = Option<&'b Batch>>,
        policy: &TextureResidencyPolicy,
        scratch: &mut TextureResidencyScratch,
    ) -> anyhow::Result<bool> {
        #[cfg(test)]
        if self.always_plan_in_full {
            return Ok(false);
        }
        if !self.released.is_empty() {
            return Ok(false);
        }
        let steady = plan_steady_frame(
            &self.residents,
            &self.use_slot_hints,
            batches,
            policy.resident_budget(),
            scratch,
        )?;
        if !steady {
            scratch.frame_textures.clear();
            scratch.use_slots.clear();
        }
        Ok(steady)
    }

    pub fn skip_surface_unavailable(&self, scratch: &mut TextureResidencyScratch) {
        scratch.clear();
    }

    pub fn forget_all_after_context_loss(&mut self, scratch: &mut TextureResidencyScratch) {
        self.epoch = next_residency_epoch();
        self.residents.clear();
        self.use_slot_hints.clear();
        self.released.clear();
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
            eviction_candidates: self.residents.len(),
            ..TextureResidencyScratchCapacities::default()
        }) {
            scratch.clear();
            return Err(error);
        }
        for key in self.residents.keys() {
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
        let mut stale = false;
        for action in &scratch.actions[..count] {
            stale |= self.commit_action(action, scratch.pending_frame);
        }
        if stale {
            self.epoch = next_residency_epoch();
        }
        let residents = &self.residents;
        self.released.retain(|key| residents.contains(*key));
    }

    pub fn commit_planned_frame(&mut self, scratch: &TextureResidencyScratch) {
        let Some(frame) = scratch.pending_frame else {
            return;
        };
        for texture in &scratch.frame_textures {
            // The slot it had when planned, unless an action of the frame
            // moved it: a full plan's uploads make new residents.
            let slot = texture
                .slot
                .filter(|&slot| self.residents.at(slot, texture.key).is_some())
                .or_else(|| self.residents.slot_of(texture.key));
            if let Some(slot) = slot {
                self.residents.mark_drawn(slot, frame);
            }
        }
        if !scratch.use_slots.is_empty() {
            self.use_slot_hints.clear();
            self.use_slot_hints.extend_from_slice(&scratch.use_slots);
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

    /// Apply `action` to the residents, and say whether a batch that
    /// `holds_current` found resident before may not be now: a resident
    /// went, or came back at another size or at a revision that does not
    /// cover the one it had. A new resident, a newer revision of the same
    /// size and a sampler change only ever make more batches current, so
    /// `epoch` stays for them; a frame that samples one texture two ways
    /// sets its sampler every frame.
    fn commit_action(&mut self, action: &TextureAction, frame: Option<DrawableFrameIndex>) -> bool {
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
                let stale = self.residents.get(*key).is_some_and(|previous| {
                    previous.size != upload.size() || !upload.revision().covers(previous.revision)
                });
                self.residents.insert(
                    *key,
                    ResidentTexture {
                        revision: upload.revision(),
                        size: upload.size(),
                        bytes: upload.bytes(),
                        sampler: self
                            .residents
                            .get(*key)
                            .and_then(|resident| resident.sampler),
                        last_used,
                    },
                );
                stale
            }
            TextureAction::UploadRegions { key, upload, .. } => {
                let stale = self
                    .residents
                    .get(*key)
                    .is_some_and(|resident| !upload.revision().covers(resident.revision));
                self.residents.update(*key, |resident| {
                    resident.revision = upload.revision();
                    if let Some(frame) = frame {
                        resident.last_used = frame;
                    }
                });
                stale
            }
            TextureAction::SetSampler { key, sampler, .. } => {
                self.residents.update(*key, |resident| {
                    resident.sampler = Some(*sampler);
                });
                false
            }
            TextureAction::DeleteResident { key } | TextureAction::ForgetResident { key } => {
                let present = self.residents.contains(*key);
                self.residents.remove(*key);
                present
            }
            TextureAction::ForgetAllResidents => {
                let stale = !self.residents.is_empty();
                self.residents.clear();
                self.released.clear();
                self.reset_rebuild_pending = true;
                stale
            }
        }
    }
}

/// A new `TextureResidency::epoch`, unique in the process, so that no two
/// residencies, nor two states of one, share an epoch.
fn next_residency_epoch() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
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
    /// deferred by the frame budget: only ever a prewarm request's upload-only
    /// draw. Draw ordinals equal texture use ordinals.
    pub fn is_draw_deferred(&self, draw: DrawOrdinal) -> bool {
        self.is_use_deferred(TextureUseOrdinal::new(draw.get()))
    }

    pub fn is_use_deferred(&self, ordinal: TextureUseOrdinal) -> bool {
        self.scratch.deferred_uses.contains(&ordinal)
    }
}

fn collect_uses(
    batches: &[Batch],
    first_prewarm_batch: usize,
    scratch: &mut TextureResidencyScratch,
) -> anyhow::Result<()> {
    scratch
        .uses
        .try_reserve(batches.len() * MAX_TEXTURES_PER_BATCH)
        .map_err(|_| GlPlanError::capacity("texture frame uses"))?;
    for (index, batch) in batches.iter().enumerate() {
        let ordinal = TextureUseOrdinal::new(index as u32);
        let priority = UploadPriority::of_batch(index, first_prewarm_batch);
        collect_one_use(batch, ordinal, priority, scratch);
    }
    Ok(())
}

fn collect_submission_uses(
    batches: &[Batch],
    drawable_batches: &[DrawableBatch],
    first_prewarm_batch: usize,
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
        let priority = UploadPriority::of_batch(drawable.batch_index().get(), first_prewarm_batch);
        collect_one_use(batch, drawable.texture_ordinal(), priority, scratch);
    }
    Ok(())
}

/// Record the textures one draw samples: its texture and, for indexed
/// batches, the palette page. Both share the draw's ordinal, so if either is
/// deferred the draw is skipped.
fn collect_one_use(
    batch: &Batch,
    ordinal: TextureUseOrdinal,
    priority: UploadPriority,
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
            priority,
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
    let result = plan_each_use(reset_rebuild_pending, frame, &mut allowance, scratch);
    scratch.stats.uploads.over_budget_bytes =
        TextureUploadBytes::new(allowance.over_budget_bytes());
    result
}

fn plan_each_use(
    reset_rebuild_pending: bool,
    frame: DrawableFrameIndex,
    allowance: &mut UploadAllowance,
    scratch: &mut TextureResidencyScratch,
) -> anyhow::Result<()> {
    find_first_uses(scratch)?;
    for index in 0..scratch.uses.len() {
        let mut use_record = scratch.uses[index].clone();
        let first = scratch.first_uses.get(&use_record.key).copied();
        let is_first = first.is_some_and(|first| first.index == index);
        if let Some(first) = first.filter(|_| is_first) {
            // The upload goes here, before the texture's first draw, with
            // what its newest use wants.
            let newest = &scratch.uses[first.newest];
            use_record.revision = newest.revision;
            use_record.size = newest.size;
            use_record.upload = newest.upload.clone();
            if first.drawn {
                use_record.priority = UploadPriority::Required;
            }
        }
        let priority = use_record.priority;
        // A prewarm use of a texture deferred this frame waits with it; a drawn
        // use comes before every prewarm use, so none is deferred before it.
        if priority == UploadPriority::Speculative
            && scratch.deferred_keys.contains(&use_record.key)
        {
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
            // A draw kept from an earlier frame may want an older revision
            // than the resident's; the newer one serves it. After its first
            // use the texture already has the frame's newest revision.
            Some(resident)
                if !resident.revision.covers(use_record.revision)
                    || (is_first && resident.size != use_record.size) =>
            {
                Some(TextureUploadReason::RevisionChanged)
            }
            Some(_) => None,
        };

        // A resident of the same size can catch up by uploading only what
        // changed since its revision.
        let regions = match (upload_reason, resident) {
            (Some(TextureUploadReason::RevisionChanged), Some(resident))
                if resident.size == use_record.size =>
            {
                use_record
                    .upload
                    .region_upload_bytes(resident.revision)
                    .map(|bytes| (resident, bytes))
            }
            _ => None,
        };
        if let Some((resident, bytes)) = regions {
            if !allowance.try_grant(bytes, priority) {
                scratch.deferred_keys.insert(use_record.key);
                scratch.deferred_uses.insert(use_record.ordinal);
                record_deferral(&mut scratch.stats.uploads, bytes);
                continue;
            }
            push_action(
                &mut scratch.actions,
                TextureAction::UploadRegions {
                    key: use_record.key,
                    ordinal: use_record.ordinal,
                    upload: use_record.upload.clone(),
                    since: resident.revision,
                },
            )?;
            record_upload(
                &mut scratch.stats.uploads,
                bytes,
                TextureUploadReason::RevisionChanged,
            );
            scratch.stats.uploads.region_uploads += 1;
            scratch.planned_residents.insert(
                use_record.key,
                ResidentTexture {
                    revision: use_record.revision,
                    last_used: frame,
                    ..resident
                },
            );
        } else if let Some(reason) = upload_reason {
            let bytes = use_record.upload.bytes();
            if !allowance.try_grant(bytes, priority) {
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
                    bytes,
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

/// Note, for each texture the frame uses, its first use, the use wanting
/// its newest revision, and whether a drawn batch uses it.
fn find_first_uses(scratch: &mut TextureResidencyScratch) -> anyhow::Result<()> {
    scratch.first_uses.clear();
    scratch
        .first_uses
        .try_reserve(scratch.uses.len())
        .map_err(|_| GlPlanError::capacity("first texture uses"))?;
    scratch.frame_textures.clear();
    for (index, use_record) in scratch.uses.iter().enumerate() {
        let drawn = use_record.priority == UploadPriority::Required;
        let first = scratch.first_uses.entry(use_record.key).or_insert_with(|| {
            scratch.frame_textures.push(FrameTexture {
                key: use_record.key,
                slot: None,
            });
            FirstUse {
                index,
                newest: index,
                drawn,
            }
        });
        first.drawn |= drawn;
        if !scratch.uses[first.newest]
            .revision
            .covers(use_record.revision)
        {
            first.newest = index;
        }
    }
    Ok(())
}

fn finish_stats(residents: &ResidentTable, scratch: &mut TextureResidencyScratch) {
    scratch.stats.resident_count = residents.len() as u32;
    scratch.stats.resident_bytes = scratch
        .planned_residents
        .values()
        .map(|resident| resident.bytes)
        .sum();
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

/// Stop counting the residents whose sources were freed, before this frame's
/// uses and the budget see them.
fn forget_released(released: &[ResidentTextureKey], scratch: &mut TextureResidencyScratch) {
    for key in released {
        scratch.planned_residents.remove(key);
    }
}

/// Delete the residents whose sources were freed. An action with no use ordinal
/// ends the prefix a host applies before a draw, so these go after every use's
/// actions: a frame can free one texture and first draw another.
fn plan_releases(
    released: &[ResidentTextureKey],
    residents: &ResidentTable,
    scratch: &mut TextureResidencyScratch,
) -> anyhow::Result<()> {
    for key in released {
        if residents.contains(*key) {
            push_action(
                &mut scratch.actions,
                TextureAction::DeleteResident { key: *key },
            )?;
            scratch.stats.delete_actions += 1;
        }
    }
    Ok(())
}

fn push_action(actions: &mut Vec<TextureAction>, action: TextureAction) -> anyhow::Result<()> {
    actions
        .try_reserve(1)
        .map_err(|_| GlPlanError::capacity("texture actions"))?;
    actions.push(action);
    Ok(())
}

fn clone_residents_into(
    residents: &ResidentTable,
    planned: &mut KeyMap<ResidentTextureKey, ResidentTexture>,
) -> anyhow::Result<()> {
    planned.clear();
    planned
        .try_reserve(residents.len())
        .map_err(|_| GlPlanError::capacity("planned texture residents"))?;
    planned.extend(residents.iter().map(|(key, resident)| (key, *resident)));
    Ok(())
}

fn reserve_vec<T>(vec: &mut Vec<T>, desired: usize, what: &'static str) -> anyhow::Result<()> {
    let additional = additional_to_reach(vec.len(), vec.capacity(), desired);
    vec.try_reserve(additional)
        .map_err(|_| GlPlanError::capacity(what))?;
    Ok(())
}

fn reserve_map<K, V>(
    map: &mut KeyMap<K, V>,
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

fn reserve_set<T>(set: &mut KeySet<T>, desired: usize, what: &'static str) -> anyhow::Result<()>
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
mod grey_tests;
#[cfg(test)]
mod region_tests;
#[cfg(test)]
mod steady_tests;
#[cfg(test)]
mod tests;
