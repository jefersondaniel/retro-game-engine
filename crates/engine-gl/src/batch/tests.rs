//! Batch planner behavior, scratch reuse, and geometry-limit regression tests.
//!
//! The tests keep fixtures close to assertions for now because many cases tweak
//! individual primitive fields. If this module grows again, extract shared
//! primitive builders into a focused `test_support` module before adding more
//! scenarios.

#![allow(deprecated)]

use super::*;

use std::sync::Arc;

use engine_core::{
    vec2, AlphaMode, BitmapFontPageTexture, BlendMode, Color, ColorTransform, ImageSnapshot,
    ItemId, MeshGeometry, MeshVertex, RenderClipRect, RenderMesh, RenderPrimitiveState,
    RenderTexture, SpriteRegionRect, TextureWrap,
};

use crate::{
    allocation_counter::count_allocations, GlLimits, DEFAULT_MAX_QUADS_PER_BATCH, INDICES_PER_QUAD,
    STANDARD_VERTEX_LAYOUT, VERTICES_PER_QUAD,
};

fn capabilities() -> GlCapabilities {
    GlCapabilities::webgl1(GlLimits::baseline_2d())
}

fn image_quad(id_offset: u64, x: f32) -> RenderQuad {
    image_quad_with(
        id_offset,
        x,
        TextureFilter::Nearest,
        Color::WHITE,
        ColorTransform::identity(),
    )
}

fn image_quad_with(
    id_offset: u64,
    x: f32,
    filter: TextureFilter,
    color: Color,
    color_transform: ColorTransform,
) -> RenderQuad {
    RenderQuad {
        item: ItemId::from_raw_for_tests(id_offset),
        texture: RenderTexture::Image {
            snapshot: ImageSnapshot {
                changes: Default::default(),
                id: 10 + id_offset,
                revision: 0,
                width: 2,
                height: 2,
                pixels: Arc::from(vec![255; 16].into_boxed_slice()),
            },
            filter,
            alpha: AlphaMode::Straight,
        },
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
    }
}

fn bitmap_font_quad(
    font_id: u64,
    page_id: u32,
    revision: u64,
    x: f32,
    source_x: u32,
    color: Color,
) -> RenderQuad {
    RenderQuad {
        item: ItemId::from_raw_for_tests(font_id + page_id as u64),
        texture: RenderTexture::BitmapFontPage {
            page: BitmapFontPageTexture {
                font_id,
                page_id,
                revision,
                width: 8,
                height: 4,
                pixels: Arc::from(vec![255; 8 * 4 * 4].into_boxed_slice()),
            },
            filter: TextureFilter::Nearest,
            alpha: AlphaMode::Straight,
        },
        source_rect: SpriteRegionRect::new(source_x, 0, 2, 2).expect("rect"),
        positions: [
            vec2(x, 0.0),
            vec2(x + 2.0, 0.0),
            vec2(x, 2.0),
            vec2(x + 2.0, 2.0),
        ],
        color_mod: color,
        color_transform: ColorTransform::identity(),
        state: RenderPrimitiveState::default(),
    }
}

fn build_quads(quads: &[RenderQuad]) -> BatchFrame {
    build_quad_batches(quads, capabilities()).expect("batch frame")
}

#[test]
fn contiguous_compatible_quads_merge() {
    let quads = vec![image_quad(1, 0.0), image_quad(1, 2.0)];
    let frame = build_quads(&quads);
    assert_eq!(frame.batches().len(), 1);
    assert_eq!(frame.batches()[0].quad_count, 2);
}

#[test]
fn interleaved_textures_preserve_order() {
    let quads = vec![image_quad(1, 0.0), image_quad(2, 2.0), image_quad(1, 4.0)];
    let frame = build_quads(&quads);
    assert_eq!(frame.batches().len(), 3);
}

#[test]
fn chunk_limit_splits_large_runs() {
    let quads = vec![image_quad(1, 0.0); 3];
    let frame = build_quad_batches(
        &quads,
        GlCapabilities::webgl1(GlLimits::baseline_2d().with_max_quads_per_batch(2)),
    )
    .expect("frame");
    assert_eq!(frame.batches().len(), 2);
    assert_eq!(frame.batches()[0].quad_count, 2);
    assert_eq!(frame.batches()[1].quad_count, 1);
}

#[test]
fn four_thousand_ninety_five_quads_stay_one_batch() {
    let quads = vec![image_quad(1, 0.0); DEFAULT_MAX_QUADS_PER_BATCH - 1];
    let frame = build_quads(&quads);
    assert_eq!(frame.batches().len(), 1);
    assert_eq!(
        frame.batches()[0].quad_count,
        DEFAULT_MAX_QUADS_PER_BATCH - 1
    );
}

#[test]
fn full_default_quad_run_stays_one_batch_at_new_stride() {
    let quads = vec![image_quad(1, 0.0); DEFAULT_MAX_QUADS_PER_BATCH];
    let frame = build_quads(&quads);
    assert_eq!(frame.batches().len(), 1);
    assert_eq!(frame.batches()[0].quad_count, DEFAULT_MAX_QUADS_PER_BATCH);
    assert_eq!(
        frame.stats().total_geometry_bytes as usize,
        DEFAULT_MAX_QUADS_PER_BATCH
            * VERTICES_PER_QUAD
            * FLOATS_PER_VERTEX
            * std::mem::size_of::<f32>()
            + DEFAULT_MAX_QUADS_PER_BATCH * INDICES_PER_QUAD * std::mem::size_of::<u16>()
    );
    assert_eq!(frame.stats().total_geometry_bytes, 1_163_264);
}

#[test]
fn four_thousand_ninety_seven_quads_split_by_quad_cap() {
    let quads = vec![image_quad(1, 0.0); DEFAULT_MAX_QUADS_PER_BATCH + 1];
    let frame = build_quads(&quads);
    assert_eq!(frame.batches().len(), 2);
    assert_eq!(frame.batches()[0].quad_count, DEFAULT_MAX_QUADS_PER_BATCH);
    assert_eq!(frame.batches()[1].quad_count, 1);
}

#[test]
fn filter_changes_split_batches() {
    let quads = vec![
        image_quad_with(
            1,
            0.0,
            TextureFilter::Nearest,
            Color::WHITE,
            ColorTransform::identity(),
        ),
        image_quad_with(
            1,
            2.0,
            TextureFilter::Linear,
            Color::WHITE,
            ColorTransform::identity(),
        ),
    ];
    let frame = build_quads(&quads);
    assert_eq!(frame.batches().len(), 2);
}

/// `image_quad`, its texels read as `alpha`.
fn image_quad_of(id_offset: u64, x: f32, alpha: AlphaMode) -> RenderQuad {
    let mut quad = image_quad(id_offset, x);
    if let RenderTexture::Image { alpha: mode, .. } = &mut quad.texture {
        *mode = alpha;
    }
    quad
}

#[test]
fn premultiplied_textures_draw_with_the_premultiplied_program() {
    let quads = vec![
        image_quad_of(1, 0.0, AlphaMode::Premultiplied),
        image_quad_of(1, 2.0, AlphaMode::Premultiplied),
    ];
    let frame = build_quads(&quads);
    assert_eq!(frame.batches().len(), 1);
    let program = frame.batches()[0].program();
    assert!(program.premultiplied && !program.palette, "{program:?}");
    let straight = build_quads(&[image_quad(1, 0.0)]);
    assert!(!straight.batches()[0].program().premultiplied);
}

#[test]
fn straight_and_premultiplied_images_of_one_page_split_batches() {
    // Images of both kinds may share an atlas page: the texture is the same,
    // but the shader reads its texels two ways.
    let quads = vec![
        image_quad_of(1, 0.0, AlphaMode::Straight),
        image_quad_of(1, 2.0, AlphaMode::Premultiplied),
        image_quad_of(1, 4.0, AlphaMode::Straight),
    ];
    let frame = build_quads(&quads);
    let premultiplied: Vec<bool> = frame
        .batches()
        .iter()
        .map(|batch| batch.program().premultiplied)
        .collect();
    assert_eq!(premultiplied, [false, true, false]);
}

#[test]
fn color_and_transform_are_vertex_data_not_batch_keys() {
    let flash = ColorTransform::flash(Color::rgba(0.2, 0.3, 0.4, 0.5))
        .desaturate(0.6)
        .with_invert();
    let quads = vec![
        image_quad_with(
            1,
            0.0,
            TextureFilter::Nearest,
            Color::rgba(0.7, 0.8, 0.9, 1.0),
            flash,
        ),
        image_quad_with(
            1,
            2.0,
            TextureFilter::Nearest,
            Color::WHITE,
            ColorTransform::identity(),
        ),
    ];

    let frame = build_quads(&quads);

    assert_eq!(frame.batches().len(), 1);
    assert!(frame.batches()[0].key.shader.color_effects);
    assert_eq!(frame.vertices()[5..9], [0.7, 0.8, 0.9, 1.0]);
    assert_eq!(frame.vertices()[9..14], [0.2, 0.3, 0.4, 1.0, 0.6]);
}

#[test]
fn identity_transforms_draw_without_the_color_effect_program() {
    let quads = vec![image_quad(1, 0.0), image_quad(1, 2.0)];
    let frame = build_quads(&quads);
    assert_eq!(frame.batches().len(), 1);
    assert!(!frame.batches()[0].key.shader.color_effects);
    assert!(!frame.batches()[0].key.shader.repeat);
}

#[test]
fn vertex_stride_and_transform_offsets_match_layout_contract() {
    let quad = image_quad(1, 0.0);
    let frame = build_quads(&[quad]);

    assert_eq!(FLOATS_PER_VERTEX, 17);
    assert_eq!(STANDARD_VERTEX_LAYOUT.stride_bytes(), FLOATS_PER_VERTEX * 4);
    assert_eq!(
        frame.vertices().len(),
        VERTICES_PER_QUAD * FLOATS_PER_VERTEX
    );
    assert_eq!(frame.vertices()[0..3], [0.0, 0.0, 1.0], "x, y and a flat w");
    assert_eq!(frame.vertices()[3..5], [0.0, 0.0]);
    assert_eq!(frame.vertices()[5..9], [1.0, 1.0, 1.0, 1.0]);
}

#[test]
fn bitmap_font_source_rect_and_color_do_not_split_batches() {
    let quads = vec![
        bitmap_font_quad(7, 0, 1, 0.0, 0, Color::WHITE),
        bitmap_font_quad(7, 0, 1, 2.0, 2, Color::rgba(1.0, 0.0, 0.0, 0.5)),
    ];
    let frame = build_quads(&quads);
    assert_eq!(frame.batches().len(), 1);
    assert_eq!(frame.batches()[0].quad_count, 2);
}

#[test]
fn bitmap_font_page_identity_and_revision_split_batches() {
    let quads = vec![
        bitmap_font_quad(7, 0, 1, 0.0, 0, Color::WHITE),
        bitmap_font_quad(7, 1, 1, 2.0, 0, Color::WHITE),
        bitmap_font_quad(7, 1, 2, 4.0, 0, Color::WHITE),
    ];
    let frame = build_quads(&quads);
    assert_eq!(frame.batches().len(), 3);
}

#[test]
fn transformed_positions_are_emitted_as_vertex_data_not_batch_keys() {
    let mut first = image_quad(1, 0.0);
    first.positions = [
        vec2(0.0, 0.0),
        vec2(2.0, 1.0),
        vec2(-1.0, 2.0),
        vec2(1.0, 3.0),
    ];
    let mut second = image_quad(1, 4.0);
    second.positions = [
        vec2(4.0, 0.0),
        vec2(6.0, -1.0),
        vec2(5.0, 2.0),
        vec2(7.0, 1.0),
    ];

    let frame = build_quads(&[first, second]);

    assert_eq!(frame.batches().len(), 1);
    assert_eq!(&frame.vertices()[0..2], &[0.0, 0.0]);
    let second_quad_first_vertex = VERTICES_PER_QUAD * FLOATS_PER_VERTEX;
    assert_eq!(
        &frame.vertices()[second_quad_first_vertex..second_quad_first_vertex + 2],
        &[4.0, 0.0]
    );
}

#[test]
fn compatibility_wrapper_matches_planner_scratch_path() {
    let primitives = vec![RenderPrimitive::Quad(image_quad(1, 0.0))];
    let wrapper = build_render_batches(&primitives, capabilities()).expect("wrapper frame");
    let planner = BatchPlanner::new(capabilities()).expect("planner");
    let mut scratch = BatchScratch::default();
    let planned = planner
        .build_frame_into(&primitives, &mut scratch)
        .expect("planned frame");
    assert_eq!(wrapper.vertices(), planned.vertices());
    assert_eq!(wrapper.indices(), planned.indices());
    assert_eq!(wrapper.batches().len(), planned.batches().len());
}

#[test]
fn primitive_stats_distinguish_quads_meshes_and_total() {
    let primitives = vec![
        RenderPrimitive::Quad(image_quad(1, 0.0)),
        RenderPrimitive::Quad(image_quad(2, 2.0)),
        render_mesh(3, 4),
    ];

    let frame = build_render_batches(&primitives, capabilities()).expect("frame");
    let stats = frame.stats();

    assert_eq!(stats.extracted_primitives.quads, 2);
    assert_eq!(stats.extracted_primitives.meshes, 1);
    assert_eq!(stats.extracted_primitives.total, 3);
    assert_eq!(
        stats.extracted_primitives.total,
        stats.extracted_primitives.quads + stats.extracted_primitives.meshes
    );
    assert_eq!(stats.extracted_quads, stats.extracted_primitives.quads);
}

fn indexed_texture(id: u64, page: u64, page_revision: u64, row: u32) -> RenderTexture {
    RenderTexture::Indexed {
        indices: engine_core::IndexTextureSnapshot {
            changes: Default::default(),
            id,
            revision: 0,
            width: 2,
            height: 2,
            indices: Arc::from(vec![1u8; 4].into_boxed_slice()),
        },
        palette: engine_core::PalettePageTexture {
            changes: Default::default(),
            id: page,
            revision: page_revision,
            pixels: Arc::from(vec![0u8; 256 * 256 * 4].into_boxed_slice()),
            solid_rows: Default::default(),
        },
        palette_row: row,
    }
}

#[test]
fn indexed_quads_with_different_rows_of_one_page_share_a_batch() {
    let mut first = image_quad(1, 0.0);
    first.texture = indexed_texture(77, 5, 1, 0);
    let mut second = image_quad(1, 2.0);
    second.texture = indexed_texture(77, 5, 1, 9);

    let frame = build_quads(&[first, second]);

    assert_eq!(frame.batches().len(), 1);
    let batch = &frame.batches()[0];
    assert!(batch.key.shader.palette);
    assert_eq!(batch.key.filter, TextureFilter::Nearest);
    let palette_float = FLOATS_PER_VERTEX - 1;
    assert_eq!(frame.vertices()[palette_float], 0.5 / 256.0);
    assert_eq!(
        frame.vertices()[4 * FLOATS_PER_VERTEX + palette_float],
        9.5 / 256.0
    );
}

#[test]
fn palette_page_revision_and_page_split_indexed_batches() {
    let mut first = image_quad(1, 0.0);
    first.texture = indexed_texture(77, 5, 1, 0);
    let mut second = image_quad(1, 2.0);
    second.texture = indexed_texture(77, 5, 2, 0);
    let mut third = image_quad(1, 4.0);
    third.texture = indexed_texture(77, 6, 2, 0);

    let frame = build_quads(&[first, second, third]);

    assert_eq!(frame.batches().len(), 3);
    assert_eq!(
        frame.batches()[0].texture.format(),
        crate::TextureFormat::Index8
    );
    assert_eq!(
        frame.batches()[0].texture.palette_identity(),
        Some(crate::TextureIdentity::PalettePage { id: 5 })
    );
}

fn render_mesh(id: u64, vertex_count: usize) -> RenderPrimitive {
    let vertices = (0..vertex_count)
        .map(|index| MeshVertex::new(vec2(index as f32, 0.0), vec2(0.0, 0.0), Color::WHITE))
        .collect::<Vec<_>>();
    let geometry = MeshGeometry::indexed_triangles(
        vertices,
        vec![0, (vertex_count / 2) as u32, (vertex_count - 1) as u32],
    )
    .expect("test mesh geometry");
    let texture = RenderTexture::Image {
        snapshot: ImageSnapshot {
            changes: Default::default(),
            id: 99,
            revision: 0,
            width: 2,
            height: 2,
            pixels: Arc::from(vec![255; 16].into_boxed_slice()),
        },
        filter: TextureFilter::Nearest,
        alpha: AlphaMode::Straight,
    };
    RenderPrimitive::Mesh(RenderMesh::new(
        ItemId::from_raw_for_tests(id),
        texture,
        geometry,
    ))
}

#[test]
fn a_mesh_vertex_w_follows_its_position_in_the_stream() {
    let RenderPrimitive::Mesh(flat) = render_mesh(1, 3) else {
        unreachable!()
    };
    let vertices = flat
        .geometry
        .vertices()
        .iter()
        .enumerate()
        .map(|(index, vertex)| vertex.w(1.0 + index as f32))
        .collect::<Vec<_>>();
    let mut mesh = flat.clone();
    mesh.geometry =
        MeshGeometry::indexed_triangles(vertices, vec![0, 1, 2]).expect("weighted geometry");
    let frame =
        build_render_batches(&[RenderPrimitive::Mesh(mesh)], capabilities()).expect("frame");
    for index in 0..3 {
        let vertex = &frame.vertices()[index * FLOATS_PER_VERTEX..];
        assert_eq!(vertex[0..3], [index as f32, 0.0, 1.0 + index as f32]);
    }
}

#[test]
fn mesh_indices_are_rebased_and_split_before_u16_overflow() {
    // Four 16,000-vertex meshes fit one batch's u16 indices; the fifth
    // would overflow, so it starts a new batch at vertex 0.
    let meshes = (1..=5)
        .map(|id| render_mesh(id, 16_000))
        .collect::<Vec<_>>();
    let caps = GlCapabilities::webgl1(
        GlLimits::baseline_2d().with_max_geometry_bytes_per_batch(10_000_000),
    );
    let frame = build_render_batches(&meshes, caps).expect("frame");
    assert_eq!(frame.batches().len(), 2);
    assert_eq!(frame.indices()[3 * 3], 48_000);
    assert_eq!(frame.indices()[3 * 3 + 2], 63_999);
    assert_eq!(frame.indices()[4 * 3], 0);
    assert_eq!(frame.indices()[4 * 3 + 2], 15_999);
}

#[test]
fn primitive_exceeding_geometry_cap_returns_error() {
    let caps = GlCapabilities::webgl1(
        GlLimits::baseline_2d().with_max_geometry_bytes_per_batch(INDICES_PER_QUAD),
    );
    let error = build_quad_batches(&[image_quad(1, 0.0)], caps).expect_err("tiny geometry cap");
    assert!(
        error
            .downcast_ref::<GlPlanError>()
            .is_some_and(|error| matches!(error, GlPlanError::PrimitiveTooLarge(_))),
        "expected GlPlanError::PrimitiveTooLarge, got {error:?}"
    );
}

#[test]
fn failed_build_clears_partial_frame_contents() {
    // A geometry cap that fits the quad but not the mesh after it.
    let planner = BatchPlanner::new(GlCapabilities::webgl1(
        GlLimits::baseline_2d().with_max_geometry_bytes_per_batch(4_096),
    ))
    .expect("planner");
    let mut scratch = BatchScratch::default();
    let primitives = [
        RenderPrimitive::Quad(image_quad(1, 0.0)),
        render_mesh(2, 1_000),
    ];

    let error = planner
        .build_frame_into(&primitives, &mut scratch)
        .expect_err("second primitive exceeds baseline");

    assert!(error.downcast_ref::<GlPlanError>().is_some());
    assert!(scratch.frame().vertices().is_empty());
    assert!(scratch.frame().indices().is_empty());
    assert!(scratch.frame().batches().is_empty());
    assert_eq!(scratch.frame().stats(), BatchStats::default());
}

#[test]
fn reserve_ensures_minimum_capacity_without_repeated_growth() {
    let mut scratch = BatchScratch::default();
    let capacities = BatchScratchCapacities::for_quads(4).with_batch_capacity(2);
    scratch.reserve(capacities).expect("reserve");
    let first = scratch.capacities();
    scratch.reserve(capacities).expect("reserve again");
    assert_eq!(scratch.capacities(), first);
}

#[test]
fn reserve_ensures_minimum_capacity_with_live_frame_contents() {
    let planner = BatchPlanner::new(capabilities()).expect("planner");
    let mut scratch =
        BatchScratch::with_capacities(BatchScratchCapacities::for_quads(1)).expect("scratch");
    planner
        .build_frame_into(&[RenderPrimitive::Quad(image_quad(1, 0.0))], &mut scratch)
        .expect("frame");

    let desired = BatchScratchCapacities::for_quads(64).with_batch_capacity(8);
    scratch.reserve(desired).expect("grow live frame reserve");

    assert!(scratch.capacities().vertex_floats >= desired.vertex_floats);
    assert!(scratch.capacities().indices >= desired.indices);
    assert!(scratch.capacities().batches >= desired.batches);
}

#[test]
fn reserved_same_texture_stream_builds_without_allocations() {
    let primitives = (0..10_000)
        .map(|index| RenderPrimitive::Quad(image_quad(1, index as f32 * 2.0)))
        .collect::<Vec<_>>();
    let planner = BatchPlanner::new(capabilities()).expect("planner");
    let mut scratch = BatchScratch::with_capacities(
        BatchScratchCapacities::for_quads(10_000).with_batch_capacity(3),
    )
    .expect("scratch");

    let allocations = count_allocations(|| {
        planner
            .build_frame_into(&primitives, &mut scratch)
            .expect("frame");
    });

    assert_eq!(allocations, 0);
    assert_eq!(scratch.frame().batches().len(), 3);
}

#[test]
fn reserved_alternating_texture_stream_builds_without_allocations() {
    let primitives = (0..1_000)
        .map(|index| RenderPrimitive::Quad(image_quad(index as u64, index as f32 * 2.0)))
        .collect::<Vec<_>>();
    let planner = BatchPlanner::new(capabilities()).expect("planner");
    let mut scratch = BatchScratch::with_capacities(
        BatchScratchCapacities::for_quads(1_000).with_batch_capacity(1_000),
    )
    .expect("scratch");

    let allocations = count_allocations(|| {
        planner
            .build_frame_into(&primitives, &mut scratch)
            .expect("frame");
    });

    assert_eq!(allocations, 0);
    assert_eq!(scratch.frame().batches().len(), 1_000);
}

#[test]
fn wrap_state_splits_batches() {
    let first = render_mesh(1, 4);
    let mut second = render_mesh(2, 4);
    if let RenderPrimitive::Mesh(mesh) = &mut second {
        mesh.wrap = engine_core::MeshWrap::REPEAT;
    }
    let frame = build_render_batches(&[first, second], capabilities()).expect("frame");
    assert_eq!(frame.batches().len(), 2);
}

#[test]
fn blend_and_clip_state_split_batches() {
    let first = image_quad(1, 0.0);
    let mut second = image_quad(1, 2.0);
    second.state.blend = BlendMode::Add;
    let mut third = image_quad(1, 4.0);
    third.state.clip = Some(RenderClipRect {
        x: 0,
        y: 0,
        width: 8,
        height: 8,
    });

    let frame = build_quads(&[first, second, third]);
    assert_eq!(frame.batches().len(), 3);
}

#[test]
fn scratch_reuses_and_releases_capacity_and_snapshots() {
    let pixels: Arc<[u8]> = Arc::from(vec![255; 16].into_boxed_slice());
    let primitive = RenderPrimitive::Quad(RenderQuad {
        item: ItemId::from_raw_for_tests(1),
        texture: RenderTexture::Image {
            snapshot: ImageSnapshot {
                changes: Default::default(),
                id: 10,
                revision: 0,
                width: 2,
                height: 2,
                pixels: pixels.clone(),
            },
            filter: TextureFilter::Nearest,
            alpha: AlphaMode::Straight,
        },
        source_rect: SpriteRegionRect::new(0, 0, 2, 2).expect("rect"),
        positions: [
            vec2(0.0, 0.0),
            vec2(2.0, 0.0),
            vec2(0.0, 2.0),
            vec2(2.0, 2.0),
        ],
        color_mod: Color::WHITE,
        color_transform: ColorTransform::identity(),
        state: RenderPrimitiveState::default(),
    });
    let planner = BatchPlanner::new(capabilities()).expect("planner");
    let mut scratch =
        BatchScratch::with_capacities(BatchScratchCapacities::for_quads(1)).expect("scratch");

    planner
        .build_frame_into(&[primitive], &mut scratch)
        .expect("frame");
    let capacities = scratch.capacities();
    assert!(Arc::strong_count(&pixels) > 1);

    scratch.clear();
    assert_eq!(scratch.frame().batches().len(), 0);
    assert_eq!(scratch.capacities(), capacities);
    assert_eq!(Arc::strong_count(&pixels), 1);

    scratch.release_capacity();
    assert_eq!(scratch.capacities(), BatchScratchCapacities::default());
}

#[test]
fn same_texture_primitives_retain_one_batch_snapshot() {
    let pixels: Arc<[u8]> = Arc::from(vec![255; 16].into_boxed_slice());
    let make_primitive = |x| {
        RenderPrimitive::Quad(RenderQuad {
            item: ItemId::from_raw_for_tests(x as u64 + 1),
            texture: RenderTexture::Image {
                snapshot: ImageSnapshot {
                    changes: Default::default(),
                    id: 500,
                    revision: 0,
                    width: 2,
                    height: 2,
                    pixels: pixels.clone(),
                },
                filter: TextureFilter::Nearest,
                alpha: AlphaMode::Straight,
            },
            source_rect: SpriteRegionRect::new(0, 0, 2, 2).expect("rect"),
            positions: [
                vec2(x as f32, 0.0),
                vec2(x as f32 + 2.0, 0.0),
                vec2(x as f32, 2.0),
                vec2(x as f32 + 2.0, 2.0),
            ],
            color_mod: Color::WHITE,
            color_transform: ColorTransform::identity(),
            state: RenderPrimitiveState::default(),
        })
    };
    let primitives = (0..10).map(make_primitive).collect::<Vec<_>>();
    let planner = BatchPlanner::new(capabilities()).expect("planner");
    let mut scratch = BatchScratch::default();
    planner
        .build_frame_into(&primitives, &mut scratch)
        .expect("frame");

    assert_eq!(scratch.frame().batches().len(), 1);
    assert_eq!(Arc::strong_count(&pixels), 12);
}

fn repeating_mesh(filter: TextureFilter, wrap: MeshWrap, repeat_rect: UvRect) -> RenderPrimitive {
    let mut primitive = render_mesh(1, 4);
    if let RenderPrimitive::Mesh(mesh) = &mut primitive {
        mesh.wrap = wrap;
        mesh.repeat_rect = repeat_rect;
        if let RenderTexture::Image {
            filter: texture_filter,
            ..
        } = &mut mesh.texture
        {
            *texture_filter = filter;
        }
    }
    primitive
}

/// A batch's seams, after checking it draws with the seam program exactly
/// when it has one.
fn seams_of(primitive: RenderPrimitive) -> [f32; 2] {
    let frame = build_render_batches(&[primitive], capabilities()).expect("frame");
    let batch = &frame.batches()[0];
    assert_eq!(batch.program().seams, batch.repeat_seams != [0.0; 2]);
    batch.repeat_seams
}

#[test]
fn a_linear_repeat_with_no_border_blends_its_seams_in_the_shader() {
    let texels = 2.0;
    assert_eq!(
        seams_of(repeating_mesh(
            TextureFilter::Linear,
            MeshWrap::REPEAT,
            UvRect::WHOLE
        )),
        [texels, texels]
    );
    let across = MeshWrap::new(TextureWrap::Repeat, TextureWrap::ClampToEdge);
    assert_eq!(
        seams_of(repeating_mesh(TextureFilter::Linear, across, UvRect::WHOLE)),
        [texels, 0.0],
        "a clamped axis has no seam"
    );
    let bordered_across = UvRect {
        x: 0.25,
        y: 0.0,
        width: 0.5,
        height: 1.0,
    };
    assert_eq!(
        seams_of(repeating_mesh(
            TextureFilter::Linear,
            MeshWrap::REPEAT,
            bordered_across
        )),
        [0.0, texels],
        "the border blends across; nothing does down"
    );
    assert_eq!(
        seams_of(repeating_mesh(
            TextureFilter::Nearest,
            MeshWrap::REPEAT,
            UvRect::WHOLE
        )),
        [0.0, 0.0],
        "nearest sampling never reads two texels"
    );
}
