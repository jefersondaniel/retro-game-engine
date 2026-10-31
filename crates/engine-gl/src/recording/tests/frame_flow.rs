//! Drawable-frame recorder scenarios for ordinary submission flow.
//!
//! These tests verify semantic event ordering for frame setup, buffer uploads,
//! texture actions, draw commands, clipping, revision/filter changes, and target
//! changes. Failure paths and lifecycle cleanup live in `failure_lifecycle`.

use super::*;

#[test]
fn first_drawable_frame_records_semantic_order() {
    let primitives = [image_quad(7, 0.0)];
    let frame = batch_frame(&primitives);
    let capacity = BufferCapacityState::new();
    let mut submission_scratch = SubmissionScratch::default();
    let submission = plan_submission(&frame, &capacity, &mut submission_scratch);
    let residency = TextureResidency::new();
    let mut texture_scratch = TextureResidencyScratch::default();
    let textures = plan_textures(&residency, 1, &frame, &submission, &mut texture_scratch);

    let mut recorder = SemanticRecorder::new();
    let application = recorder.record_frame_application(&submission, &textures, None);
    let events = &application.frame.events;

    assert!(matches!(
        events[0],
        RecordedEvent::State(StateCommand::BindFramebuffer(
            FramebufferIntent::UseCurrentDrawable
        ))
    ));
    assert_eq!(
        events[1],
        RecordedEvent::State(StateCommand::Scissor(ScissorCommand::Disable))
    );
    assert!(matches!(
        events[2],
        RecordedEvent::State(StateCommand::ClearColor(_))
    ));
    assert!(matches!(
        events[3],
        RecordedEvent::State(StateCommand::Clear(_))
    ));
    assert!(matches!(
        events[4],
        RecordedEvent::State(StateCommand::Viewport(_))
    ));
    assert!(matches!(
        events[5],
        RecordedEvent::Buffer(crate::BufferAction::Grow {
            kind: BufferKind::Vertex,
            ..
        })
    ));
    assert!(matches!(
        events[8],
        RecordedEvent::Buffer(crate::BufferAction::UploadSubData {
            kind: BufferKind::Index,
            ..
        })
    ));
    let upload = event_index(
        &application.frame,
        |event| matches!(event, RecordedEvent::Texture(RecordedTextureEvent::CreateUpload { ordinal, reason: TextureUploadReason::FirstUse, .. }) if ordinal.get() == 0),
    );
    let sampler = event_index(
        &application.frame,
        |event| matches!(event, RecordedEvent::Texture(RecordedTextureEvent::SetSampler { ordinal, .. }) if ordinal.get() == 0),
    );
    let draw = event_index(
        &application.frame,
        |event| matches!(event, RecordedEvent::Draw(draw) if draw.draw_ordinal().get() == 0),
    );
    assert!(upload > 8, "texture upload follows buffer actions");
    assert!(upload < sampler && sampler < draw);
    assert_eq!(application.failure, None);
    assert_eq!(application.applied_buffers.get(), 4);
    assert_eq!(application.applied_textures.get(), 2);
}

#[test]
fn stable_second_frame_records_subdata_without_grow_or_reupload() {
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

    let submission = plan_submission(&frame, &capacity, &mut submission_scratch);
    let textures = plan_textures(&residency, 2, &frame, &submission, &mut texture_scratch);
    let second = recorder.record_frame_application(&submission, &textures, None);
    let counts = second.frame.counts();

    assert_eq!(counts.buffer_grows, 0);
    assert_eq!(
        second
            .frame
            .events
            .iter()
            .filter(|event| matches!(
                event,
                RecordedEvent::Buffer(crate::BufferAction::UploadSubData { .. })
            ))
            .count(),
        2
    );
    assert_eq!(counts.texture_uploads, 0);
    assert_eq!(counts.draw, 1);
    assert!(counts.state <= first.frame.counts().state);
}

#[test]
fn fully_clipped_batch_records_no_draw_or_texture_but_keeps_buffer_residual() {
    let primitives = (0..4)
        .map(|index| {
            image_quad_with(
                index + 1,
                index as f32 * 2.0,
                TextureFilter::Nearest,
                outside_clip_state(),
            )
        })
        .collect::<Vec<_>>();
    let frame = batch_frame(&primitives);
    let capacity = BufferCapacityState::new();
    let mut submission_scratch = SubmissionScratch::default();
    let submission = plan_submission(&frame, &capacity, &mut submission_scratch);
    let residency = TextureResidency::new();
    let mut texture_scratch = TextureResidencyScratch::default();
    let textures = plan_textures(&residency, 1, &frame, &submission, &mut texture_scratch);
    let mut recorder = SemanticRecorder::new();

    let application = recorder.record_frame_application(&submission, &textures, None);

    assert_eq!(application.frame.counts().draw, 0);
    assert_eq!(application.frame.counts().texture, 0);
    assert_eq!(
        submission.stats().culled_batches,
        frame.batches().len() as u32
    );
    assert_eq!(
        submission.buffer_upload_plan().stats().used.vertex.get(),
        (frame.vertices().len() * std::mem::size_of::<f32>()) as u64
    );
    assert_eq!(
        submission.buffer_upload_plan().stats().used.index.get(),
        (frame.indices().len() * std::mem::size_of::<u16>()) as u64
    );
}

#[test]
fn revision_and_filter_actions_precede_matching_draw_ordinals() {
    let warm_primitives = [revisioned_quad(9, 1, 0.0, TextureFilter::Nearest)];
    let warm_frame = batch_frame(&warm_primitives);
    let mut capacity = BufferCapacityState::new();
    let mut residency = TextureResidency::new();
    let mut recorder = SemanticRecorder::new();
    let mut submission_scratch = SubmissionScratch::default();
    let mut texture_scratch = TextureResidencyScratch::default();

    let warm_submission = plan_submission(&warm_frame, &capacity, &mut submission_scratch);
    let warm_textures = plan_textures(
        &residency,
        1,
        &warm_frame,
        &warm_submission,
        &mut texture_scratch,
    );
    let warm = recorder.record_frame_application(&warm_submission, &warm_textures, None);
    commit_buffer_prefix(&mut capacity, &warm_submission, warm.applied_buffers);
    drop(warm_textures);
    commit_texture_prefix_and_planned_frame(
        &mut residency,
        &mut texture_scratch,
        warm.applied_textures,
    );
    drop(warm_submission);

    let primitives = [
        revisioned_quad(9, 2, 0.0, TextureFilter::Nearest),
        revisioned_quad(9, 2, 2.0, TextureFilter::Linear),
    ];
    let frame = batch_frame(&primitives);
    let submission = plan_submission(&frame, &capacity, &mut submission_scratch);
    let textures = plan_textures(&residency, 2, &frame, &submission, &mut texture_scratch);
    let application = recorder.record_frame_application(&submission, &textures, None);

    let upload0 = event_index(
        &application.frame,
        |event| matches!(event, RecordedEvent::Texture(RecordedTextureEvent::UploadExisting { ordinal, reason: TextureUploadReason::RevisionChanged, .. }) if ordinal.get() == 0),
    );
    let draw0 = event_index(
        &application.frame,
        |event| matches!(event, RecordedEvent::Draw(draw) if draw.draw_ordinal().get() == 0),
    );
    let sampler1 = event_index(
        &application.frame,
        |event| matches!(event, RecordedEvent::Texture(RecordedTextureEvent::SetSampler { ordinal, sampler, .. }) if ordinal.get() == 1 && sampler.filter() == TextureFilter::Linear),
    );
    let draw1 = event_index(
        &application.frame,
        |event| matches!(event, RecordedEvent::Draw(draw) if draw.draw_ordinal().get() == 1),
    );

    assert!(upload0 < draw0);
    assert!(sampler1 < draw1);
}

#[test]
fn changing_frame_targets_record_current_target_state() {
    let primitives = [image_quad(7, 0.0)];
    let frame = batch_frame(&primitives);
    let capacity = BufferCapacityState::new();
    let residency = TextureResidency::new();
    let mut recorder = SemanticRecorder::new();
    let mut submission_scratch = SubmissionScratch::default();
    let mut texture_scratch = TextureResidencyScratch::default();

    let first_target =
        drawable_target_with_intent(100, 50, FramebufferIntent::DefaultDrawableSurface);
    let first_submission =
        plan_submission_for_target(first_target, &frame, &capacity, &mut submission_scratch);
    let first_textures = plan_textures(
        &residency,
        1,
        &frame,
        &first_submission,
        &mut texture_scratch,
    );
    let first = recorder.record_frame_application(&first_submission, &first_textures, None);
    drop(first_textures);
    drop(first_submission);

    let second_target = letterboxed_target(
        100,
        100,
        200,
        100,
        FramebufferIntent::FrontendCurrentDrawable,
    );
    let second_submission =
        plan_submission_for_target(second_target, &frame, &capacity, &mut submission_scratch);
    let second_textures = plan_textures(
        &residency,
        2,
        &frame,
        &second_submission,
        &mut texture_scratch,
    );
    let second = recorder.record_frame_application(&second_submission, &second_textures, None);

    assert!(matches!(
        first.frame.events[0],
        RecordedEvent::State(StateCommand::BindFramebuffer(
            FramebufferIntent::DefaultDrawableSurface
        ))
    ));
    assert!(matches!(
        second.frame.events[0],
        RecordedEvent::State(StateCommand::BindFramebuffer(
            FramebufferIntent::FrontendCurrentDrawable
        ))
    ));
    assert!(matches!(
        first.frame.events[4],
        RecordedEvent::State(StateCommand::Viewport(viewport)) if viewport.width == 100 && viewport.height == 50
    ));
    assert!(matches!(
        second.frame.events[4],
        RecordedEvent::State(StateCommand::Viewport(viewport)) if viewport.width == 100 && viewport.height == 100 && viewport.x == 50
    ));
}
