//! Per-frame texture upload budget tests (ADR 0020, ADR 0069).
//!
//! What a frame draws always uploads, over the budget if it must, and the
//! overrun is counted. Prewarm requests are paced: they cover draw-order
//! granting, the always-one-upload rule, per-use deferral of later uses of the
//! same texture, pacing across frames (including reset rebuilds), and that
//! deferred residents are kept rather than pruned. Most tests plan prewarm-only
//! frames (`run_frame`); `run_drawn_frame` plans frames whose batches draw.

use super::*;

use std::sync::Arc;

use engine_core::{ImageSnapshot, RenderPrimitiveState, TextureFilter};

use crate::{Batch, BatchKey, BatchTexture, SubmissionPath};

/// Bytes of one `image(id, 16)` texture: 16 * 16 * 4.
const SMALL: u64 = 1024;

fn image(id: u64, side: u32) -> Batch {
    batch(BatchTexture::Image(ImageSnapshot {
        changes: Default::default(),
        id,
        revision: 0,
        width: side,
        height: side,
        pixels: Arc::from(vec![255; (side * side * 4) as usize].into_boxed_slice()),
    }))
}

/// A 16x16 texture whose pixels change with `revision` (a glyph atlas page).
fn palette(id: u64, revision: u64) -> Batch {
    batch(BatchTexture::GlyphAtlas(engine_core::GlyphAtlasTexture {
        changes: Default::default(),
        id,
        version: revision,
        width: 16,
        height: 16,
        pixels: Arc::from(vec![revision as u8; 16 * 16 * 4].into_boxed_slice()),
    }))
}

fn batch(texture: BatchTexture) -> Batch {
    Batch {
        key: BatchKey {
            texture: texture.key(),
            filter: TextureFilter::Nearest,
            shader: crate::ShaderVariant::default(),
            wrap: engine_core::MeshWrap::CLAMP_TO_EDGE,
            path: SubmissionPath::DynamicVertex,
            state: RenderPrimitiveState::default(),
        },
        texture,
        geometry: crate::GeometrySlot::default(),
        start_vertex: 0,
        vertex_count: 4,
        start_index: 0,
        index_count: 6,
        transform: crate::LayerTransform::IDENTITY,
        color: engine_core::LayerColor::identity(),
        repeat_rect: engine_core::UvRect::WHOLE,
        repeat_seams: [0.0; 2],
        quad_count: 1,
    }
}

fn budget(bytes: u64) -> TextureResidencyPolicy {
    TextureResidencyPolicy::default()
        .with_upload_budget(TextureUploadBudget::bytes_per_frame(bytes))
}

fn uploads(actions: &[TextureAction]) -> Vec<u32> {
    actions
        .iter()
        .filter(|action| {
            matches!(
                action,
                TextureAction::CreateAndUpload { .. } | TextureAction::UploadExisting { .. }
            )
        })
        .filter_map(|action| action.ordinal().map(TextureUseOrdinal::get))
        .collect()
}

/// Plan, apply every action, and commit one frame of prewarm requests only.
/// Returns uploaded ordinals and deferred ordinals.
fn run_frame(
    residency: &mut TextureResidency,
    scratch: &mut TextureResidencyScratch,
    frame: u64,
    batches: &[Batch],
    policy: &TextureResidencyPolicy,
) -> (Vec<u32>, Vec<u32>, TextureUploadStats) {
    run_frame_with_prewarm_from(residency, scratch, frame, batches, 0, policy)
}

/// As `run_frame`, for a frame whose batches all draw.
fn run_drawn_frame(
    residency: &mut TextureResidency,
    scratch: &mut TextureResidencyScratch,
    frame: u64,
    batches: &[Batch],
    policy: &TextureResidencyPolicy,
) -> (Vec<u32>, Vec<u32>, TextureUploadStats) {
    run_frame_with_prewarm_from(residency, scratch, frame, batches, batches.len(), policy)
}

/// As `run_frame`, for a frame whose prewarm batches start at
/// `first_prewarm_batch`.
fn run_frame_with_prewarm_from(
    residency: &mut TextureResidency,
    scratch: &mut TextureResidencyScratch,
    frame: u64,
    batches: &[Batch],
    first_prewarm_batch: usize,
    policy: &TextureResidencyPolicy,
) -> (Vec<u32>, Vec<u32>, TextureUploadStats) {
    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(frame),
            batches,
            first_prewarm_batch,
            policy,
            scratch,
        )
        .expect("plan");
    let uploaded = uploads(plan.actions());
    let deferred = (0..batches.len() as u32)
        .filter(|ordinal| plan.is_use_deferred(TextureUseOrdinal::new(*ordinal)))
        .collect();
    let stats = plan.stats().uploads;
    let applied = plan.all_actions_applied();
    drop(plan);
    residency.commit_applied_texture_actions(scratch, applied);
    residency.commit_planned_frame(scratch);
    residency.discard_unapplied_texture_actions(scratch);
    (uploaded, deferred, stats)
}

#[test]
fn what_a_frame_draws_uploads_over_the_budget_and_the_overrun_is_counted() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let batches = [image(1, 16), image(2, 16), image(3, 16)];

    let (uploaded, deferred, stats) =
        run_drawn_frame(&mut residency, &mut scratch, 1, &batches, &budget(SMALL));

    assert_eq!(uploaded, vec![0, 1, 2]);
    assert!(deferred.is_empty(), "nothing drawn waits");
    assert_eq!(stats.deferred_uploads, 0);
    assert_eq!(stats.over_budget_bytes.get(), 2 * SMALL);

    let (_, _, within) = run_drawn_frame(&mut residency, &mut scratch, 2, &batches, &budget(SMALL));
    assert_eq!(
        within.over_budget_bytes.get(),
        0,
        "resident: nothing to upload"
    );
}

#[test]
fn prewarm_waits_for_what_drawn_uploads_leave() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    // Two drawn textures, then two prewarm requests.
    let batches = [image(1, 16), image(2, 16), image(3, 16), image(4, 16)];
    let policy = budget(3 * SMALL);

    let (uploaded, deferred, stats) =
        run_frame_with_prewarm_from(&mut residency, &mut scratch, 1, &batches, 2, &policy);
    assert_eq!(uploaded, vec![0, 1, 2]);
    assert_eq!(deferred, vec![3]);
    assert_eq!(stats.over_budget_bytes.get(), 0);

    // Drawn uploads that spend the whole budget leave none, not even the
    // first-upload exception, to prewarm.
    let more = [image(5, 16), image(6, 16), image(7, 16), image(8, 16)];
    let (uploaded, deferred, stats) =
        run_frame_with_prewarm_from(&mut residency, &mut scratch, 2, &more, 3, &budget(SMALL));
    assert_eq!(uploaded, vec![0, 1, 2]);
    assert_eq!(deferred, vec![3]);
    assert_eq!(stats.over_budget_bytes.get(), 2 * SMALL);
}

#[test]
fn a_drawn_texture_also_prewarmed_uploads_once_for_its_draw() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let batches = [image(1, 16), image(1, 16)];

    let (uploaded, deferred, _) =
        run_frame_with_prewarm_from(&mut residency, &mut scratch, 1, &batches, 1, &budget(1));
    assert_eq!(uploaded, vec![0]);
    assert!(deferred.is_empty());
}

#[test]
fn uploads_within_budget_are_not_deferred() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let batches = [image(1, 16), image(2, 16), image(3, 16)];

    let (uploaded, deferred, stats) = run_frame(
        &mut residency,
        &mut scratch,
        1,
        &batches,
        &budget(3 * SMALL),
    );

    assert_eq!(uploaded, vec![0, 1, 2]);
    assert!(deferred.is_empty());
    assert_eq!(stats.deferred_uploads, 0);
}

#[test]
fn over_budget_uploads_defer_in_draw_order_and_finish_on_later_frames() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let batches = [image(1, 16), image(2, 16), image(3, 16)];
    let policy = budget(SMALL);

    let (uploaded, deferred, stats) = run_frame(&mut residency, &mut scratch, 1, &batches, &policy);
    assert_eq!(uploaded, vec![0]);
    assert_eq!(deferred, vec![1, 2]);
    assert_eq!(stats.deferred_uploads, 2);
    assert_eq!(stats.deferred_upload_bytes.get(), 2 * SMALL);

    let (uploaded, deferred, _) = run_frame(&mut residency, &mut scratch, 2, &batches, &policy);
    assert_eq!(uploaded, vec![1]);
    assert_eq!(deferred, vec![2]);

    let (uploaded, deferred, _) = run_frame(&mut residency, &mut scratch, 3, &batches, &policy);
    assert_eq!(uploaded, vec![2]);
    assert!(deferred.is_empty());
    assert_eq!(residency.resident_count(), 3);
}

#[test]
fn first_upload_of_a_frame_is_granted_even_when_larger_than_budget() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let batches = [image(1, 64), image(2, 16)];

    let (uploaded, deferred, _) =
        run_frame(&mut residency, &mut scratch, 1, &batches, &budget(SMALL));

    assert_eq!(uploaded, vec![0]);
    assert_eq!(deferred, vec![1]);
}

#[test]
fn smaller_later_upload_still_fits_after_a_deferral() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let batches = [image(1, 16), image(2, 64), image(3, 16)];

    let (uploaded, deferred, _) = run_frame(
        &mut residency,
        &mut scratch,
        1,
        &batches,
        &budget(2 * SMALL),
    );

    assert_eq!(uploaded, vec![0, 2]);
    assert_eq!(deferred, vec![1]);
}

#[test]
fn later_uses_of_a_deferred_texture_are_deferred_too() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let batches = [image(1, 16), image(2, 16), image(1, 16), image(2, 16)];

    let (uploaded, deferred, stats) =
        run_frame(&mut residency, &mut scratch, 1, &batches, &budget(SMALL));

    assert_eq!(uploaded, vec![0]);
    assert_eq!(deferred, vec![1, 3]);
    assert_eq!(stats.deferred_uploads, 1, "one texture, two skipped uses");
}

#[test]
fn deferred_revision_change_keeps_resident_and_uploads_next_frame() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    run_frame(
        &mut residency,
        &mut scratch,
        1,
        &[palette(2, 1)],
        &budget(u64::MAX),
    );
    let key = ResidentTextureKey::new(TextureIdentity::GlyphAtlas { id: 2 });

    // A new image earlier in draw order takes the budget; the palette's new
    // revision waits and its draw is skipped rather than shown stale.
    let batches = [image(3, 16), palette(2, 2)];
    let (uploaded, deferred, stats) =
        run_frame(&mut residency, &mut scratch, 2, &batches, &budget(SMALL));
    assert_eq!((uploaded, deferred), (vec![0], vec![1]));
    assert_eq!(stats.revision_uploads, 0);
    assert!(residency.contains(key));

    let (uploaded, deferred, stats) =
        run_frame(&mut residency, &mut scratch, 3, &batches, &budget(SMALL));
    assert_eq!((uploaded, deferred), (vec![1], vec![]));
    assert_eq!(stats.revision_uploads, 1);
}

#[test]
fn deferred_resident_is_not_pruned_while_it_keeps_being_drawn() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    run_frame(
        &mut residency,
        &mut scratch,
        1,
        &[palette(2, 1)],
        &budget(u64::MAX),
    );
    let key = ResidentTextureKey::new(TextureIdentity::GlyphAtlas { id: 2 });

    // A larger texture earlier in draw order takes the whole budget every frame.
    for frame in 2..8 {
        let batches = [image(100 + frame, 64), palette(2, 2)];
        let (_, deferred, _) = run_frame(
            &mut residency,
            &mut scratch,
            frame,
            &batches,
            &budget(SMALL),
        );
        assert_eq!(deferred, vec![1]);
        assert!(residency.contains(key), "frame {frame}: resident pruned");
    }
}

#[test]
fn reset_rebuild_is_paced_and_keeps_its_reason_until_complete() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let batches = [image(1, 16), image(2, 16)];
    let policy = budget(SMALL);
    run_frame(&mut residency, &mut scratch, 1, &batches, &budget(u64::MAX));

    residency.forget_all_after_context_loss(&mut scratch);
    let (uploaded, deferred, stats) = run_frame(&mut residency, &mut scratch, 2, &batches, &policy);
    assert_eq!((uploaded, deferred), (vec![0], vec![1]));
    assert_eq!(stats.reset_rebuild_uploads, 1);

    let (uploaded, deferred, stats) = run_frame(&mut residency, &mut scratch, 3, &batches, &policy);
    assert_eq!((uploaded, deferred), (vec![1], vec![]));
    assert_eq!(
        stats.reset_rebuild_uploads, 1,
        "second frame is still a rebuild"
    );

    let late = [image(3, 16)];
    let (_, _, stats) = run_frame(&mut residency, &mut scratch, 4, &late, &policy);
    assert_eq!(
        stats.first_use_uploads, 1,
        "rebuild finished; new textures are first use"
    );
}

#[test]
fn unlimited_budget_never_defers() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let batches = [image(1, 64), image(2, 64), image(3, 64)];
    let policy =
        TextureResidencyPolicy::default().with_upload_budget(TextureUploadBudget::unlimited());

    let (uploaded, deferred, _) = run_frame(&mut residency, &mut scratch, 1, &batches, &policy);

    assert_eq!(uploaded, vec![0, 1, 2]);
    assert!(deferred.is_empty());
}

#[test]
fn draw_ordinal_lookup_matches_use_ordinal() {
    let residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let batches = [image(1, 16), image(2, 16)];
    let policy = budget(SMALL);
    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(1),
            &batches,
            0,
            &policy,
            &mut scratch,
        )
        .expect("plan");

    assert!(!plan.is_draw_deferred(DrawOrdinal::new(0)));
    assert!(plan.is_draw_deferred(DrawOrdinal::new(1)));
}

#[test]
fn game_texture_budget_sets_both_budgets() {
    let default_policy = TextureResidencyPolicy::from(engine_core::TextureBudget::default());
    assert_eq!(default_policy, TextureResidencyPolicy::default());

    let policy = TextureResidencyPolicy::from(engine_core::TextureBudget {
        upload_bytes_per_frame: 2 * SMALL,
        resident_bytes: 3 * SMALL,
    });
    assert_eq!(
        policy.upload_budget().max_bytes_per_frame(),
        Some(2 * SMALL)
    );
    assert_eq!(policy.resident_budget().max_bytes(), Some(3 * SMALL));

    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let batches = [image(1, 16), image(2, 16), image(3, 16)];
    let (uploaded, deferred, _) = run_frame(&mut residency, &mut scratch, 1, &batches, &policy);
    assert_eq!(uploaded, vec![0, 1]);
    assert_eq!(deferred, vec![2]);
}
