//! Texture residency identity, lifecycle, ordering, and scratch-regression tests.
//!
//! These tests keep residency policy coverage separate from batch geometry tests:
//! identity/revision conversion, ordered upload/sampler actions, resident
//! byte budget eviction, context loss/delete behavior, payload cleanup, and allocation
//! reuse. If this grows further, split fixtures and lifecycle/allocation cases
//! into focused helpers before appending more scenarios.

use super::*;

use std::sync::Arc;

use engine_core::{
    BitmapFontPageTexture, GlyphAtlasTexture, ImageSnapshot, RenderPrimitiveState, TextureFilter,
};

use crate::{allocation_counter::count_allocations, Batch, BatchKey, BatchTexture, SubmissionPath};

fn image_batch(id: u64, filter: TextureFilter) -> Batch {
    image_batch_with_identity(id, filter)
}

fn image_batch_with_identity(id: u64, filter: TextureFilter) -> Batch {
    batch(
        BatchTexture::Image(ImageSnapshot {
            changes: Default::default(),
            id,
            revision: 0,
            width: 2,
            height: 2,
            pixels: vec![255; 16].into(),
        }),
        filter,
    )
}

#[test]
fn reused_residency_treats_equal_local_ids_from_new_owner_as_first_use() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let first_id = 7;
    let second_id = 8;

    let first = [image_batch_with_identity(first_id, TextureFilter::Nearest)];
    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(1),
            &first,
            first.len(),
            &policy(),
            &mut scratch,
        )
        .expect("first owner plan");
    let applied = plan.all_actions_applied();
    drop(plan);
    residency.commit_applied_texture_actions(&scratch, applied);
    residency.commit_planned_frame(&scratch);

    let second = [image_batch_with_identity(second_id, TextureFilter::Nearest)];
    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(2),
            &second,
            second.len(),
            &policy(),
            &mut scratch,
        )
        .expect("second owner plan");
    assert!(matches!(
        plan.actions().first(),
        Some(TextureAction::CreateAndUpload {
            reason: TextureUploadReason::FirstUse,
            ..
        })
    ));
    assert_ne!(
        ResidentTextureKey::new(TextureIdentity::Image { id: first_id }),
        ResidentTextureKey::new(TextureIdentity::Image { id: second_id })
    );
}

/// A texture whose pixels change with `revision` (a glyph atlas page).
fn palette_batch(id: u64, revision: u64, filter: TextureFilter) -> Batch {
    glyph_batch(id, revision, filter)
}

fn glyph_batch(id: u64, version: u64, filter: TextureFilter) -> Batch {
    batch(
        BatchTexture::GlyphAtlas(GlyphAtlasTexture {
            changes: Default::default(),
            id,
            version,
            width: 2,
            height: 2,
            pixels: Arc::from(vec![version as u8; 16].into_boxed_slice()),
        }),
        filter,
    )
}

fn bitmap_batch(font_id: u64, page_id: u32, revision: u64, filter: TextureFilter) -> Batch {
    batch(
        BatchTexture::BitmapFontPage(BitmapFontPageTexture {
            font_id,
            page_id,
            revision,
            width: 2,
            height: 2,
            pixels: Arc::from(vec![revision as u8; 16].into_boxed_slice()),
        }),
        filter,
    )
}

fn batch(texture: BatchTexture, filter: TextureFilter) -> Batch {
    Batch {
        key: BatchKey {
            texture: texture.key(),
            filter,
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

fn policy() -> TextureResidencyPolicy {
    TextureResidencyPolicy::default()
}

#[test]
fn first_use_creates_uploads_and_sets_sampler() {
    let residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let batches = [image_batch(7, TextureFilter::Nearest)];

    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(1),
            &batches,
            batches.len(),
            &policy(),
            &mut scratch,
        )
        .expect("plan");

    assert!(matches!(
        &plan.actions()[0],
        TextureAction::CreateAndUpload {
            ordinal,
            reason: TextureUploadReason::FirstUse,
            ..
        } if ordinal.get() == 0
    ));
    assert!(matches!(
        &plan.actions()[1],
        TextureAction::SetSampler { ordinal, sampler, .. }
            if ordinal.get() == 0 && sampler.filter() == TextureFilter::Nearest
    ));
    assert_eq!(plan.stats().uploads.planned_uploads, 1);
    assert_eq!(plan.stats().sampler_updates, 1);
}

#[test]
fn texture_identity_excludes_revision_for_dynamic_sources() {
    let first_glyph = glyph_batch(5, 1, TextureFilter::Nearest);
    let second_glyph = glyph_batch(5, 2, TextureFilter::Nearest);
    assert_eq!(
        first_glyph.texture.identity(),
        second_glyph.texture.identity()
    );
    assert_ne!(
        first_glyph.texture.revision(),
        second_glyph.texture.revision()
    );

    let first_bitmap = bitmap_batch(7, 3, 1, TextureFilter::Nearest);
    let second_bitmap = bitmap_batch(7, 3, 2, TextureFilter::Nearest);
    assert_eq!(
        first_bitmap.texture.identity(),
        second_bitmap.texture.identity()
    );
    assert_ne!(
        first_bitmap.texture.revision(),
        second_bitmap.texture.revision()
    );

    let first_image = image_batch(10, TextureFilter::Nearest);
    let reloaded_image = image_batch(11, TextureFilter::Nearest);
    assert_ne!(
        first_image.texture.identity(),
        reloaded_image.texture.identity()
    );
}

#[test]
fn stable_second_frame_has_no_upload_or_sampler_actions() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let batches = [image_batch(7, TextureFilter::Nearest)];

    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(1),
            &batches,
            batches.len(),
            &policy(),
            &mut scratch,
        )
        .expect("plan");
    let action_count = plan.all_actions_applied();
    drop(plan);
    residency.commit_applied_texture_actions(&scratch, action_count);
    residency.commit_planned_frame(&scratch);
    residency.discard_unapplied_texture_actions(&mut scratch);

    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(2),
            &batches,
            batches.len(),
            &policy(),
            &mut scratch,
        )
        .expect("plan");
    assert!(plan.actions().is_empty());
    assert_eq!(plan.stats().uploads.planned_uploads, 0);
}

#[test]
fn revision_changes_upload_in_place_without_changing_resident_identity() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();

    let first = [palette_batch(9, 1, TextureFilter::Nearest)];
    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(1),
            &first,
            first.len(),
            &policy(),
            &mut scratch,
        )
        .expect("first plan");
    let key = match &plan.actions()[0] {
        TextureAction::CreateAndUpload { key, .. } => *key,
        action => panic!("unexpected action: {action:?}"),
    };
    let count = plan.all_actions_applied();
    drop(plan);
    residency.commit_applied_texture_actions(&scratch, count);
    residency.commit_planned_frame(&scratch);
    residency.discard_unapplied_texture_actions(&mut scratch);

    let second = [palette_batch(9, 2, TextureFilter::Nearest)];
    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(2),
            &second,
            second.len(),
            &policy(),
            &mut scratch,
        )
        .expect("second plan");
    assert!(matches!(
        &plan.actions()[0],
        TextureAction::UploadExisting {
            key: upload_key,
            ordinal,
            reason: TextureUploadReason::RevisionChanged,
            ..
        } if *upload_key == key && ordinal.get() == 0
    ));
}

/// A draw kept from an earlier frame can want an older revision than one
/// uploaded earlier in the frame; the newer texture serves it, since
/// textures that change in place only gain texels.
#[test]
fn a_texture_drawn_at_two_revisions_uploads_the_newest_before_its_first_draw() {
    // Draws kept from an earlier frame may want revision 1 while newer ones
    // want 2. Uploading 2 at the second draw would write into a texture the
    // frame already sampled (ADR 0071).
    let residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let batches = [
        palette_batch(9, 1, TextureFilter::Nearest),
        palette_batch(9, 2, TextureFilter::Nearest),
        palette_batch(9, 2, TextureFilter::Nearest),
        palette_batch(9, 1, TextureFilter::Nearest),
    ];

    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(1),
            &batches,
            batches.len(),
            &policy(),
            &mut scratch,
        )
        .expect("plan");
    let uploads = plan
        .actions()
        .iter()
        .filter_map(|action| match action {
            TextureAction::CreateAndUpload {
                ordinal, upload, ..
            }
            | TextureAction::UploadExisting {
                ordinal, upload, ..
            } => Some((ordinal.get(), upload.revision())),
            _ => None,
        })
        .collect::<Vec<_>>();

    assert_eq!(uploads, vec![(0, TextureRevision::Version(2))]);
}

#[test]
fn alternating_filters_emit_ordered_sampler_actions_without_uploads() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let first = [image_batch(7, TextureFilter::Nearest)];
    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(1),
            &first,
            first.len(),
            &policy(),
            &mut scratch,
        )
        .expect("first plan");
    let count = plan.all_actions_applied();
    drop(plan);
    residency.commit_applied_texture_actions(&scratch, count);
    residency.commit_planned_frame(&scratch);
    residency.discard_unapplied_texture_actions(&mut scratch);

    let batches = [
        image_batch(7, TextureFilter::Nearest),
        image_batch(7, TextureFilter::Linear),
        image_batch(7, TextureFilter::Nearest),
    ];
    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(2),
            &batches,
            batches.len(),
            &policy(),
            &mut scratch,
        )
        .expect("filter plan");
    let sampler_ordinals = plan
        .actions()
        .iter()
        .filter_map(|action| match action {
            TextureAction::SetSampler {
                ordinal, sampler, ..
            } => Some((ordinal.get(), sampler.filter())),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        sampler_ordinals,
        vec![(1, TextureFilter::Linear), (2, TextureFilter::Nearest)]
    );
    assert_eq!(plan.stats().uploads.planned_uploads, 0);
}

/// A policy keeping `bytes` resident; each 2x2 RGBA test image is 16 bytes.
fn budget_policy(bytes: u64) -> TextureResidencyPolicy {
    TextureResidencyPolicy::new(TextureResidentBudget::bytes(bytes))
}

/// Plan, apply, and commit a whole frame; returns the keys it deleted.
fn run_frame(
    residency: &mut TextureResidency,
    scratch: &mut TextureResidencyScratch,
    frame: u64,
    batches: &[Batch],
    policy: &TextureResidencyPolicy,
) -> Vec<ResidentTextureKey> {
    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(frame),
            batches,
            batches.len(),
            policy,
            scratch,
        )
        .expect("plan");
    let deleted = plan
        .actions()
        .iter()
        .filter_map(|action| match action {
            TextureAction::DeleteResident { key } => Some(*key),
            _ => None,
        })
        .collect();
    let count = plan.all_actions_applied();
    drop(plan);
    residency.commit_applied_texture_actions(scratch, count);
    residency.commit_planned_frame(scratch);
    residency.discard_unapplied_texture_actions(scratch);
    deleted
}

fn image_key(id: u64) -> ResidentTextureKey {
    ResidentTextureKey::new(TextureIdentity::Image { id })
}

#[test]
fn unused_residents_stay_until_the_budget_needs_their_bytes() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let policy = budget_policy(32);
    let a = image_batch(1, TextureFilter::Nearest);
    let b = image_batch(2, TextureFilter::Nearest);
    let c = image_batch(3, TextureFilter::Nearest);

    run_frame(&mut residency, &mut scratch, 1, &[a, b], &policy);
    // Unused for many frames, but within the budget: nothing is deleted.
    for frame in 2..10 {
        assert!(run_frame(&mut residency, &mut scratch, frame, &[], &policy).is_empty());
    }
    assert_eq!(residency.resident_count(), 2);

    // A third texture needs 16 more bytes, so one unused texture goes.
    let deleted = run_frame(&mut residency, &mut scratch, 10, &[c], &policy);
    assert_eq!(deleted.len(), 1);
    assert_eq!(residency.resident_count(), 2);
    assert!(residency.contains(image_key(3)));
}

#[test]
fn the_least_recently_drawn_texture_is_evicted_first() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let policy = budget_policy(32);

    run_frame(
        &mut residency,
        &mut scratch,
        1,
        &[image_batch(1, TextureFilter::Nearest)],
        &policy,
    );
    run_frame(
        &mut residency,
        &mut scratch,
        2,
        &[image_batch(2, TextureFilter::Nearest)],
        &policy,
    );
    // Drawing 1 again makes 2 the least recently drawn.
    run_frame(
        &mut residency,
        &mut scratch,
        3,
        &[image_batch(1, TextureFilter::Nearest)],
        &policy,
    );
    let deleted = run_frame(
        &mut residency,
        &mut scratch,
        4,
        &[image_batch(3, TextureFilter::Nearest)],
        &policy,
    );

    assert_eq!(deleted, [image_key(2)]);
}

#[test]
fn textures_drawn_this_frame_are_never_evicted() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let policy = budget_policy(0);
    let batches = [
        image_batch(1, TextureFilter::Nearest),
        image_batch(2, TextureFilter::Nearest),
    ];

    assert!(run_frame(&mut residency, &mut scratch, 1, &batches, &policy).is_empty());
    assert!(run_frame(&mut residency, &mut scratch, 2, &batches, &policy).is_empty());
    assert_eq!(residency.resident_count(), 2);
    // Once unused, both exceed the empty budget.
    assert_eq!(
        run_frame(&mut residency, &mut scratch, 3, &[], &policy).len(),
        2
    );
}

#[test]
fn resident_bytes_count_index_textures_at_one_byte_per_texel() {
    let residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let indexed = batch(
        BatchTexture::Indexed {
            indices: engine_core::IndexTextureSnapshot {
                changes: Default::default(),
                id: 9,
                revision: 0,
                width: 4,
                height: 4,
                indices: vec![0u8; 16].into(),
            },
            palette: engine_core::PalettePageTexture {
                changes: Default::default(),
                id: 10,
                revision: 0,
                pixels: Arc::from(vec![0u8; 256 * 256 * 4].into_boxed_slice()),
                solid_rows: Default::default(),
            },
        },
        TextureFilter::Nearest,
    );

    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(1),
            &[indexed],
            1,
            &TextureResidencyPolicy::new(TextureResidentBudget::unlimited()),
            &mut scratch,
        )
        .expect("plan");

    assert_eq!(plan.stats().resident_bytes, 16 + 256 * 256 * 4);
}

#[test]
fn non_monotonic_committed_drawable_frames_are_rejected() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let batches = [image_batch(7, TextureFilter::Nearest)];

    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(2),
            &batches,
            batches.len(),
            &policy(),
            &mut scratch,
        )
        .expect("plan");
    let count = plan.all_actions_applied();
    drop(plan);
    residency.commit_applied_texture_actions(&scratch, count);
    residency.commit_planned_frame(&scratch);
    residency.discard_unapplied_texture_actions(&mut scratch);

    let error = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(2),
            &batches,
            batches.len(),
            &policy(),
            &mut scratch,
        )
        .expect_err("same drawable frame should be rejected");
    assert!(error
        .downcast_ref::<GlPlanError>()
        .is_some_and(|error| { matches!(error, GlPlanError::InvalidFrameOrder(_)) }));
}

#[test]
fn delete_actions_commit_per_successful_backend_delete() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let batches = [image_batch(7, TextureFilter::Nearest)];

    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(1),
            &batches,
            batches.len(),
            &policy(),
            &mut scratch,
        )
        .expect("plan");
    let key = plan.actions()[0].key().expect("created key");
    let count = plan.all_actions_applied();
    drop(plan);
    residency.commit_applied_texture_actions(&scratch, count);
    residency.commit_planned_frame(&scratch);
    residency.discard_unapplied_texture_actions(&mut scratch);

    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(2),
            &[],
            0,
            &budget_policy(0),
            &mut scratch,
        )
        .expect("delete plan");
    assert!(matches!(
        plan.actions(),
        [TextureAction::DeleteResident { .. }]
    ));
    drop(plan);
    residency.commit_applied_texture_actions(&scratch, AppliedTextureActionPrefix::none());
    residency.discard_unapplied_texture_actions(&mut scratch);
    assert!(residency.contains(key));

    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(3),
            &[],
            0,
            &budget_policy(0),
            &mut scratch,
        )
        .expect("delete retry");
    let count = plan.all_actions_applied();
    drop(plan);
    residency.commit_applied_texture_actions(&scratch, count);
    residency.discard_unapplied_texture_actions(&mut scratch);
    assert!(!residency.contains(key));
}

#[test]
fn skipped_surface_does_not_age_residents() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let batches = [image_batch(7, TextureFilter::Nearest)];

    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(1),
            &batches,
            batches.len(),
            &policy(),
            &mut scratch,
        )
        .expect("first plan");
    let count = plan.all_actions_applied();
    drop(plan);
    residency.commit_applied_texture_actions(&scratch, count);
    residency.commit_planned_frame(&scratch);
    residency.discard_unapplied_texture_actions(&mut scratch);

    for _ in 0..10 {
        residency.skip_surface_unavailable(&mut scratch);
    }

    let plan = residency
        .plan_drawable_batch_frame_into(DrawableFrameIndex::new(2), &[], 0, &policy(), &mut scratch)
        .expect("post skip");
    assert!(plan.actions().is_empty());
}

#[test]
fn applied_upload_commits_even_when_later_draw_fails() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let batches = [image_batch(7, TextureFilter::Nearest)];

    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(1),
            &batches,
            batches.len(),
            &policy(),
            &mut scratch,
        )
        .expect("plan");
    assert!(plan.actions().len() >= 2);
    let applied = plan.applied_prefix(1);
    drop(plan);
    residency.commit_applied_texture_actions(&scratch, applied);
    residency.discard_unapplied_texture_actions(&mut scratch);

    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(2),
            &batches,
            batches.len(),
            &policy(),
            &mut scratch,
        )
        .expect("retry plan");
    assert!(!matches!(
        plan.actions().first(),
        Some(TextureAction::CreateAndUpload { .. })
    ));
    assert!(plan
        .actions()
        .iter()
        .any(|action| matches!(action, TextureAction::SetSampler { .. })));
}

#[test]
fn context_loss_forget_forces_recreate_upload() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let batches = [image_batch(7, TextureFilter::Nearest)];

    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(1),
            &batches,
            batches.len(),
            &policy(),
            &mut scratch,
        )
        .expect("plan");
    let count = plan.all_actions_applied();
    drop(plan);
    residency.commit_applied_texture_actions(&scratch, count);
    residency.commit_planned_frame(&scratch);
    residency.discard_unapplied_texture_actions(&mut scratch);
    assert_eq!(residency.resident_count(), 1);

    residency.forget_all_after_context_loss(&mut scratch);
    assert_eq!(residency.resident_count(), 0);

    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(2),
            &batches,
            batches.len(),
            &policy(),
            &mut scratch,
        )
        .expect("after reset");
    assert!(matches!(
        &plan.actions()[0],
        TextureAction::CreateAndUpload {
            reason: TextureUploadReason::ResetRebuild,
            ..
        }
    ));
}

#[test]
fn reset_rebuild_reason_survives_empty_drawable_frame() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let batches = [image_batch(7, TextureFilter::Nearest)];

    residency.forget_all_after_context_loss(&mut scratch);
    let empty = residency
        .plan_drawable_batch_frame_into(DrawableFrameIndex::new(1), &[], 0, &policy(), &mut scratch)
        .expect("empty reset frame");
    assert!(empty.actions().is_empty());
    drop(empty);
    residency.commit_planned_frame(&scratch);
    residency.discard_unapplied_texture_actions(&mut scratch);

    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(2),
            &batches,
            batches.len(),
            &policy(),
            &mut scratch,
        )
        .expect("post-reset texture");
    assert_eq!(plan.stats().uploads.reset_rebuild_uploads, 1);
    assert!(matches!(
        &plan.actions()[0],
        TextureAction::CreateAndUpload {
            reason: TextureUploadReason::ResetRebuild,
            ..
        }
    ));
}

#[test]
fn scratch_clear_releases_upload_payloads() {
    let residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let pixels: Arc<[u8]> = Arc::from(vec![255; 16].into_boxed_slice());
    let texture = BatchTexture::Image(ImageSnapshot {
        changes: Default::default(),
        id: 11,
        revision: 0,
        width: 2,
        height: 2,
        pixels: pixels.clone().into(),
    });
    let batches = [batch(texture, TextureFilter::Nearest)];

    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(1),
            &batches,
            batches.len(),
            &policy(),
            &mut scratch,
        )
        .expect("plan");
    assert!(Arc::strong_count(&pixels) > 2);
    drop(plan);
    scratch.clear();
    assert_eq!(Arc::strong_count(&pixels), 2);
}

#[test]
fn warmed_stable_same_texture_scene_plans_without_allocations() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::with_capacities(
        TextureResidencyScratchCapacities::for_batches(10_000),
    )
    .expect("scratch reserve");
    let batches = (0..10_000)
        .map(|_| image_batch(7, TextureFilter::Nearest))
        .collect::<Vec<_>>();

    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(1),
            &batches,
            batches.len(),
            &policy(),
            &mut scratch,
        )
        .expect("warm plan");
    let count = plan.all_actions_applied();
    drop(plan);
    residency.commit_applied_texture_actions(&scratch, count);
    residency.commit_planned_frame(&scratch);
    residency.discard_unapplied_texture_actions(&mut scratch);

    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(2),
            &batches,
            batches.len(),
            &policy(),
            &mut scratch,
        )
        .expect("stable warmup");
    assert!(plan.actions().is_empty());
    drop(plan);
    residency.commit_planned_frame(&scratch);
    residency.discard_unapplied_texture_actions(&mut scratch);

    let allocations = count_allocations(|| {
        let plan = residency
            .plan_drawable_batch_frame_into(
                DrawableFrameIndex::new(3),
                &batches,
                batches.len(),
                &policy(),
                &mut scratch,
            )
            .expect("stable plan");
        assert!(plan.actions().is_empty());
    });
    assert_eq!(allocations, 0);
}

#[test]
fn warmed_alternating_filter_scene_plans_without_allocations() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::with_capacities(
        TextureResidencyScratchCapacities::for_batches(1_000),
    )
    .expect("scratch reserve");
    let batches = (0..1_000)
        .map(|index| {
            let filter = if index % 2 == 0 {
                TextureFilter::Nearest
            } else {
                TextureFilter::Linear
            };
            image_batch(7, filter)
        })
        .collect::<Vec<_>>();

    let warm = [image_batch(7, TextureFilter::Nearest)];
    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(1),
            &warm,
            warm.len(),
            &policy(),
            &mut scratch,
        )
        .expect("warm plan");
    let count = plan.all_actions_applied();
    drop(plan);
    residency.commit_applied_texture_actions(&scratch, count);
    residency.commit_planned_frame(&scratch);
    residency.discard_unapplied_texture_actions(&mut scratch);

    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(2),
            &batches,
            batches.len(),
            &policy(),
            &mut scratch,
        )
        .expect("alternating warmup");
    let count = plan.all_actions_applied();
    drop(plan);
    residency.commit_applied_texture_actions(&scratch, count);
    residency.commit_planned_frame(&scratch);
    residency.discard_unapplied_texture_actions(&mut scratch);

    let allocations = count_allocations(|| {
        let plan = residency
            .plan_drawable_batch_frame_into(
                DrawableFrameIndex::new(3),
                &batches,
                batches.len(),
                &policy(),
                &mut scratch,
            )
            .expect("alternating plan");
        assert_eq!(plan.stats().sampler_updates, 1000);
    });
    assert_eq!(allocations, 0);
}

#[test]
fn many_texture_eviction_frame_uses_retained_scratch() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::with_capacities(
        TextureResidencyScratchCapacities::for_frame(1_000, 1_000),
    )
    .expect("scratch reserve");
    let batches = (0..1_000)
        .map(|index| image_batch(index, TextureFilter::Nearest))
        .collect::<Vec<_>>();

    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(1),
            &batches,
            batches.len(),
            &policy(),
            &mut scratch,
        )
        .expect("resident plan");
    let count = plan.all_actions_applied();
    drop(plan);
    residency.commit_applied_texture_actions(&scratch, count);
    residency.commit_planned_frame(&scratch);
    residency.discard_unapplied_texture_actions(&mut scratch);

    let allocations = count_allocations(|| {
        let plan = residency
            .plan_drawable_batch_frame_into(
                DrawableFrameIndex::new(2),
                &[],
                0,
                &budget_policy(0),
                &mut scratch,
            )
            .expect("eviction plan");
        assert_eq!(plan.stats().evicted_count, 1_000);
        assert_eq!(plan.stats().delete_actions, 1_000);
    });
    assert_eq!(allocations, 0);
}

#[test]
fn a_frame_that_frees_a_texture_uploads_another_before_its_draw() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(1),
            &[image_batch(7, TextureFilter::Nearest)],
            1,
            &policy(),
            &mut scratch,
        )
        .expect("upload plan");
    let applied = plan.all_actions_applied();
    drop(plan);
    residency.commit_applied_texture_actions(&scratch, applied);
    residency.commit_planned_frame(&scratch);

    residency.queue_released_textures(&[7]);
    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(2),
            &[image_batch(8, TextureFilter::Nearest)],
            1,
            &policy(),
            &mut scratch,
        )
        .expect("plan");
    // Hosts apply actions in order up to a draw, stopping at one with no use
    // ordinal: the delete must not stand before the upload the draw needs.
    let actions = plan.actions();
    assert!(matches!(actions[0], TextureAction::CreateAndUpload { .. }));
    assert!(matches!(
        actions.last(),
        Some(TextureAction::DeleteResident { key }) if *key == image_key(7)
    ));
}

#[test]
fn released_textures_are_deleted_in_the_next_frame_until_applied() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let key = ResidentTextureKey::new(TextureIdentity::Image { id: 7 });
    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(1),
            &[image_batch(7, TextureFilter::Nearest)],
            1,
            &policy(),
            &mut scratch,
        )
        .expect("upload plan");
    let applied = plan.all_actions_applied();
    drop(plan);
    residency.commit_applied_texture_actions(&scratch, applied);
    residency.commit_planned_frame(&scratch);

    // An id that was never resident is ignored.
    residency.queue_released_textures(&[7, 99]);
    for frame in [2, 3] {
        let plan = residency
            .plan_drawable_batch_frame_into(
                DrawableFrameIndex::new(frame),
                &[],
                0,
                &policy(),
                &mut scratch,
            )
            .expect("release plan");
        assert!(matches!(
            plan.actions(),
            [TextureAction::DeleteResident { key: deleted }] if *deleted == key
        ));
        // Frame 2 applies nothing, so frame 3 plans the delete again.
        if frame == 3 {
            let applied = plan.all_actions_applied();
            drop(plan);
            residency.commit_applied_texture_actions(&scratch, applied);
        }
    }
    assert!(!residency.contains(key));
    let plan = residency
        .plan_drawable_batch_frame_into(DrawableFrameIndex::new(4), &[], 0, &policy(), &mut scratch)
        .expect("empty plan");
    assert!(plan.actions().is_empty());
}

#[test]
fn an_unloaded_fonts_pages_are_deleted_and_another_fonts_stay() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let font_page = |font_id, page_id| bitmap_batch(font_id, page_id, 1, TextureFilter::Nearest);
    let glyph_page = 9;
    let batches = [
        font_page(7, 0),
        font_page(7, 1),
        font_page(8, 0),
        glyph_batch(glyph_page, 1, TextureFilter::Nearest),
    ];
    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(1),
            &batches,
            batches.len(),
            &policy(),
            &mut scratch,
        )
        .expect("upload plan");
    let applied = plan.all_actions_applied();
    drop(plan);
    residency.commit_applied_texture_actions(&scratch, applied);
    residency.commit_planned_frame(&scratch);

    residency.queue_released_textures(&[7, glyph_page]);
    let plan = residency
        .plan_drawable_batch_frame_into(DrawableFrameIndex::new(2), &[], 0, &policy(), &mut scratch)
        .expect("release plan");
    let applied = plan.all_actions_applied();
    drop(plan);
    residency.commit_applied_texture_actions(&scratch, applied);
    let held = |identity| residency.contains(ResidentTextureKey::new(identity));
    assert!(!held(TextureIdentity::BitmapFontPage {
        font_id: 7,
        page_id: 0
    }));
    assert!(!held(TextureIdentity::BitmapFontPage {
        font_id: 7,
        page_id: 1
    }));
    assert!(!held(TextureIdentity::GlyphAtlas { id: glyph_page }));
    assert!(held(TextureIdentity::BitmapFontPage {
        font_id: 8,
        page_id: 0
    }));
}

#[test]
fn a_drawn_texture_takes_its_prewarm_revision_with_it_whatever_the_budget() {
    // The frame draws revision 1 and prewarms revision 2 of one texture.
    // Waiting with revision 2 would write it into the texture once this
    // frame has sampled it (ADR 0071), so it goes now, before the draw.
    let residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let batches = [
        glyph_batch(9, 1, TextureFilter::Nearest),
        glyph_batch(9, 2, TextureFilter::Nearest),
    ];
    let policy = policy().with_upload_budget(TextureUploadBudget::bytes_per_frame(0));
    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(1),
            &batches,
            1,
            &policy,
            &mut scratch,
        )
        .expect("plan");
    let uploads = plan
        .actions()
        .iter()
        .filter_map(|action| match action {
            TextureAction::CreateAndUpload {
                ordinal, upload, ..
            } => Some((ordinal.get(), upload.revision())),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(uploads, vec![(0, TextureRevision::Version(2))]);
    assert_eq!(plan.stats().uploads.deferred_uploads, 0);
    drop(plan);
    let sampled: Vec<u64> = scratch.sampled_texture_ids().collect();
    assert_eq!(sampled, [9]);
}
