//! Texture residency identity, lifecycle, ordering, and scratch-regression tests.
//!
//! These tests keep residency policy coverage separate from batch geometry tests:
//! identity/revision conversion, ordered upload/sampler actions, drawable-frame
//! retention, context loss/delete behavior, payload cleanup, and allocation
//! reuse. If this grows further, split fixtures and lifecycle/allocation cases
//! into focused helpers before appending more scenarios.

use super::*;

use std::sync::Arc;

use engine_core::{
    BitmapFontPageTexture, GlyphAtlasTexture, ImageSnapshot, RenderPrimitiveState, TextureFilter,
    TextureWrap,
};

use crate::{allocation_counter::count_allocations, Batch, BatchKey, BatchTexture, SubmissionPath};

fn image_batch(id: u64, filter: TextureFilter) -> Batch {
    image_batch_with_identity(id, filter)
}

fn image_batch_with_identity(id: u64, filter: TextureFilter) -> Batch {
    batch(
        BatchTexture::Image(ImageSnapshot {
            id,
            width: 2,
            height: 2,
            pixels: Arc::from(vec![255; 16].into_boxed_slice()),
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
        .plan_drawable_batch_frame_into(DrawableFrameIndex::new(1), &first, &policy(), &mut scratch)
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

fn palette_batch(id: u64, revision: u64, filter: TextureFilter) -> Batch {
    batch(
        BatchTexture::PaletteVariant {
            snapshot: ImageSnapshot {
                id,
                width: 2,
                height: 2,
                pixels: Arc::from(vec![revision as u8; 16].into_boxed_slice()),
            },
            revision,
        },
        filter,
    )
}

fn glyph_batch(id: u64, version: u64, filter: TextureFilter) -> Batch {
    batch(
        BatchTexture::GlyphAtlas(GlyphAtlasTexture {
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
            wrap: TextureWrap::ClampToEdge,
            path: SubmissionPath::DynamicVertex,
            state: RenderPrimitiveState::default(),
        },
        texture,
        start_vertex: 0,
        vertex_count: 4,
        start_index: 0,
        index_count: 6,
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
        .plan_drawable_batch_frame_into(DrawableFrameIndex::new(1), &first, &policy(), &mut scratch)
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

#[test]
fn same_frame_revision_transitions_are_ordered_by_use_ordinal() {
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
            &policy(),
            &mut scratch,
        )
        .expect("plan");
    let upload_ordinals = plan
        .actions()
        .iter()
        .filter_map(|action| match action {
            TextureAction::CreateAndUpload { ordinal, .. }
            | TextureAction::UploadExisting { ordinal, .. } => Some(ordinal.get()),
            _ => None,
        })
        .collect::<Vec<_>>();

    assert_eq!(upload_ordinals, vec![0, 1, 3]);
}

#[test]
fn alternating_filters_emit_ordered_sampler_actions_without_uploads() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let first = [image_batch(7, TextureFilter::Nearest)];
    let plan = residency
        .plan_drawable_batch_frame_into(DrawableFrameIndex::new(1), &first, &policy(), &mut scratch)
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

#[test]
fn two_frame_grace_prunes_on_third_unused_drawable_frame() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let batches = [image_batch(7, TextureFilter::Nearest)];

    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(1),
            &batches,
            &policy(),
            &mut scratch,
        )
        .expect("first plan");
    let count = plan.all_actions_applied();
    drop(plan);
    residency.commit_applied_texture_actions(&scratch, count);
    residency.commit_planned_frame(&scratch);
    residency.discard_unapplied_texture_actions(&mut scratch);

    for frame in [2, 3] {
        let plan = residency
            .plan_drawable_batch_frame_into(
                DrawableFrameIndex::new(frame),
                &[],
                &policy(),
                &mut scratch,
            )
            .expect("grace plan");
        assert!(plan.actions().is_empty());
        drop(plan);
        residency.commit_planned_frame(&scratch);
        residency.discard_unapplied_texture_actions(&mut scratch);
    }

    let plan = residency
        .plan_drawable_batch_frame_into(DrawableFrameIndex::new(4), &[], &policy(), &mut scratch)
        .expect("prune plan");
    assert!(matches!(
        plan.actions(),
        [TextureAction::DeleteResident { .. }]
    ));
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

    for frame in [2, 3] {
        let plan = residency
            .plan_drawable_batch_frame_into(
                DrawableFrameIndex::new(frame),
                &[],
                &policy(),
                &mut scratch,
            )
            .expect("grace plan");
        drop(plan);
        residency.commit_planned_frame(&scratch);
        residency.discard_unapplied_texture_actions(&mut scratch);
    }
    let plan = residency
        .plan_drawable_batch_frame_into(DrawableFrameIndex::new(4), &[], &policy(), &mut scratch)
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
        .plan_drawable_batch_frame_into(DrawableFrameIndex::new(5), &[], &policy(), &mut scratch)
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
        .plan_drawable_batch_frame_into(DrawableFrameIndex::new(2), &[], &policy(), &mut scratch)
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
        .plan_drawable_batch_frame_into(DrawableFrameIndex::new(1), &[], &policy(), &mut scratch)
        .expect("empty reset frame");
    assert!(empty.actions().is_empty());
    drop(empty);
    residency.commit_planned_frame(&scratch);
    residency.discard_unapplied_texture_actions(&mut scratch);

    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(2),
            &batches,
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
        id: 11,
        width: 2,
        height: 2,
        pixels: pixels.clone(),
    });
    let batches = [batch(texture, TextureFilter::Nearest)];

    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(1),
            &batches,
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
        .plan_drawable_batch_frame_into(DrawableFrameIndex::new(1), &warm, &policy(), &mut scratch)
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
                &policy(),
                &mut scratch,
            )
            .expect("alternating plan");
        assert_eq!(plan.stats().sampler_updates, 1000);
    });
    assert_eq!(allocations, 0);
}

#[test]
fn many_texture_prune_frame_uses_retained_scratch() {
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
            &policy(),
            &mut scratch,
        )
        .expect("resident plan");
    let count = plan.all_actions_applied();
    drop(plan);
    residency.commit_applied_texture_actions(&scratch, count);
    residency.commit_planned_frame(&scratch);
    residency.discard_unapplied_texture_actions(&mut scratch);

    for frame in [2, 3] {
        let plan = residency
            .plan_drawable_batch_frame_into(
                DrawableFrameIndex::new(frame),
                &[],
                &policy(),
                &mut scratch,
            )
            .expect("grace plan");
        drop(plan);
        residency.commit_planned_frame(&scratch);
        residency.discard_unapplied_texture_actions(&mut scratch);
    }

    let allocations = count_allocations(|| {
        let plan = residency
            .plan_drawable_batch_frame_into(
                DrawableFrameIndex::new(4),
                &[],
                &policy(),
                &mut scratch,
            )
            .expect("prune plan");
        assert_eq!(plan.stats().expired_count, 1_000);
        assert_eq!(plan.stats().delete_actions, 1_000);
    });
    assert_eq!(allocations, 0);
}
