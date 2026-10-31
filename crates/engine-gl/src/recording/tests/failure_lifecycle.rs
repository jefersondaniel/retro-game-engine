//! Recorder scenarios for explicit side-effect boundaries and lifecycle events.
//!
//! These tests cover partial application, commit/discard behavior, skipped
//! surfaces, context loss, grace pruning, valid-context destroy, and buffer
//! mirror cleanup. Ordinary happy-path ordering lives in `frame_flow`.

use super::*;

#[test]
fn partial_failures_return_prefixes_and_leave_commits_explicit() {
    let primitives = [image_quad(7, 0.0)];
    let frame = batch_frame(&primitives);
    let mut capacity = BufferCapacityState::new();
    let mut residency = TextureResidency::new();
    let mut recorder = SemanticRecorder::new();
    let mut submission_scratch = SubmissionScratch::default();
    let mut texture_scratch = TextureResidencyScratch::default();

    let submission = plan_submission(&frame, &capacity, &mut submission_scratch);
    let textures = plan_textures(&residency, 1, &frame, &submission, &mut texture_scratch);
    let buffer_failure = recorder.record_frame_application(
        &submission,
        &textures,
        Some(FailurePoint::BeforeBufferAction(2)),
    );
    assert_eq!(
        buffer_failure.failure,
        Some(FailurePoint::BeforeBufferAction(2))
    );
    assert_eq!(buffer_failure.applied_buffers.get(), 2);
    commit_buffer_prefix(&mut capacity, &submission, buffer_failure.applied_buffers);
    assert!(capacity.vertex_capacity().get() > 0);
    assert!(capacity.index_capacity().get() > 0);
    drop(textures);
    discard_texture_plan(&mut residency, &mut texture_scratch);
    drop(submission);

    let submission = plan_submission(&frame, &capacity, &mut submission_scratch);
    assert_eq!(submission.buffer_upload_plan().stats().grow_actions, 0);
    let textures = plan_textures(&residency, 2, &frame, &submission, &mut texture_scratch);
    let texture_failure = recorder.record_frame_application(
        &submission,
        &textures,
        Some(FailurePoint::BeforeTextureOrdinal(
            crate::TextureUseOrdinal::new(0),
        )),
    );
    assert_eq!(texture_failure.applied_textures.get(), 0);
    drop(textures);
    commit_texture_prefix_and_discard(
        &mut residency,
        &mut texture_scratch,
        texture_failure.applied_textures,
    );
    drop(submission);

    let submission = plan_submission(&frame, &capacity, &mut submission_scratch);
    let retry_textures = plan_textures(&residency, 3, &frame, &submission, &mut texture_scratch);
    assert!(retry_textures
        .actions()
        .iter()
        .any(|action| matches!(action, crate::TextureAction::CreateAndUpload { .. })));
    let retry = recorder.record_frame_application(&submission, &retry_textures, None);
    drop(retry_textures);
    commit_texture_prefix_and_planned_frame(
        &mut residency,
        &mut texture_scratch,
        retry.applied_textures,
    );
    drop(submission);

    let new_texture = [image_quad(99, 0.0)];
    let new_frame = batch_frame(&new_texture);
    let submission = plan_submission(&new_frame, &capacity, &mut submission_scratch);
    let textures = plan_textures(&residency, 4, &new_frame, &submission, &mut texture_scratch);
    let draw_failure = recorder.record_frame_application(
        &submission,
        &textures,
        Some(FailurePoint::BeforeDraw(crate::DrawOrdinal::new(0))),
    );
    assert_eq!(
        draw_failure.failure,
        Some(FailurePoint::BeforeDraw(crate::DrawOrdinal::new(0)))
    );
    assert!(draw_failure.applied_textures.get() >= 2);
    drop(textures);
    commit_texture_prefix_and_discard(
        &mut residency,
        &mut texture_scratch,
        draw_failure.applied_textures,
    );
    drop(submission);

    let submission = plan_submission(&new_frame, &capacity, &mut submission_scratch);
    let textures = plan_textures(&residency, 5, &new_frame, &submission, &mut texture_scratch);
    assert!(!textures
        .actions()
        .iter()
        .any(|action| { matches!(action, crate::TextureAction::CreateAndUpload { .. }) }));
}

#[test]
fn surface_unavailable_records_empty_frame_without_aging_or_mutating_mirrors() {
    let primitives = [image_quad(7, 0.0)];
    let frame = batch_frame(&primitives);
    let mut capacity = BufferCapacityState::new();
    let mut residency = TextureResidency::new();
    let mut recorder = SemanticRecorder::new();
    let mut submission_scratch = SubmissionScratch::default();
    let mut texture_scratch = TextureResidencyScratch::default();

    let submission = plan_submission(&frame, &capacity, &mut submission_scratch);
    let textures = plan_textures(&residency, 1, &frame, &submission, &mut texture_scratch);
    let first = recorder.record_frame_application(&submission, &textures, None);
    commit_buffer_prefix(&mut capacity, &submission, first.applied_buffers);
    drop(textures);
    commit_texture_prefix_and_planned_frame(
        &mut residency,
        &mut texture_scratch,
        first.applied_textures,
    );
    drop(submission);
    let retained_capacity = capacity;

    let skipped_submission =
        SubmissionPlanner::new().skip_surface_unavailable(&mut submission_scratch);
    residency.skip_surface_unavailable(&mut texture_scratch);
    let skipped_record = recorder.record_surface_unavailable_skip();
    assert!(skipped_submission.commands().is_empty());
    assert!(skipped_submission.buffer_upload_plan().actions().is_empty());
    assert!(skipped_record.events.is_empty());
    assert_eq!(capacity, retained_capacity);

    let empty = batch_frame(&[]);
    let post_skip = plan_submission(&empty, &capacity, &mut submission_scratch);
    let post_textures = plan_textures(&residency, 2, &empty, &post_skip, &mut texture_scratch);
    assert!(
        post_textures.actions().is_empty(),
        "skipped frames must not age residency"
    );
}

#[test]
fn context_loss_forgets_sidecars_without_delete_then_recreates_on_next_use() {
    let primitives = [image_quad(7, 0.0)];
    let frame = batch_frame(&primitives);
    let mut capacity = BufferCapacityState::new();
    let mut residency = TextureResidency::new();
    let mut recorder = SemanticRecorder::new();
    let mut submission_scratch = SubmissionScratch::default();
    let mut texture_scratch = TextureResidencyScratch::default();

    let submission = plan_submission(&frame, &capacity, &mut submission_scratch);
    let textures = plan_textures(&residency, 1, &frame, &submission, &mut texture_scratch);
    let first = recorder.record_frame_application(&submission, &textures, None);
    commit_buffer_prefix(&mut capacity, &submission, first.applied_buffers);
    drop(textures);
    commit_texture_prefix_and_planned_frame(
        &mut residency,
        &mut texture_scratch,
        first.applied_textures,
    );
    drop(submission);

    residency.forget_all_after_context_loss(&mut texture_scratch);
    capacity.forget_after_context_loss();
    assert_eq!(residency.resident_count(), 0);
    assert_eq!(capacity, BufferCapacityState::new());
    assert!(!recorder
        .last_frame()
        .expect("warm frame")
        .events
        .iter()
        .any(|event| matches!(
            event,
            RecordedEvent::Texture(RecordedTextureEvent::DeleteResident { .. })
        )));

    let submission = plan_submission(&frame, &capacity, &mut submission_scratch);
    let textures = plan_textures(&residency, 2, &frame, &submission, &mut texture_scratch);
    let after_reset = recorder.record_frame_application(&submission, &textures, None);
    assert!(texture_events(&after_reset.frame).iter().any(|event| {
        matches!(
            event,
            RecordedTextureEvent::CreateUpload {
                reason: TextureUploadReason::ResetRebuild,
                ..
            }
        )
    }));
    assert!(after_reset.frame.counts().buffer_grows > 0);
}

#[test]
fn eviction_destroy_and_buffer_clear_record_only_successful_deletes() {
    let primitives = [image_quad(7, 0.0), image_quad(8, 2.0)];
    let frame = batch_frame(&primitives);
    let mut capacity = BufferCapacityState::new();
    let mut residency = TextureResidency::new();
    let mut recorder = SemanticRecorder::new();
    let mut submission_scratch = SubmissionScratch::default();
    let mut texture_scratch = TextureResidencyScratch::default();

    let submission = plan_submission(&frame, &capacity, &mut submission_scratch);
    let textures = plan_textures(&residency, 1, &frame, &submission, &mut texture_scratch);
    let first = recorder.record_frame_application(&submission, &textures, None);
    commit_buffer_prefix(&mut capacity, &submission, first.applied_buffers);
    drop(textures);
    commit_texture_prefix_and_planned_frame(
        &mut residency,
        &mut texture_scratch,
        first.applied_textures,
    );
    drop(submission);
    assert_eq!(residency.resident_count(), 2);

    // Unused textures stay within the default budget...
    let empty = batch_frame(&[]);
    for drawable in [2, 3] {
        let submission = plan_submission(&empty, &capacity, &mut submission_scratch);
        let textures = plan_textures(
            &residency,
            drawable,
            &empty,
            &submission,
            &mut texture_scratch,
        );
        assert!(textures.actions().is_empty());
        drop(textures);
        commit_planned_texture_frame(&mut residency, &mut texture_scratch);
    }
    // ...and are evicted once the budget has no room for them.
    let submission = plan_submission(&empty, &capacity, &mut submission_scratch);
    let textures = plan_textures_with_policy(
        &residency,
        4,
        &empty,
        &submission,
        &mut texture_scratch,
        &TextureResidencyPolicy::new(crate::TextureResidentBudget::bytes(0)),
    );
    let prune = recorder.record_frame_application(&submission, &textures, None);
    assert_eq!(prune.frame.counts().texture_deletes, 2);
    drop(textures);
    commit_texture_prefix_and_discard(&mut residency, &mut texture_scratch, prune.applied_textures);
    assert_eq!(residency.resident_count(), 0);

    let submission = plan_submission(&frame, &capacity, &mut submission_scratch);
    let textures = plan_textures(&residency, 5, &frame, &submission, &mut texture_scratch);
    let recreate = recorder.record_frame_application(&submission, &textures, None);
    drop(textures);
    commit_texture_prefix_and_planned_frame(
        &mut residency,
        &mut texture_scratch,
        recreate.applied_textures,
    );
    drop(submission);
    assert_eq!(residency.resident_count(), 2);

    let destroy = residency
        .plan_destroy_with_context_into(&mut texture_scratch)
        .expect("destroy plan");
    let partial_destroy = recorder
        .record_texture_plan_application(&destroy, Some(FailurePoint::BeforeTextureAction(1)));
    assert_eq!(partial_destroy.applied_textures.get(), 1);
    drop(destroy);
    commit_texture_prefix_and_discard(
        &mut residency,
        &mut texture_scratch,
        partial_destroy.applied_textures,
    );
    assert_eq!(residency.resident_count(), 1);
    assert!(capacity.vertex_capacity().get() > 0);
    assert!(capacity.index_capacity().get() > 0);

    let destroy = residency
        .plan_destroy_with_context_into(&mut texture_scratch)
        .expect("destroy retry");
    let final_destroy = recorder.record_texture_plan_application(&destroy, None);
    drop(destroy);
    commit_texture_prefix_and_discard(
        &mut residency,
        &mut texture_scratch,
        final_destroy.applied_textures,
    );
    capacity.clear_after_valid_context_destroy();
    assert_eq!(residency.resident_count(), 0);
    assert_eq!(capacity, BufferCapacityState::new());
}
