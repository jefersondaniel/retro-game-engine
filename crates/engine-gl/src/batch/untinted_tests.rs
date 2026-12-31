//! Which batches may draw with an untinted program (ADR 0086): every vertex
//! color exactly white and no color transform, decided per batch like the
//! color effects upgrade, so a tint never splits a batch or adds a draw.

#![allow(deprecated)]

use std::sync::Arc;

use engine_core::host::RuntimeBuilder;
use engine_core::{
    vec2, AlphaMode, BlendMode, Color, ColorTransform, ImageSnapshot, IndexedImageData, ItemId,
    LayerConfig, MaskPolicy, MeshGeometry, MeshVertex, MeshWrap, Palette, RenderMesh,
    RenderPrimitive, RenderPrimitiveState, RenderQuad, RenderTexture, RendererConfig, SpriteInit,
    SpriteRegionRect, SpriteSource, TextureFilter,
};

use super::{build_render_batches, BatchFrame, BatchPlanner, BatchScratch};
use crate::{GlCapabilities, GlLimits, ShaderVariant};

fn texture() -> RenderTexture {
    RenderTexture::Image {
        snapshot: ImageSnapshot {
            changes: Default::default(),
            id: 7,
            revision: 0,
            width: 2,
            height: 2,
            pixels: Arc::from(vec![255; 16].into_boxed_slice()),
        },
        filter: TextureFilter::Nearest,
        alpha: AlphaMode::Straight,
    }
}

fn quad(x: f32, color: Color, color_transform: ColorTransform) -> RenderPrimitive {
    RenderPrimitive::Quad(RenderQuad {
        item: ItemId::from_raw_for_tests(1),
        texture: texture(),
        source_rect: SpriteRegionRect::new(0, 0, 2, 2).expect("rect"),
        positions: [
            vec2(x, 0.0),
            vec2(x + 2.0, 0.0),
            vec2(x, 2.0),
            vec2(x + 2.0, 2.0),
        ],
        color_mod: color,
        color_transform,
        state: RenderPrimitiveState::default(),
    })
}

fn white_quad(x: f32) -> RenderPrimitive {
    quad(x, Color::WHITE, ColorTransform::identity())
}

/// A clamped mesh of four vertices, the third of them `third_color`.
fn mesh(x: f32, third_color: Color, color_mod: Color) -> RenderPrimitive {
    mesh_in_perspective(x, third_color, color_mod, 1.0)
}

/// Like `mesh`, with the third vertex's homogeneous weight `third_w`.
fn mesh_in_perspective(
    x: f32,
    third_color: Color,
    color_mod: Color,
    third_w: f32,
) -> RenderPrimitive {
    let corner = |dx: f32, dy: f32, color| {
        MeshVertex::new(vec2(x + 2.0 * dx, 2.0 * dy), vec2(dx, dy), color)
    };
    let geometry = MeshGeometry::indexed_triangles(
        vec![
            corner(0.0, 0.0, Color::WHITE),
            corner(1.0, 0.0, Color::WHITE),
            MeshVertex {
                w: third_w,
                ..corner(0.0, 1.0, third_color)
            },
            corner(1.0, 1.0, Color::WHITE),
        ],
        vec![0, 1, 2, 2, 1, 3],
    )
    .expect("mesh geometry");
    RenderPrimitive::Mesh(RenderMesh {
        wrap: MeshWrap::CLAMP_TO_EDGE,
        color_mod,
        ..RenderMesh::new(ItemId::from_raw_for_tests(2), texture(), geometry)
    })
}

fn build(primitives: Vec<RenderPrimitive>) -> BatchFrame {
    build_render_batches(&primitives, GlCapabilities::webgl1(GlLimits::baseline_2d()))
        .expect("batch frame")
}

/// Whether each batch draws untinted, with an identity layer color.
fn untinted(frame: &BatchFrame) -> Vec<bool> {
    frame
        .batches()
        .iter()
        .map(|batch| batch.program().untinted)
        .collect()
}

#[test]
fn white_primitives_without_a_color_transform_draw_untinted() {
    let frame = build(vec![
        white_quad(0.0),
        mesh(2.0, Color::WHITE, Color::WHITE),
        white_quad(4.0),
    ]);
    assert_eq!(untinted(&frame), [true]);
    assert_eq!(
        frame.batches()[0].program(),
        ShaderVariant::default().with_untinted(true)
    );
}

#[test]
fn one_tinted_quad_takes_its_whole_batch_off_the_untinted_program() {
    let almost_white = Color::rgba(1.0, 1.0, 1.0, 0.999);
    for tinted in [0, 1, 2] {
        let primitives = (0..3)
            .map(|index| {
                let color = if index == tinted {
                    almost_white
                } else {
                    Color::WHITE
                };
                quad(index as f32 * 2.0, color, ColorTransform::identity())
            })
            .collect();
        let frame = build(primitives);
        assert_eq!(untinted(&frame), [false], "tinted quad {tinted}");
        assert_eq!(frame.batches()[0].program(), ShaderVariant::default());
    }
}

#[test]
fn one_tinted_mesh_vertex_takes_its_whole_batch_off_the_untinted_program() {
    let frame = build(vec![
        white_quad(0.0),
        mesh(2.0, Color::rgba(0.5, 1.0, 1.0, 1.0), Color::WHITE),
        white_quad(4.0),
    ]);
    assert_eq!(untinted(&frame), [false]);

    // The mesh's own modulation tints every vertex.
    let frame = build(vec![
        white_quad(0.0),
        mesh(2.0, Color::WHITE, Color::rgba(1.0, 1.0, 1.0, 0.5)),
    ]);
    assert_eq!(untinted(&frame), [false]);
}

#[test]
fn a_tint_never_splits_a_batch_or_adds_a_draw() {
    let white = build(vec![white_quad(0.0), white_quad(2.0), white_quad(4.0)]);
    let tinted = build(vec![
        white_quad(0.0),
        quad(
            2.0,
            Color::rgba(0.2, 0.4, 0.6, 1.0),
            ColorTransform::identity(),
        ),
        white_quad(4.0),
    ]);
    assert_eq!(white.batches().len(), 1);
    assert_eq!(tinted.batches().len(), 1);
    assert_eq!(tinted.batches()[0].quad_count, 3);
    assert_eq!(white.indices(), tinted.indices());
}

#[test]
fn color_effects_are_never_untinted() {
    let flash = ColorTransform::flash(Color::rgb(0.2, 0.0, 0.0));
    let frame = build(vec![
        white_quad(0.0),
        quad(2.0, Color::WHITE, flash),
        white_quad(4.0),
    ]);
    let program = frame.batches()[0].program();
    assert!(program.color_effects && !program.untinted, "{program:?}");
    assert!(!frame.batches()[0].key.shader.untinted);

    let greyed = build(vec![quad(
        0.0,
        Color::WHITE,
        ColorTransform::identity().desaturate(1.0),
    )]);
    assert_eq!(untinted(&greyed), [false]);
}

#[test]
fn a_blend_that_scales_the_source_draws_with_a_weighted_program() {
    let blended = |blend| {
        let RenderPrimitive::Quad(quad) = white_quad(0.0) else {
            unreachable!()
        };
        build(vec![RenderPrimitive::Quad(RenderQuad {
            state: RenderPrimitiveState {
                blend,
                ..RenderPrimitiveState::default()
            },
            ..quad
        })])
    };
    for blend in [
        BlendMode::None,
        BlendMode::Alpha,
        BlendMode::Add,
        BlendMode::Subtract,
        BlendMode::Multiply,
        BlendMode::alpha_src_dst(1.0, 0.0).expect("weights"),
    ] {
        let program = blended(blend).batches()[0].program();
        assert!(program.untinted && !program.weighted, "{blend:?}");
    }
    for (source, destination) in [(1.0, 0.5), (0.5, 0.0), (0.5, 0.5), (0.0, 1.0)] {
        let blend = BlendMode::alpha_src_dst(source, destination).expect("weights");
        let program = blended(blend).batches()[0].program();
        assert!(program.untinted && program.weighted, "{blend:?}");
    }
}

#[test]
fn a_white_mesh_in_perspective_takes_its_batch_off_the_untinted_program() {
    // A constant color interpolated in perspective need not come out as
    // exactly 1.0 on fp16 hardware, so only flat vertices are untinted.
    let frame = build(vec![
        white_quad(0.0),
        mesh_in_perspective(2.0, Color::WHITE, Color::WHITE, 2.0),
        white_quad(4.0),
    ]);
    assert_eq!(untinted(&frame), [false]);
    assert_eq!(frame.batches().len(), 1);

    let flat = build(vec![mesh_in_perspective(
        2.0,
        Color::WHITE,
        Color::WHITE,
        1.0,
    )]);
    assert_eq!(untinted(&flat), [true]);
}

#[test]
fn prewarm_batches_keep_the_general_program() {
    let planner =
        BatchPlanner::new(GlCapabilities::webgl1(GlLimits::baseline_2d())).expect("planner");
    let mut scratch = BatchScratch::new();
    let frame = planner
        .build_frame_with_prewarm_into(&[white_quad(0.0)], &[white_quad(2.0)], &mut scratch)
        .expect("frame");
    assert_eq!(frame.first_prewarm_batch, 1);
    assert_eq!(untinted(frame), [true, false]);
}

/// White quads of one image, the first drawn through a palette of opaque and
/// fully transparent colors, the second through one with a translucent color.
/// Both palettes are rows of one page.
fn solid_and_translucent_quads() -> [RenderPrimitive; 2] {
    let mut renderer = RuntimeBuilder::new()
        .expect("runtime")
        .take_renderer(RendererConfig::default())
        .expect("renderer");
    let layer = renderer
        .create_layer(LayerConfig::default())
        .expect("layer");
    let texel = IndexedImageData::new(1, 1, vec![1]).expect("one texel");
    let image = renderer.create_indexed_image(texel).expect("image");
    for alpha in [1.0, 0.5] {
        let colors = vec![Color::BLACK, Color::rgba(1.0, 0.0, 0.0, alpha)];
        let palette = Palette::from_colors(colors).expect("palette");
        let variant = renderer
            .palette_variant(image, palette, MaskPolicy::Index0Transparent)
            .expect("variant");
        renderer
            .create_sprite(
                SpriteSource::PaletteVariant(variant),
                SpriteInit::new(layer),
            )
            .expect("sprite");
    }
    renderer
        .render_primitives()
        .try_into()
        .expect("one quad each")
}

#[test]
fn one_translucent_palette_takes_its_whole_batch_off_the_solid_program() {
    let quads = solid_and_translucent_quads();
    for (rows, solid) in [
        (vec![0, 0], true),
        (vec![1], false),
        (vec![0, 1], false),
        (vec![1, 0], false),
    ] {
        let frame = build(rows.iter().map(|&row: &usize| quads[row].clone()).collect());
        assert_eq!(frame.batches().len(), 1, "{rows:?}");
        let program = frame.batches()[0].program();
        assert!(program.untinted && program.palette, "{rows:?}");
        assert_eq!(program.solid, solid, "{rows:?}");
    }
}
