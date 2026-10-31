//! Integration-style tests for the test-only semantic GL recorder.
//!
//! These scenarios compose real batch, submission, buffer, texture residency,
//! state, layout, and capability plans while keeping assertions at semantic
//! intent level. The recorder log never stores texture pixels or backend calls;
//! tests explicitly commit or discard planner side effects after recording.

use std::sync::Arc;

use engine_core::{BlendMode, TextureFilter, TextureWrap};

use super::*;
use crate::test_support::{
    batch_frame, bitmap_quad, blended_state, drawable_target, drawable_target_with_intent,
    glyph_quad, image_quad, image_quad_with, image_quad_with_pixels, letterboxed_target, mesh,
    outside_clip_state, revisioned_quad, visible_clip_state,
};
use crate::{
    BufferCapacityState, BufferKind, DrawableFrameIndex, FramebufferIntent, GlCapabilities,
    GlClearColor, GlLimits, GlPlanError, LibretroGlContext, ScissorCommand, ShaderDialect,
    ShaderSupport, SubmissionCaps, SubmissionPlanner, SubmissionScratch, TextureCaps,
    TextureResidency, TextureResidencyPolicy, TextureResidencyScratch, TextureUploadReason,
    VertexSemantic,
};

mod failure_lifecycle;
mod frame_flow;
mod payload_retention;
mod startup_layout;
mod stress_counts;

fn plan_submission<'a>(
    frame: &crate::BatchFrame,
    capacity: &BufferCapacityState,
    scratch: &'a mut SubmissionScratch,
) -> crate::SubmissionPlan<'a> {
    SubmissionPlanner::new()
        .plan_frame_into(
            drawable_target(100, 100),
            GlClearColor::rgba(0.1, 0.2, 0.3, 1.0),
            frame,
            capacity,
            scratch,
        )
        .expect("submission plan")
}

fn plan_submission_for_target<'a>(
    target: crate::GlFrameTarget,
    frame: &crate::BatchFrame,
    capacity: &BufferCapacityState,
    scratch: &'a mut SubmissionScratch,
) -> crate::SubmissionPlan<'a> {
    SubmissionPlanner::new()
        .plan_frame_into(
            target,
            GlClearColor::rgba(0.1, 0.2, 0.3, 1.0),
            frame,
            capacity,
            scratch,
        )
        .expect("submission plan")
}

fn plan_textures<'a>(
    residency: &TextureResidency,
    drawable_frame: u64,
    frame: &crate::BatchFrame,
    submission: &crate::SubmissionPlan<'_>,
    scratch: &'a mut TextureResidencyScratch,
) -> crate::TextureActionPlan<'a> {
    plan_textures_with_policy(
        residency,
        drawable_frame,
        frame,
        submission,
        scratch,
        &TextureResidencyPolicy::default(),
    )
}

fn plan_textures_with_policy<'a>(
    residency: &TextureResidency,
    drawable_frame: u64,
    frame: &crate::BatchFrame,
    submission: &crate::SubmissionPlan<'_>,
    scratch: &'a mut TextureResidencyScratch,
    policy: &TextureResidencyPolicy,
) -> crate::TextureActionPlan<'a> {
    residency
        .plan_submission_drawable_batches_into(
            DrawableFrameIndex::new(drawable_frame),
            frame.batches(),
            submission.drawable_batches(),
            policy,
            scratch,
        )
        .expect("texture plan")
}

fn commit_buffer_prefix(
    capacity: &mut BufferCapacityState,
    submission: &crate::SubmissionPlan<'_>,
    prefix: AppliedBufferActionPrefix,
) {
    capacity.commit_applied_buffer_actions(submission.buffer_upload_plan().actions(), prefix);
}

fn commit_texture_prefix_and_planned_frame(
    residency: &mut TextureResidency,
    scratch: &mut TextureResidencyScratch,
    prefix: AppliedTextureActionPrefix,
) {
    residency.commit_applied_texture_actions(scratch, prefix);
    residency.commit_planned_frame(scratch);
    residency.discard_unapplied_texture_actions(scratch);
}

fn commit_texture_prefix_and_discard(
    residency: &mut TextureResidency,
    scratch: &mut TextureResidencyScratch,
    prefix: AppliedTextureActionPrefix,
) {
    residency.commit_applied_texture_actions(scratch, prefix);
    residency.discard_unapplied_texture_actions(scratch);
}

fn discard_texture_plan(residency: &mut TextureResidency, scratch: &mut TextureResidencyScratch) {
    residency.discard_unapplied_texture_actions(scratch);
}

fn commit_planned_texture_frame(
    residency: &mut TextureResidency,
    scratch: &mut TextureResidencyScratch,
) {
    residency.commit_planned_frame(scratch);
    residency.discard_unapplied_texture_actions(scratch);
}

fn texture_events(frame: &RecordedFrame) -> Vec<RecordedTextureEvent> {
    frame
        .events
        .iter()
        .filter_map(|event| match event {
            RecordedEvent::Texture(texture) => Some(*texture),
            _ => None,
        })
        .collect()
}

fn event_index<F>(frame: &RecordedFrame, predicate: F) -> usize
where
    F: FnMut(&RecordedEvent) -> bool,
{
    frame
        .events
        .iter()
        .position(predicate)
        .expect("event present")
}

fn record_counts_for_primitives(
    primitives: &[engine_core::RenderPrimitive],
    drawable_frame: u64,
    recorder: &mut SemanticRecorder,
    submission_scratch: &mut SubmissionScratch,
    texture_scratch: &mut TextureResidencyScratch,
) -> RecordedCounts {
    let frame = batch_frame(primitives);
    let capacity = BufferCapacityState::new();
    let residency = TextureResidency::new();
    let submission = plan_submission(&frame, &capacity, submission_scratch);
    let textures = plan_textures(
        &residency,
        drawable_frame,
        &frame,
        &submission,
        texture_scratch,
    );
    let application = recorder.record_frame_application(&submission, &textures, None);
    application.frame.counts()
}
