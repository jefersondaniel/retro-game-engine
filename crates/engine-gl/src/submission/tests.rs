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
    GlLogicalResolution, ScissorOrigin, ShaderVariant, TextureAction, TextureResidency,
    TextureResidencyPolicy, TextureResidencyScratch, TextureUseOrdinal,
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

/// Fixed-function result of one color channel for `mode`, from the shader's
/// premultiplied output and the lowered factors.
fn blend_channel(mode: BlendMode, source: f32, alpha: f32, destination: f32) -> f32 {
    let command = crate::lower_blend(mode);
    let shader_rgb = source * alpha * command.source_scale.rgb;
    if !command.enabled {
        return shader_rgb;
    }
    let shader_alpha = alpha * command.source_scale.alpha;
    let factor = |factor: BlendFactor| match factor {
        BlendFactor::Zero => 0.0,
        BlendFactor::One => 1.0,
        BlendFactor::SrcAlpha => shader_alpha,
        BlendFactor::OneMinusSrcAlpha => 1.0 - shader_alpha,
        BlendFactor::DstColor => destination,
    };
    let src = shader_rgb * factor(command.src_rgb);
    let dst = destination * factor(command.dst_rgb);
    let out = match command.equation_rgb {
        BlendEquation::Add => src + dst,
        BlendEquation::ReverseSubtract => dst - src,
    };
    out.clamp(0.0, 1.0)
}

#[test]
fn blend_modes_match_their_documented_formulas() {
    let (s, d) = (0.6_f32, 0.5_f32);
    let close = |a: f32, b: f32| (a - b).abs() < 1e-5;
    let (sw, dw) = (200.0 / 255.0, 64.0 / 255.0);
    for alpha in [1.0_f32, 0.25] {
        assert!(close(
            blend_channel(BlendMode::Alpha, s, alpha, d),
            s * alpha + d * (1.0 - alpha)
        ));
        assert!(close(
            blend_channel(BlendMode::Add, s, alpha, d),
            (d + s * alpha).min(1.0)
        ));
        assert!(close(
            blend_channel(BlendMode::Subtract, s, alpha, d),
            (d - s * alpha).max(0.0)
        ));
        assert!(close(
            blend_channel(BlendMode::Multiply, s, alpha, d),
            d * (s * alpha + 1.0 - alpha)
        ));
        assert!(close(
            blend_channel(BlendMode::alpha_src_dst_u8(200, 64), s, alpha, d),
            s * alpha * sw + d * (1.0 - alpha * (1.0 - dw))
        ));
    }
    // Opaque weighted blends are exactly S·src + D·dst, and (255, 255) is Add.
    assert!(close(
        blend_channel(BlendMode::alpha_src_dst_u8(128, 128), s, 1.0, d),
        s * 128.0 / 255.0 + d * 128.0 / 255.0
    ));
    assert!(close(
        blend_channel(BlendMode::alpha_src_dst_u8(255, 255), s, 1.0, d),
        blend_channel(BlendMode::Add, s, 1.0, d)
    ));
    assert!(!crate::lower_blend(BlendMode::None).enabled);
    assert_eq!(
        crate::lower_blend(BlendMode::Subtract).equation_rgb,
        BlendEquation::ReverseSubtract
    );
}

#[test]
fn transparent_texels_leave_the_destination_unchanged_in_every_blend_mode() {
    // A masked sprite's transparent texels may carry any RGB (palette index 0,
    // or a color transform's add); none of it may reach the destination.
    let modes = [
        BlendMode::Alpha,
        BlendMode::Add,
        BlendMode::Subtract,
        BlendMode::Multiply,
        BlendMode::alpha_src_dst_u8(128, 128),
        BlendMode::alpha_src_dst_u8(255, 0),
        BlendMode::alpha_src_dst_u8(0, 255),
        BlendMode::alpha_src_dst_u8(255, 64),
    ];
    for mode in modes {
        for source in [0.0, 0.7, 1.0] {
            for destination in [0.0, 0.3, 1.0] {
                assert_eq!(
                    blend_channel(mode, source, 0.0, destination),
                    destination,
                    "{mode:?} changed the destination under a transparent texel"
                );
            }
        }
    }
}

#[test]
fn repeat_selects_its_program_and_state_transitions_are_minimized() {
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
    let program_commands = plan
        .state_commands()
        .iter()
        .filter_map(|command| match command {
            StateCommand::Program(variant) => Some(*variant),
            _ => None,
        })
        .collect::<Vec<_>>();

    assert_eq!(program_commands, vec![ShaderVariant::new(true, false)]);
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
