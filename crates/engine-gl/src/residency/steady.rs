//! The steady frame: every texture the frame samples is resident, current
//! and sampled as it was set, so the plan has no action.
//!
//! Almost every frame of a game is one. `plan_steady_frame` checks each use
//! of the frame against its resident, found by slot (`table.rs`) through the
//! slot the same use had the frame before, and reaches the key map only for
//! a use whose hint misses. It builds no upload source, copies no resident,
//! and counts each texture once with a stamp per slot instead of a set.
//!
//! It answers `false` the moment anything would make the full plan act: a
//! texture not resident, at another size, behind the revision a draw wants,
//! or sampled another way; a freed texture still resident; residents over the
//! budget with one the frame does not draw. The caller then plans the frame
//! in full, which gives the same plan for a frame that passes every check
//! here: no action, nothing deferred, the same counts (`steady_tests.rs`).

use engine_core::TextureFilter;

use super::table::{ResidentSlot, ResidentTable};
use super::{
    Batch, ResidentTextureKey, SamplerKey, TextureResidencyScratch, TextureResidentBudget,
};
use crate::texture::SampledTexture;

/// A texture the frame samples, listed once, in the order of its first use,
/// with the slot it was resident in when planned (`None` when it was not).
#[derive(Debug, Clone, Copy)]
pub(super) struct FrameTexture {
    pub(super) key: ResidentTextureKey,
    pub(super) slot: Option<ResidentSlot>,
}

/// Plan the frame whose uses are the textures `batches` sample, in order,
/// if it is steady; `None` in `batches` is a batch the frame cannot find,
/// which the full plan reports. `hints` are the slots of the uses of the
/// last frame committed, by use.
pub(super) fn plan_steady_frame<'a>(
    table: &ResidentTable,
    hints: &[ResidentSlot],
    batches: impl Iterator<Item = Option<&'a Batch>>,
    resident_budget: TextureResidentBudget,
    scratch: &mut TextureResidencyScratch,
) -> anyhow::Result<bool> {
    scratch.begin_slot_marks(table.slot_count())?;
    for batch in batches {
        let Some(batch) = batch else {
            return Ok(false);
        };
        let texture = (batch.texture.sampled(), SamplerKey::new(batch.key.filter));
        let palette = batch
            .texture
            .sampled_palette()
            .map(|palette| (palette, SamplerKey::new(TextureFilter::Nearest)));
        for (sampled, sampler) in std::iter::once(texture).chain(palette) {
            if !use_is_steady(table, hints, sampled, sampler, scratch) {
                return Ok(false);
            }
        }
    }
    // Over the budget, the full plan evicts residents the frame does not
    // draw; textures it draws are never evicted.
    let live = scratch.frame_textures.len();
    if resident_budget
        .max_bytes()
        .is_some_and(|max_bytes| table.bytes() > max_bytes && live < table.len())
    {
        return Ok(false);
    }
    scratch.stats.resident_count = table.len() as u32;
    scratch.stats.resident_bytes = table.bytes();
    scratch.stats.live_count = live as u32;
    Ok(true)
}

/// Whether one use needs nothing: its texture resident at its size, at its
/// revision or a newer one, with its sampler. Notes the use's slot, and the
/// texture the first time the frame uses it.
fn use_is_steady(
    table: &ResidentTable,
    hints: &[ResidentSlot],
    sampled: SampledTexture,
    sampler: SamplerKey,
    scratch: &mut TextureResidencyScratch,
) -> bool {
    let key = ResidentTextureKey::new(sampled.identity);
    let hinted = hints
        .get(scratch.use_slots.len())
        .and_then(|&slot| Some((slot, table.at(slot, key)?)));
    let found = hinted.or_else(|| {
        let slot = table.slot_of(key)?;
        Some((slot, table.at(slot, key)?))
    });
    let Some((slot, resident)) = found else {
        return false;
    };
    if resident.size != sampled.size
        || !resident.revision.covers(sampled.revision)
        || resident.sampler != Some(sampler)
    {
        return false;
    }
    // Both lists are reserved for every use of the frame up front.
    scratch.use_slots.push(slot);
    if scratch.mark_slot(slot) {
        scratch.frame_textures.push(FrameTexture {
            key,
            slot: Some(slot),
        });
    }
    true
}
