//! Submission target/state/buffer/draw planning tests.

#![allow(deprecated)]

use std::sync::Arc;

use engine_core::{
    uvec2, vec2, AtlasRegionRect, BlendMode, Color, ColorTransform, ImageSnapshot, ItemId,
    RenderClipRect, RenderMesh, RenderPrimitive, RenderPrimitiveState, RenderQuad, RenderTexture,
    RenderVertex, TextureFilter, TextureWrap, ViewportConfig,
};

use super::*;
use crate::allocation_counter::count_allocations;
use crate::{
    build_render_batches, AppliedBufferActionPrefix, BatchIndex, BlendEquation, BlendFactor,
    BufferAction, BufferKind, DrawableFrameIndex, FramebufferIntent, GlCapabilities, GlLimits,
    GlLogicalResolution, ScissorOrigin, TextureAction, TextureResidency, TextureResidencyPolicy,
    TextureResidencyScratch, TextureUseOrdinal,
};

fn target() -> GlFrameTarget {
    let fit = ViewportConfig::stretch(uvec2(100, 100)).fit_to_physical_output(uvec2(100, 100));
    GlFrameTarget::drawable(
        fit,
        GlLogicalResolution::new(100, 100),
        FramebufferIntent::UseCurrentDrawable,
        ScissorOrigin::UpperLeft,
    )
    .expect("drawable target")
}

fn frame_for(quads: Vec<RenderQuad>) -> BatchFrame {
    frame_for_primitives(quads.into_iter().map(RenderPrimitive::Quad).collect())
}

fn frame_for_primitives(primitives: Vec<RenderPrimitive>) -> BatchFrame {
    build_render_batches(&primitives, GlCapabilities::webgl1(GlLimits::baseline_2d()))
        .expect("batch frame")
}

fn quad(id: u64, x: f32, state: RenderPrimitiveState, _wrap: TextureWrap) -> RenderQuad {
    RenderQuad {
        item: ItemId::from_raw_for_tests(id),
        texture: RenderTexture::Image {
            snapshot: ImageSnapshot {
                id,
                width: 2,
                height: 2,
                pixels: Arc::from(vec![255; 16].into_boxed_slice()),
            },
            filter: TextureFilter::Nearest,
        },
        source_rect: AtlasRegionRect::new(0, 0, 2, 2).expect("rect"),
        positions: [
            vec2(x, 0.0),
            vec2(x + 2.0, 0.0),
            vec2(x, 2.0),
            vec2(x + 2.0, 2.0),
        ],
        color_mod: Color::WHITE,
        color_transform: ColorTransform::identity(),
        state,
    }
}

fn mesh(id: u64, x: f32, state: RenderPrimitiveState, wrap: TextureWrap) -> RenderMesh {
    RenderMesh {
        item: ItemId::from_raw_for_tests(id),
        texture: RenderTexture::Image {
            snapshot: ImageSnapshot {
                id,
                width: 2,
                height: 2,
                pixels: Arc::from(vec![255; 16].into_boxed_slice()),
            },
            filter: TextureFilter::Nearest,
        },
        wrap,
        vertices: vec![
            RenderVertex {
                position: vec2(x, 0.0),
                uv: vec2(0.0, 0.0),
                color: Color::WHITE,
                color_transform: ColorTransform::identity(),
            },
            RenderVertex {
                position: vec2(x + 2.0, 0.0),
                uv: vec2(1.0, 0.0),
                color: Color::WHITE,
                color_transform: ColorTransform::identity(),
            },
            RenderVertex {
                position: vec2(x, 2.0),
                uv: vec2(0.0, 1.0),
                color: Color::WHITE,
                color_transform: ColorTransform::identity(),
            },
            RenderVertex {
                position: vec2(x + 2.0, 2.0),
                uv: vec2(1.0, 1.0),
                color: Color::WHITE,
                color_transform: ColorTransform::identity(),
            },
        ],
        indices: vec![0, 1, 2, 2, 1, 3],
        state,
    }
}

fn plan<'a>(
    target: GlFrameTarget,
    frame: &BatchFrame,
    capacity: &BufferCapacityState,
    scratch: &'a mut SubmissionScratch,
) -> SubmissionPlan<'a> {
    SubmissionPlanner::new()
        .plan_frame_into(
            target,
            Color::rgba(0.1, 0.2, 0.3, 0.4).into(),
            frame,
            capacity,
            scratch,
        )
        .expect("submission plan")
}

#[test]
fn frame_target_distinguishes_unavailable_and_empty_content() {
    let zero_fit = ViewportConfig::stretch(uvec2(100, 100)).fit_to_physical_output(uvec2(0, 100));
    assert!(GlFrameTarget::drawable(
        zero_fit,
        GlLogicalResolution::new(100, 100),
        FramebufferIntent::DefaultDrawableSurface,
        ScissorOrigin::UpperLeft,
    )
    .is_none());

    let empty_content_fit =
        ViewportConfig::stretch(uvec2(0, 100)).fit_to_physical_output(uvec2(100, 100));
    let target = GlFrameTarget::drawable(
        empty_content_fit,
        GlLogicalResolution::new(0, 100),
        FramebufferIntent::FrontendCurrentDrawable,
        ScissorOrigin::UpperLeft,
    )
    .expect("valid physical surface");
    let frame = frame_for(vec![quad(
        1,
        0.0,
        RenderPrimitiveState::default(),
        TextureWrap::ClampToEdge,
    )]);
    let mut scratch = SubmissionScratch::default();
    let plan = plan(target, &frame, &BufferCapacityState::new(), &mut scratch);

    assert_eq!(
        target.framebuffer_intent(),
        FramebufferIntent::FrontendCurrentDrawable
    );
    assert!(target.content_rect().is_empty());
    assert!(plan.draw_commands().is_empty());
    assert_eq!(plan.state_commands().len(), 5);
    assert_eq!(plan.stats().culled_batches, 1);
}

#[test]
fn skip_surface_unavailable_clears_scratch_and_emits_no_commands() {
    let frame = frame_for(vec![quad(
        1,
        0.0,
        RenderPrimitiveState::default(),
        TextureWrap::ClampToEdge,
    )]);
    let mut scratch = SubmissionScratch::default();
    let _ = plan(target(), &frame, &BufferCapacityState::new(), &mut scratch);

    let skipped = SubmissionPlanner::new().skip_surface_unavailable(&mut scratch);

    assert!(skipped.commands().is_empty());
    assert!(skipped.buffer_upload_plan().actions().is_empty());
    assert_eq!(skipped.stats(), SubmissionStats::default());
}

#[test]
fn begin_frame_order_binds_intent_disables_scissor_clears_then_viewports() {
    let frame = frame_for(Vec::new());
    let mut scratch = SubmissionScratch::default();
    let clear = Color::rgba(0.9, 0.8, 0.7, 0.6).into();
    let plan = SubmissionPlanner::new()
        .plan_frame_into(
            target(),
            clear,
            &frame,
            &BufferCapacityState::new(),
            &mut scratch,
        )
        .expect("plan");

    assert!(matches!(
        plan.state_commands()[0],
        StateCommand::BindFramebuffer(FramebufferIntent::UseCurrentDrawable)
    ));
    assert_eq!(
        plan.state_commands()[1],
        StateCommand::Scissor(ScissorCommand::Disable)
    );
    assert_eq!(plan.state_commands()[2], StateCommand::ClearColor(clear));
    assert!(matches!(plan.state_commands()[3], StateCommand::Clear(_)));
    assert_eq!(
        plan.state_commands()[4],
        StateCommand::Viewport(GlViewport::new(0, 0, 100, 100))
    );
}

#[test]
fn scissor_conversion_and_culling_happen_before_draw_ordinals() {
    let clipped = RenderPrimitiveState {
        blend: BlendMode::Alpha,
        clip: Some(RenderClipRect {
            x: 10,
            y: 20,
            width: 30,
            height: 40,
        }),
    };
    let outside = RenderPrimitiveState {
        blend: BlendMode::Alpha,
        clip: Some(RenderClipRect {
            x: 200,
            y: 0,
            width: 10,
            height: 10,
        }),
    };
    let frame = frame_for(vec![
        quad(1, 0.0, outside, TextureWrap::ClampToEdge),
        quad(2, 2.0, clipped, TextureWrap::ClampToEdge),
    ]);
    let mut scratch = SubmissionScratch::default();
    let plan = plan(target(), &frame, &BufferCapacityState::new(), &mut scratch);

    assert_eq!(plan.draw_commands().len(), 1);
    assert_eq!(plan.drawable_batches()[0].batch_index().get(), 1);
    assert_eq!(plan.drawable_batches()[0].draw_ordinal().get(), 0);
    assert_eq!(plan.drawable_batches()[0].texture_ordinal().get(), 0);
    assert_eq!(plan.stats().culled_batches, 1);
    assert_eq!(
        plan.draw_commands()[0].scissor(),
        GlScissorRect::new(10, 40, 30, 40)
    );
}

#[test]
fn all_blend_modes_lower_to_semantic_values() {
    let cases = [
        (
            BlendMode::None,
            false,
            BlendFactor::One,
            BlendFactor::Zero,
            SourceScale::ONE,
        ),
        (
            BlendMode::Alpha,
            true,
            BlendFactor::SrcAlpha,
            BlendFactor::OneMinusSrcAlpha,
            SourceScale::ONE,
        ),
        (
            BlendMode::Add,
            true,
            BlendFactor::SrcAlpha,
            BlendFactor::One,
            SourceScale::ONE,
        ),
        (
            BlendMode::Subtract,
            true,
            BlendFactor::SrcAlpha,
            BlendFactor::One,
            SourceScale::ONE,
        ),
        (
            BlendMode::Add1,
            true,
            BlendFactor::One,
            BlendFactor::One,
            SourceScale::ONE,
        ),
        (
            BlendMode::AddAlpha,
            true,
            BlendFactor::SrcAlpha,
            BlendFactor::One,
            SourceScale::ONE,
        ),
        (
            BlendMode::Multiply,
            true,
            BlendFactor::DstColor,
            BlendFactor::Zero,
            SourceScale::ONE,
        ),
    ];
    for (mode, enabled, src_rgb, dst_rgb, scale) in cases {
        let lowering = crate::lower_blend(mode);
        assert_eq!(lowering.enabled, enabled);
        assert_eq!(lowering.src_rgb, src_rgb);
        assert_eq!(lowering.dst_rgb, dst_rgb);
        assert_eq!(lowering.source_scale, scale);
    }
    assert_eq!(
        crate::lower_blend(BlendMode::Subtract).equation_rgb,
        BlendEquation::ReverseSubtract
    );

    let weighted_alpha = crate::lower_blend(BlendMode::alpha_src_dst_u8(128, 64));
    assert_eq!(weighted_alpha.src_rgb, BlendFactor::SrcAlpha);
    assert_eq!(weighted_alpha.dst_rgb, BlendFactor::ConstantAlpha);
    assert!((weighted_alpha.constant.a - 64.0 / 255.0).abs() < 0.0001);
    assert_eq!(weighted_alpha.source_scale.rgb, 1.0);
    assert!((weighted_alpha.source_scale.alpha - 128.0 / 255.0).abs() < 0.0001);

    let source_rgb = 0.8;
    let source_alpha = 0.5;
    let shader_rgb = source_rgb * weighted_alpha.source_scale.rgb;
    let shader_alpha = source_alpha * weighted_alpha.source_scale.alpha;
    let fixed_function_source = shader_rgb * shader_alpha;
    let expected_source = source_rgb * source_alpha * (128.0 / 255.0);
    assert!((fixed_function_source - expected_source).abs() < 0.0001);

    let weighted_add = crate::lower_blend(BlendMode::add_src_dst_u8(200, 55));
    assert_eq!(weighted_add.src_rgb, BlendFactor::One);
    assert!((weighted_add.constant.a - 55.0 / 255.0).abs() < 0.0001);
    assert!((weighted_add.source_scale.rgb - 200.0 / 255.0).abs() < 0.0001);
    assert!((weighted_add.source_scale.alpha - 200.0 / 255.0).abs() < 0.0001);
}

#[test]
fn repeat_uses_shader_uniform_policy_and_state_transitions_are_minimized() {
    let frame = frame_for_primitives(vec![
        RenderPrimitive::Mesh(mesh(
            1,
            0.0,
            RenderPrimitiveState::default(),
            TextureWrap::Repeat,
        )),
        RenderPrimitive::Mesh(mesh(
            1,
            2.0,
            RenderPrimitiveState::default(),
            TextureWrap::Repeat,
        )),
    ]);
    let mut scratch = SubmissionScratch::default();
    let plan = plan(target(), &frame, &BufferCapacityState::new(), &mut scratch);
    let repeat_commands = plan
        .state_commands()
        .iter()
        .filter_map(|command| match command {
            StateCommand::Repeat(repeat) => Some(*repeat),
            _ => None,
        })
        .collect::<Vec<_>>();

    assert_eq!(
        repeat_commands,
        vec![RepeatCommand {
            shader_repeat: true
        }]
    );
    assert_eq!(
        plan.draw_commands().len(),
        1,
        "compatible repeat quads batch"
    );
}

#[test]
fn buffer_growth_commit_failure_reset_and_destroy_are_pure_capacity_metadata() {
    let frame = frame_for(vec![quad(
        1,
        0.0,
        RenderPrimitiveState::default(),
        TextureWrap::ClampToEdge,
    )]);
    let mut capacity = BufferCapacityState::new();
    let mut scratch = SubmissionScratch::default();
    let first_plan = plan(target(), &frame, &capacity, &mut scratch);
    let actions = first_plan.buffer_upload_plan().actions().to_vec();
    let first_applied = first_plan.buffer_upload_plan().applied_prefix(2);
    drop(first_plan);

    assert!(matches!(
        actions[0],
        BufferAction::Grow {
            kind: BufferKind::Vertex,
            ..
        }
    ));
    assert!(matches!(
        actions[1],
        BufferAction::Grow {
            kind: BufferKind::Index,
            ..
        }
    ));
    assert!(matches!(
        actions[2],
        BufferAction::UploadSubData {
            kind: BufferKind::Vertex,
            ..
        }
    ));
    assert!(matches!(
        actions[3],
        BufferAction::UploadSubData {
            kind: BufferKind::Index,
            ..
        }
    ));

    capacity.commit_applied_buffer_actions(&actions, first_applied);
    assert!(capacity.vertex_capacity().get() > 0);
    assert!(capacity.index_capacity().get() > 0);

    let stable = plan(target(), &frame, &capacity, &mut scratch);
    assert_eq!(stable.buffer_upload_plan().stats().grow_actions, 0);
    assert_eq!(stable.buffer_upload_plan().stats().subdata_actions, 2);

    let mut failed_capacity = BufferCapacityState::new();
    failed_capacity.commit_applied_buffer_actions(&actions, AppliedBufferActionPrefix::none());
    let retry = plan(target(), &frame, &failed_capacity, &mut scratch);
    assert_eq!(retry.buffer_upload_plan().stats().grow_actions, 2);

    capacity.forget_after_context_loss();
    assert_eq!(capacity, BufferCapacityState::new());
    capacity.commit_applied_buffer_actions(&actions, first_applied);
    capacity.clear_after_valid_context_destroy();
    assert_eq!(capacity, BufferCapacityState::new());
}

#[test]
fn geometric_buffer_growth_and_full_frame_residual_for_culled_geometry() {
    let first = frame_for(vec![quad(
        1,
        0.0,
        RenderPrimitiveState::default(),
        TextureWrap::ClampToEdge,
    )]);
    let mut capacity = BufferCapacityState::new();
    let mut scratch = SubmissionScratch::default();
    let first_plan = plan(target(), &first, &capacity, &mut scratch);
    let first_actions = first_plan.buffer_upload_plan().actions().to_vec();
    let first_applied = first_plan.buffer_upload_plan().applied_prefix(2);
    drop(first_plan);
    capacity.commit_applied_buffer_actions(&first_actions, first_applied);

    let outside = RenderPrimitiveState {
        blend: BlendMode::Alpha,
        clip: Some(RenderClipRect {
            x: 200,
            y: 0,
            width: 10,
            height: 10,
        }),
    };
    let grown = frame_for(vec![
        quad(1, 0.0, outside, TextureWrap::ClampToEdge),
        quad(2, 2.0, outside, TextureWrap::ClampToEdge),
        quad(3, 4.0, outside, TextureWrap::ClampToEdge),
    ]);
    let grown_plan = plan(target(), &grown, &capacity, &mut scratch);
    assert!(grown_plan.draw_commands().is_empty());
    assert_eq!(
        grown_plan.stats().culled_batches,
        grown.batches().len() as u32
    );
    assert_eq!(
        grown_plan.buffer_upload_plan().stats().used.vertex.get(),
        (grown.vertices().len() * std::mem::size_of::<f32>()) as u64
    );
    assert!(matches!(
        grown_plan.buffer_upload_plan().actions()[0],
        BufferAction::Grow { new_capacity, .. }
            if new_capacity.get() >= capacity.vertex_capacity().get().saturating_mul(2)
    ));
}

#[test]
fn draw_commands_use_named_units_and_preserve_batch_order_after_cull() {
    let outside = RenderPrimitiveState {
        blend: BlendMode::Alpha,
        clip: Some(RenderClipRect {
            x: 200,
            y: 0,
            width: 10,
            height: 10,
        }),
    };
    let frame = frame_for(vec![
        quad(1, 0.0, outside, TextureWrap::ClampToEdge),
        quad(
            2,
            2.0,
            RenderPrimitiveState::default(),
            TextureWrap::ClampToEdge,
        ),
    ]);
    let mut scratch = SubmissionScratch::default();
    let plan = plan(target(), &frame, &BufferCapacityState::new(), &mut scratch);
    let draw = plan.draw_commands()[0];

    assert_eq!(draw.batch_index().get(), 1);
    assert_eq!(draw.draw_ordinal().get(), 0);
    assert_eq!(draw.index_count().get(), 6);
    assert_eq!(draw.index_offset().get(), 12);
    assert_eq!(draw.vertex_base().get(), 4);
}

#[test]
fn texture_residency_rejects_invalid_submission_drawable_batch_indices() {
    let frame = frame_for(vec![quad(
        1,
        0.0,
        RenderPrimitiveState::default(),
        TextureWrap::ClampToEdge,
    )]);
    let invalid = [DrawableBatch::new(
        BatchIndex::new(frame.batches().len()),
        DrawOrdinal::new(0),
        TextureUseOrdinal::new(0),
    )];
    let mut texture_scratch = TextureResidencyScratch::default();
    let residency = TextureResidency::new();
    let error = residency
        .plan_submission_drawable_batches_into(
            DrawableFrameIndex::new(1),
            frame.batches(),
            &invalid,
            &TextureResidencyPolicy::default(),
            &mut texture_scratch,
        )
        .expect_err("invalid drawable batch index should fail");

    assert!(matches!(
        error.downcast_ref::<crate::GlPlanError>(),
        Some(crate::GlPlanError::InvalidSubmission(_))
    ));
}

#[test]
fn texture_residency_can_plan_only_submission_drawable_batches() {
    let outside = RenderPrimitiveState {
        blend: BlendMode::Alpha,
        clip: Some(RenderClipRect {
            x: 200,
            y: 0,
            width: 10,
            height: 10,
        }),
    };
    let frame = frame_for(vec![
        quad(1, 0.0, outside, TextureWrap::ClampToEdge),
        quad(
            2,
            2.0,
            RenderPrimitiveState::default(),
            TextureWrap::ClampToEdge,
        ),
    ]);
    let mut submission_scratch = SubmissionScratch::default();
    let submission = plan(
        target(),
        &frame,
        &BufferCapacityState::new(),
        &mut submission_scratch,
    );
    let mut texture_scratch = TextureResidencyScratch::default();
    let residency = TextureResidency::new();
    let texture_plan = residency
        .plan_submission_drawable_batches_into(
            DrawableFrameIndex::new(1),
            frame.batches(),
            submission.drawable_batches(),
            &TextureResidencyPolicy::default(),
            &mut texture_scratch,
        )
        .expect("texture plan");

    assert_eq!(texture_plan.stats().live_count, 1);
    assert!(texture_plan.actions().iter().all(|action| {
        !matches!(action, TextureAction::CreateAndUpload { ordinal, .. } if ordinal.get() == 1)
    }));
    assert!(matches!(
        texture_plan.actions()[0],
        TextureAction::CreateAndUpload { ordinal, .. } if ordinal.get() == 0
    ));
}

#[test]
fn submission_scratch_reuses_capacity_without_allocating_after_warmup() {
    let frame = frame_for(vec![
        quad(
            1,
            0.0,
            RenderPrimitiveState::default(),
            TextureWrap::ClampToEdge,
        ),
        quad(
            2,
            2.0,
            RenderPrimitiveState::default(),
            TextureWrap::ClampToEdge,
        ),
    ]);
    let capacity = BufferCapacityState::new();
    let mut scratch = SubmissionScratch::default();
    let _ = plan(target(), &frame, &capacity, &mut scratch);

    let allocations = count_allocations(|| {
        let _ = plan(target(), &frame, &capacity, &mut scratch);
    });
    assert_eq!(allocations, 0);

    let capacities = scratch.capacities();
    scratch.clear();
    assert_eq!(scratch.capacities(), capacities);
    scratch.release_capacity();
    assert_eq!(scratch.capacities(), SubmissionScratchCapacities::default());
}
