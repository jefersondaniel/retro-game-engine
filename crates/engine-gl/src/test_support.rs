//! Focused test fixtures for semantic OpenGL-family planning tests.
//!
//! This module is compiled only for crate tests. It builds platform-neutral
//! `engine-core` primitives, drawable frame targets, and owned `BatchFrame`
//! values so cross-module tests can exercise the same semantic plans that host
//! runners consume. It intentionally stays small: no backend handles, no raw GL
//! constants, and no production test API are exposed from `engine-gl`.

#![allow(deprecated)]

use std::sync::Arc;

use engine_core::{
    uvec2, vec2, AlphaMode, BitmapFontPageTexture, BlendMode, Color, ColorTransform,
    GlyphAtlasTexture, ImageSnapshot, ItemId, MeshGeometry, MeshVertex, RenderClipRect, RenderMesh,
    RenderPrimitive, RenderPrimitiveState, RenderQuad, RenderTexture, SpriteRegionRect,
    TextureFilter, TextureWrap, ViewportConfig,
};

use crate::{
    build_render_batches, BatchFrame, FramebufferIntent, GlCapabilities, GlFrameTarget, GlLimits,
    GlLogicalResolution, ScissorOrigin,
};

pub(crate) fn webgl1_capabilities() -> GlCapabilities {
    GlCapabilities::webgl1(GlLimits::baseline_2d())
}

pub(crate) fn drawable_target(width: u32, height: u32) -> GlFrameTarget {
    drawable_target_with_intent(width, height, FramebufferIntent::UseCurrentDrawable)
}

pub(crate) fn drawable_target_with_intent(
    width: u32,
    height: u32,
    intent: FramebufferIntent,
) -> GlFrameTarget {
    let fit =
        ViewportConfig::stretch(uvec2(width, height)).fit_to_physical_output(uvec2(width, height));
    GlFrameTarget::drawable(
        fit,
        GlLogicalResolution::new(width, height),
        intent,
        ScissorOrigin::UpperLeft,
    )
    .expect("drawable target")
}

pub(crate) fn letterboxed_target(
    logical_width: u32,
    logical_height: u32,
    physical_width: u32,
    physical_height: u32,
    intent: FramebufferIntent,
) -> GlFrameTarget {
    let fit = ViewportConfig::letterbox(uvec2(logical_width, logical_height))
        .fit_to_physical_output(uvec2(physical_width, physical_height));
    GlFrameTarget::drawable(
        fit,
        GlLogicalResolution::new(logical_width, logical_height),
        intent,
        ScissorOrigin::UpperLeft,
    )
    .expect("letterboxed drawable target")
}

pub(crate) fn batch_frame(primitives: &[RenderPrimitive]) -> BatchFrame {
    build_render_batches(primitives, webgl1_capabilities()).expect("batch frame")
}

pub(crate) fn image_quad(id: u64, x: f32) -> RenderPrimitive {
    image_quad_with(
        id,
        x,
        TextureFilter::Nearest,
        RenderPrimitiveState::default(),
    )
}

pub(crate) fn image_quad_with(
    id: u64,
    x: f32,
    filter: TextureFilter,
    state: RenderPrimitiveState,
) -> RenderPrimitive {
    RenderPrimitive::Quad(RenderQuad {
        item: ItemId::from_raw_for_tests(id),
        texture: RenderTexture::Image {
            snapshot: ImageSnapshot {
                changes: Default::default(),
                id,
                revision: 0,
                width: 2,
                height: 2,
                pixels: Arc::from(vec![id as u8; 16].into_boxed_slice()),
            },
            filter,
            alpha: AlphaMode::Straight,
        },
        source_rect: SpriteRegionRect::new(0, 0, 2, 2).expect("source rect"),
        positions: quad_positions(x),
        color_mod: Color::WHITE,
        color_transform: ColorTransform::identity(),
        state,
    })
}

pub(crate) fn image_quad_with_pixels(id: u64, x: f32, pixels: Arc<[u8]>) -> RenderPrimitive {
    RenderPrimitive::Quad(RenderQuad {
        item: ItemId::from_raw_for_tests(id),
        texture: RenderTexture::Image {
            snapshot: ImageSnapshot {
                changes: Default::default(),
                id,
                revision: 0,
                width: 2,
                height: 2,
                pixels,
            },
            filter: TextureFilter::Nearest,
            alpha: AlphaMode::Straight,
        },
        source_rect: SpriteRegionRect::new(0, 0, 2, 2).expect("source rect"),
        positions: quad_positions(x),
        color_mod: Color::WHITE,
        color_transform: ColorTransform::identity(),
        state: RenderPrimitiveState::default(),
    })
}

/// A quad whose texture changes pixels with `revision` (a glyph atlas page).
pub(crate) fn revisioned_quad(
    id: u64,
    revision: u64,
    x: f32,
    filter: TextureFilter,
) -> RenderPrimitive {
    RenderPrimitive::Quad(RenderQuad {
        item: ItemId::from_raw_for_tests(id),
        texture: RenderTexture::GlyphAtlas {
            page: engine_core::GlyphAtlasTexture {
                changes: Default::default(),
                id,
                version: revision,
                width: 2,
                height: 2,
                pixels: Arc::from(vec![revision as u8; 16].into_boxed_slice()),
            },
            filter,
        },
        source_rect: SpriteRegionRect::new(0, 0, 2, 2).expect("source rect"),
        positions: quad_positions(x),
        color_mod: Color::WHITE,
        color_transform: ColorTransform::identity(),
        state: RenderPrimitiveState::default(),
    })
}

pub(crate) fn glyph_quad(id: u64, version: u64, x: f32) -> RenderPrimitive {
    RenderPrimitive::Quad(RenderQuad {
        item: ItemId::from_raw_for_tests(id),
        texture: RenderTexture::GlyphAtlas {
            page: GlyphAtlasTexture {
                changes: Default::default(),
                id,
                version,
                width: 2,
                height: 2,
                pixels: Arc::from(vec![version as u8; 16].into_boxed_slice()),
            },
            filter: TextureFilter::Nearest,
        },
        source_rect: SpriteRegionRect::new(0, 0, 2, 2).expect("source rect"),
        positions: quad_positions(x),
        color_mod: Color::WHITE,
        color_transform: ColorTransform::identity(),
        state: RenderPrimitiveState::default(),
    })
}

pub(crate) fn bitmap_quad(font_id: u64, page_id: u32, revision: u64, x: f32) -> RenderPrimitive {
    RenderPrimitive::Quad(RenderQuad {
        item: ItemId::from_raw_for_tests(font_id + page_id as u64),
        texture: RenderTexture::BitmapFontPage {
            page: BitmapFontPageTexture {
                font_id,
                page_id,
                revision,
                width: 2,
                height: 2,
                pixels: Arc::from(vec![revision as u8; 16].into_boxed_slice()),
            },
            filter: TextureFilter::Nearest,
            alpha: AlphaMode::Straight,
        },
        source_rect: SpriteRegionRect::new(0, 0, 2, 2).expect("source rect"),
        positions: quad_positions(x),
        color_mod: Color::WHITE,
        color_transform: ColorTransform::identity(),
        state: RenderPrimitiveState::default(),
    })
}

pub(crate) fn mesh(id: u64, x: f32, vertices: usize, wrap: TextureWrap) -> RenderPrimitive {
    let mesh_vertices = (0..vertices)
        .map(|index| MeshVertex::new(vec2(x + index as f32, 0.0), vec2(0.0, 0.0), Color::WHITE))
        .collect::<Vec<_>>();
    let geometry = MeshGeometry::indexed_triangles(
        mesh_vertices,
        vec![0, (vertices / 2) as u32, (vertices - 1) as u32],
    )
    .expect("test mesh geometry");
    let texture = RenderTexture::Image {
        snapshot: ImageSnapshot {
            changes: Default::default(),
            id,
            revision: 0,
            width: 2,
            height: 2,
            pixels: Arc::from(vec![id as u8; 16].into_boxed_slice()),
        },
        filter: TextureFilter::Nearest,
        alpha: AlphaMode::Straight,
    };
    RenderPrimitive::Mesh(RenderMesh {
        wrap: wrap.into(),
        ..RenderMesh::new(ItemId::from_raw_for_tests(id), texture, geometry)
    })
}

pub(crate) fn outside_clip_state() -> RenderPrimitiveState {
    RenderPrimitiveState {
        blend: BlendMode::Alpha,
        clip: Some(RenderClipRect {
            x: 10_000,
            y: 10_000,
            width: 10,
            height: 10,
        }),
    }
}

pub(crate) fn visible_clip_state(x: i32, y: i32, width: u32, height: u32) -> RenderPrimitiveState {
    RenderPrimitiveState {
        blend: BlendMode::Alpha,
        clip: Some(RenderClipRect {
            x,
            y,
            width,
            height,
        }),
    }
}

pub(crate) fn blended_state(blend: BlendMode) -> RenderPrimitiveState {
    RenderPrimitiveState { blend, clip: None }
}

fn quad_positions(x: f32) -> [engine_core::Vec2; 4] {
    [
        vec2(x, 0.0),
        vec2(x + 2.0, 0.0),
        vec2(x, 2.0),
        vec2(x + 2.0, 2.0),
    ]
}
