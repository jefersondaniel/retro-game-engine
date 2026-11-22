//! Submission target/state/buffer/draw planning tests.

#![allow(deprecated)]

use std::sync::Arc;

use engine_core::host::{
    extract_render_primitives_into, RenderPrimitiveScratch, RendererOutputContext, RuntimeBuilder,
};
use engine_core::{
    uvec2, vec2, AlphaMode, BlendMode, Color, ColorTransform, ImageData, ImageSnapshot, ItemId,
    LayerConfig, MeshGeometry, MeshVertex, MeshWrap, RenderClipRect, RenderMesh, RenderPrimitive,
    RenderPrimitiveState, RenderQuad, RenderTexture, Renderer, RendererConfig, SpriteInit,
    SpriteRegionRect, SpriteSource, TextureFilter, TextureWrap, UvRect, ViewportConfig,
};

use super::*;
use crate::allocation_counter::count_allocations;
use crate::{
    build_render_batches, Batch, BatchIndex, BatchPlanner, BatchScratch, BlendEquation,
    BlendFactor, BufferAction, BufferKind, DrawableFrameIndex, FramebufferIntent, GlCapabilities,
    GlLimits, GlLogicalResolution, ScissorOrigin, ShaderVariant, TextureAction, TextureResidency,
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
                changes: Default::default(),
                id,
                revision: 0,
                width: 2,
                height: 2,
                pixels: Arc::from(vec![255; 16].into_boxed_slice()),
            },
            filter: TextureFilter::Nearest,
            alpha: AlphaMode::Straight,
        },
        source_rect: SpriteRegionRect::new(0, 0, 2, 2).expect("rect"),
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
    let corner = |dx: f32, dy: f32| {
        MeshVertex::new(vec2(x + 2.0 * dx, 2.0 * dy), vec2(dx, dy), Color::WHITE)
    };
    let geometry = MeshGeometry::indexed_triangles(
        vec![
            corner(0.0, 0.0),
            corner(1.0, 0.0),
            corner(0.0, 1.0),
            corner(1.0, 1.0),
        ],
        vec![0, 1, 2, 2, 1, 3],
    )
    .expect("test mesh geometry");
    let texture = RenderTexture::Image {
        snapshot: ImageSnapshot {
            changes: Default::default(),
            id,
            revision: 0,
            width: 2,
            height: 2,
            pixels: Arc::from(vec![255; 16].into_boxed_slice()),
        },
        filter: TextureFilter::Nearest,
        alpha: AlphaMode::Straight,
    };
    RenderMesh {
        wrap: wrap.into(),
        state,
        ..RenderMesh::new(ItemId::from_raw_for_tests(id), texture, geometry)
    }
}

fn plan<'a>(
    target: GlFrameTarget,
    frame: &BatchFrame,
    scratch: &'a mut SubmissionScratch,
) -> SubmissionPlan<'a> {
    SubmissionPlanner::new()
        .plan_frame_into(
            target,
            Some(Color::rgba(0.1, 0.2, 0.3, 0.4).into()),
            frame,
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
    let plan = plan(target, &frame, &mut scratch);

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
    let _ = plan(target(), &frame, &mut scratch);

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
        .plan_frame_into(target(), Some(clear), &frame, &mut scratch)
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
fn a_frame_without_a_clear_color_draws_over_the_target() {
    let frame = frame_for(Vec::new());
    let mut scratch = SubmissionScratch::default();
    let plan = SubmissionPlanner::new()
        .plan_frame_into(target(), None, &frame, &mut scratch)
        .expect("plan");

    assert!(!plan.state_commands().iter().any(|command| matches!(
        command,
        StateCommand::Clear(_) | StateCommand::ClearColor(_)
    )));
    assert_eq!(
        plan.state_commands()[2],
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
    let plan = plan(target(), &frame, &mut scratch);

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

fn program_commands(plan: &SubmissionPlan<'_>) -> Vec<ShaderVariant> {
    plan.state_commands()
        .iter()
        .filter_map(|command| match command {
            StateCommand::Program(variant) => Some(*variant),
            _ => None,
        })
        .collect()
}

#[test]
fn untinted_batches_take_the_untinted_program_only_with_a_source_scale_of_one() {
    let untinted = ShaderVariant::default().with_untinted(true);
    let cases = [
        (BlendMode::None, untinted),
        (BlendMode::Alpha, untinted),
        (BlendMode::Add, untinted),
        (BlendMode::Subtract, untinted),
        (BlendMode::Multiply, untinted),
        // All of the source over none of the destination: a scale of one.
        (
            BlendMode::alpha_src_dst(1.0, 0.0).expect("weights"),
            untinted,
        ),
        (BlendMode::alpha_src_dst_u8(255, 0), untinted),
        (
            BlendMode::alpha_src_dst_u8(255, 128),
            ShaderVariant::default(),
        ),
        (
            BlendMode::alpha_src_dst_u8(128, 0),
            ShaderVariant::default(),
        ),
        (
            BlendMode::alpha_src_dst_u8(128, 128),
            ShaderVariant::default(),
        ),
        (
            BlendMode::alpha_src_dst_u8(0, 255),
            ShaderVariant::default(),
        ),
        (
            BlendMode::alpha_src_dst(1.0, 1.0 / 256.0).expect("weights"),
            ShaderVariant::default(),
        ),
    ];
    for (blend, expected) in cases {
        let state = RenderPrimitiveState {
            blend,
            ..RenderPrimitiveState::default()
        };
        let frame = frame_for(vec![
            quad(1, 0.0, state, TextureWrap::ClampToEdge),
            quad(1, 2.0, state, TextureWrap::ClampToEdge),
        ]);
        assert!(frame.batches()[0].key.shader.untinted, "{blend:?}");
        let mut scratch = SubmissionScratch::default();
        let plan = plan(target(), &frame, &mut scratch);
        assert_eq!(program_commands(&plan), [expected], "{blend:?}");
        assert_eq!(plan.draw_commands().len(), 1, "{blend:?}");
    }
}

#[test]
fn a_layer_color_other_than_the_identity_takes_a_batch_off_the_untinted_program() {
    let mut frame = frame_for(vec![quad(
        1,
        0.0,
        RenderPrimitiveState::default(),
        TextureWrap::ClampToEdge,
    )]);
    let untinted = ShaderVariant::default().with_untinted(true);
    let cases = [
        (engine_core::LayerColor::identity(), untinted),
        (engine_core::LayerColor::opacity(1.0), untinted),
        (
            engine_core::LayerColor::opacity(0.5),
            ShaderVariant::default(),
        ),
        (
            engine_core::LayerColor::tint(Color::rgba(1.0, 1.0, 0.99, 1.0)),
            ShaderVariant::default(),
        ),
        (
            engine_core::LayerColor::identity().add(Color::rgb(0.1, 0.0, 0.0)),
            ShaderVariant::new(false, true),
        ),
        (
            engine_core::LayerColor::identity().desaturate(0.5),
            ShaderVariant::new(false, true),
        ),
        (
            engine_core::LayerColor::identity().with_invert(),
            ShaderVariant::new(false, true),
        ),
    ];
    for (color, expected) in cases {
        frame.batches[0].color = color;
        let mut scratch = SubmissionScratch::default();
        let plan = plan(target(), &frame, &mut scratch);
        assert_eq!(program_commands(&plan), [expected], "{color:?}");
    }
}

#[test]
fn untinted_and_tinted_batches_in_turn_switch_programs_between_draws() {
    let tinted = |id, x| RenderQuad {
        color_mod: Color::rgba(1.0, 0.5, 0.5, 1.0),
        ..quad(
            id,
            x,
            RenderPrimitiveState::default(),
            TextureWrap::ClampToEdge,
        )
    };
    let white = |id, x| {
        quad(
            id,
            x,
            RenderPrimitiveState::default(),
            TextureWrap::ClampToEdge,
        )
    };
    let frame = frame_for(vec![
        white(1, 0.0),
        tinted(2, 2.0),
        white(3, 4.0),
        white(3, 6.0),
    ]);
    let mut scratch = SubmissionScratch::default();
    let plan = plan(target(), &frame, &mut scratch);
    let untinted = ShaderVariant::default().with_untinted(true);
    assert_eq!(plan.draw_commands().len(), 3);
    assert_eq!(
        program_commands(&plan),
        [untinted, ShaderVariant::default(), untinted]
    );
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
    let plan = plan(target(), &frame, &mut scratch);
    let program_commands = plan
        .state_commands()
        .iter()
        .filter_map(|command| match command {
            StateCommand::Program(variant) => Some(*variant),
            _ => None,
        })
        .collect::<Vec<_>>();

    assert_eq!(
        program_commands,
        vec![ShaderVariant::new(true, false).with_untinted(true)]
    );
    assert_eq!(
        plan.draw_commands().len(),
        1,
        "compatible repeat quads batch"
    );
}

#[test]
fn repeat_programs_get_the_part_of_their_texture_a_repeat_covers_and_its_axes() {
    // A copy bordered with its image's opposite edges across and its own
    // edges down, twice (ADR 0062); a quad that doesn't repeat; a mesh of
    // another texture repeating both ways, then the same texture repeating
    // across only, which can't share the batch.
    let bordered = UvRect {
        x: 0.25,
        y: 0.25,
        width: 0.5,
        height: 0.5,
    };
    let across = MeshWrap::new(TextureWrap::Repeat, TextureWrap::ClampToEdge);
    let repeating = |id, x, repeat_rect, wrap| {
        RenderPrimitive::Mesh(RenderMesh {
            repeat_rect,
            wrap,
            ..mesh(id, x, RenderPrimitiveState::default(), TextureWrap::Repeat)
        })
    };
    let frame = frame_for_primitives(vec![
        repeating(1, 0.0, bordered, across),
        repeating(1, 2.0, bordered, across),
        RenderPrimitive::Quad(quad(
            2,
            4.0,
            RenderPrimitiveState::default(),
            TextureWrap::ClampToEdge,
        )),
        repeating(3, 6.0, UvRect::WHOLE, MeshWrap::REPEAT),
        repeating(3, 8.0, UvRect::WHOLE, across),
    ]);
    assert_eq!(frame.batches()[0].repeat_rect, bordered);
    let mut scratch = SubmissionScratch::default();
    let plan = plan(target(), &frame, &mut scratch);
    let commands = plan
        .state_commands()
        .iter()
        .filter(|command| matches!(command, StateCommand::Program(_) | StateCommand::Repeat(_)))
        .copied()
        .collect::<Vec<_>>();
    let repeat = |rect, wrap| {
        StateCommand::Repeat(RepeatUniforms {
            rect,
            wrap,
            seams: [0.0; 2],
        })
    };

    assert_eq!(
        commands,
        [
            StateCommand::Program(ShaderVariant::new(true, false).with_untinted(true)),
            repeat(bordered, across),
            StateCommand::Program(ShaderVariant::new(false, false).with_untinted(true)),
            StateCommand::Program(ShaderVariant::new(true, false).with_untinted(true)),
            repeat(UvRect::WHOLE, MeshWrap::REPEAT),
            repeat(UvRect::WHOLE, across),
        ]
    );
    assert_eq!(
        plan.draw_commands().len(),
        4,
        "both meshes of the copy batch; the other texture's wraps don't"
    );
    assert_eq!(
        RepeatUniforms {
            rect: bordered,
            wrap: across,
            seams: [0.0; 2],
        }
        .axes(),
        [1.0, 0.0]
    );
}

#[test]
fn a_planned_frame_replaces_both_buffers_of_its_slot() {
    let frame = frame_for(vec![quad(
        1,
        0.0,
        RenderPrimitiveState::default(),
        TextureWrap::ClampToEdge,
    )]);
    let mut scratch = SubmissionScratch::default();
    let plan = plan(target(), &frame, &mut scratch);
    let buffers = plan.buffer_upload_plan();

    assert!(matches!(
        buffers.actions(),
        [
            BufferAction::Replace {
                kind: BufferKind::Vertex,
                ..
            },
            BufferAction::Replace {
                kind: BufferKind::Index,
                ..
            }
        ]
    ));
    assert_eq!(buffers.stats().replace_actions, 2);
    assert_eq!(buffers.stats().release_actions, 0);
    assert_eq!(
        plan.draw_commands()[0].geometry(),
        frame.batches()[0].geometry
    );
}

#[test]
fn culled_geometry_is_still_sent() {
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
        quad(2, 2.0, outside, TextureWrap::ClampToEdge),
        quad(3, 4.0, outside, TextureWrap::ClampToEdge),
    ]);
    let mut scratch = SubmissionScratch::default();
    let plan = plan(target(), &frame, &mut scratch);
    assert!(plan.draw_commands().is_empty());
    assert_eq!(plan.stats().culled_batches, frame.batches().len() as u32);
    assert_eq!(
        plan.buffer_upload_plan().stats().used.vertex.get(),
        (frame.vertices().len() * std::mem::size_of::<f32>()) as u64
    );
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
    let plan = plan(target(), &frame, &mut scratch);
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
            &frame,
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
    let submission = plan(target(), &frame, &mut submission_scratch);
    let mut texture_scratch = TextureResidencyScratch::default();
    let residency = TextureResidency::new();
    let texture_plan = residency
        .plan_submission_drawable_batches_into(
            DrawableFrameIndex::new(1),
            &frame,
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
    let mut scratch = SubmissionScratch::default();
    let _ = plan(target(), &frame, &mut scratch);

    let allocations = count_allocations(|| {
        let _ = plan(target(), &frame, &mut scratch);
    });
    assert_eq!(allocations, 0);

    let capacities = scratch.capacities();
    scratch.clear();
    assert_eq!(scratch.capacities(), capacities);
    scratch.release_capacity();
    assert_eq!(scratch.capacities(), SubmissionScratchCapacities::default());
}

/// A renderer drawing one translucent sprite and prewarming its image, both
/// extracted flat, as a host without the layer run cache does.
fn translucent_sprite_with_its_image_prewarmed() -> (Renderer, RenderPrimitiveScratch) {
    let mut renderer = RuntimeBuilder::new()
        .expect("runtime")
        .take_renderer(RendererConfig {
            viewport: ViewportConfig::stretch(uvec2(100, 100)),
            ..RendererConfig::default()
        })
        .expect("renderer");
    let image = renderer
        .create_image(ImageData::rgba8(2, 2, vec![255; 16]).expect("image"))
        .expect("image");
    let layer = renderer
        .create_layer(LayerConfig { priority: 0 })
        .expect("layer");
    renderer
        .create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(layer)
                .color_mod(Color::rgba(1.0, 1.0, 1.0, 0.5))
                .blend(BlendMode::Alpha),
        )
        .expect("sprite");
    // The same image, so only the prewarm boundary keeps the two apart.
    renderer.prewarm(&SpriteSource::Image(image));
    let context = RendererOutputContext::from_projection_fit(
        renderer.viewport().fit_to_physical_output(uvec2(100, 100)),
    );
    let mut primitives = RenderPrimitiveScratch::new();
    extract_render_primitives_into(&mut renderer, context, &mut primitives);
    (renderer, primitives)
}

/// Whether every vertex `batch` draws sits at the origin, as prewarm quads do.
fn draws_nothing_visible(frame: &BatchFrame, batch: &Batch) -> bool {
    (batch.start_vertex..batch.start_vertex + batch.vertex_count).all(|vertex| {
        let position = &frame.vertices()[vertex * crate::FLOATS_PER_VERTEX..][..2];
        position == [0.0, 0.0]
    })
}

#[test]
fn a_repeated_frame_draws_only_its_prewarm_batches_without_a_clear() {
    let (_renderer, primitives) = translucent_sprite_with_its_image_prewarmed();
    assert_eq!(primitives.drawn().len(), 1);
    assert_eq!(primitives.prewarm().len(), 1);
    let planner =
        BatchPlanner::new(GlCapabilities::webgl1(GlLimits::baseline_2d())).expect("planner");
    let mut batches = BatchScratch::new();
    let frame = planner
        .build_frame_with_prewarm_into(primitives.drawn(), primitives.prewarm(), &mut batches)
        .expect("frame");
    assert_eq!(
        frame.batches().len(),
        2,
        "the prewarm quad joins no drawn batch"
    );
    assert!(!draws_nothing_visible(frame, &frame.batches()[0]));

    let mut scratch = SubmissionScratch::default();
    let plan = SubmissionPlanner::new()
        .plan_repeat_frame_into(target(), frame, &mut scratch)
        .expect("plan");

    assert!(!plan.state_commands().iter().any(|command| matches!(
        command,
        StateCommand::Clear(_) | StateCommand::ClearColor(_)
    )));
    let drawn = plan.drawable_batches();
    assert_eq!(drawn.len(), 1);
    assert_eq!(drawn[0].batch_index(), BatchIndex::new(1));
    assert!(draws_nothing_visible(frame, &frame.batches()[1]));
    assert_eq!(plan.stats().culled_batches, 1);
    assert!(
        !plan.buffer_upload_plan().actions().is_empty(),
        "the prewarm geometry still goes up"
    );
}

#[test]
fn a_repeat_of_a_frame_built_without_its_prewarm_apart_draws_nothing() {
    let (_renderer, primitives) = translucent_sprite_with_its_image_prewarmed();
    let planner =
        BatchPlanner::new(GlCapabilities::webgl1(GlLimits::baseline_2d())).expect("planner");
    let mut batches = BatchScratch::new();
    let frame = planner
        .build_frame_into(primitives.as_slice(), &mut batches)
        .expect("frame");
    assert!(!frame.batches().is_empty());

    let mut scratch = SubmissionScratch::default();
    let plan = SubmissionPlanner::new()
        .plan_repeat_frame_into(target(), frame, &mut scratch)
        .expect("plan");

    assert!(plan.drawable_batches().is_empty());
    assert!(plan.draw_commands().is_empty());
}
