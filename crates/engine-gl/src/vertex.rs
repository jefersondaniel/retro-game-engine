//! Primitive geometry expansion for the shared OpenGL-family vertex stream.
//!
//! The emitted vertex format is the canonical 17-float layout consumed by the
//! shader contract. `a_position` carries x, y and the homogeneous weight `w`
//! the shader outputs as clip-space w (ADR 0058): 1 for quads and flat meshes. `a_color_fx` carries invert, desaturate, and the red and
//! green grayscale weights (blue is the remainder, ADR 0032). The last float
//! is the palette row coordinate of indexed draws (ADR 0030), constant across
//! a primitive and 0 for other textures. Hosts upload the resulting slices
//! through their own GL API; this module only writes CPU-side vertex and index
//! data.

use engine_core::host::QuadDraw;
use engine_core::{Color, ColorTransform, RenderMesh, RenderPrimitive, RenderVertex};

use crate::layout::{VertexAttribute, VertexComponentType, VertexLayout, VertexSemantic};
use crate::texture::TextureSize;

pub const FLOATS_PER_VERTEX: usize = 17;
pub const VERTICES_PER_QUAD: usize = 4;
pub const INDICES_PER_QUAD: usize = 6;
pub const DEFAULT_MAX_QUADS_PER_BATCH: usize = 4096;
/// Exactly one full default quad run, so the quad cap, not the byte cap,
/// splits uniform quad batches.
pub const DEFAULT_MAX_GEOMETRY_BYTES_PER_BATCH: usize = DEFAULT_MAX_QUADS_PER_BATCH
    * (VERTICES_PER_QUAD * FLOATS_PER_VERTEX * F32_SIZE
        + INDICES_PER_QUAD * std::mem::size_of::<u16>());
#[deprecated(note = "use DEFAULT_MAX_GEOMETRY_BYTES_PER_BATCH")]
#[doc(hidden)]
pub const DEFAULT_MAX_UPLOAD_BYTES_PER_BATCH: usize = DEFAULT_MAX_GEOMETRY_BYTES_PER_BATCH;

const F32_SIZE: usize = std::mem::size_of::<f32>();
/// The homogeneous weight of everything drawn flat: quads, and mesh vertices
/// that don't set one.
const FLAT_W: f32 = 1.0;

const STANDARD_ATTRIBUTES: [VertexAttribute; 6] = [
    VertexAttribute {
        semantic: VertexSemantic::Position,
        name: "a_position",
        component_type: VertexComponentType::F32,
        components: 3,
        normalized: false,
        offset_bytes: 0,
    },
    VertexAttribute {
        semantic: VertexSemantic::TexCoord,
        name: "a_tex_coord",
        component_type: VertexComponentType::F32,
        components: 2,
        normalized: false,
        offset_bytes: 3 * F32_SIZE,
    },
    VertexAttribute {
        semantic: VertexSemantic::Color,
        name: "a_color",
        component_type: VertexComponentType::F32,
        components: 4,
        normalized: false,
        offset_bytes: 5 * F32_SIZE,
    },
    VertexAttribute {
        semantic: VertexSemantic::ColorAdd,
        name: "a_color_add",
        component_type: VertexComponentType::F32,
        components: 3,
        normalized: false,
        offset_bytes: 9 * F32_SIZE,
    },
    VertexAttribute {
        semantic: VertexSemantic::ColorFx,
        name: "a_color_fx",
        component_type: VertexComponentType::F32,
        components: 4,
        normalized: false,
        offset_bytes: 12 * F32_SIZE,
    },
    VertexAttribute {
        semantic: VertexSemantic::Palette,
        name: "a_palette",
        component_type: VertexComponentType::F32,
        components: 1,
        normalized: false,
        offset_bytes: 16 * F32_SIZE,
    },
];

pub const STANDARD_VERTEX_LAYOUT: VertexLayout =
    VertexLayout::new(FLOATS_PER_VERTEX * F32_SIZE, &STANDARD_ATTRIBUTES);

pub(crate) fn primitive_vertex_count(primitive: &RenderPrimitive) -> usize {
    match primitive {
        RenderPrimitive::Quad(_) => VERTICES_PER_QUAD,
        RenderPrimitive::Mesh(mesh) => mesh.vertex_count(),
    }
}

pub(crate) fn primitive_index_count(primitive: &RenderPrimitive) -> usize {
    match primitive {
        RenderPrimitive::Quad(_) => INDICES_PER_QUAD,
        RenderPrimitive::Mesh(mesh) => mesh.indices().len(),
    }
}

pub(crate) fn push_quad(
    vertices: &mut Vec<f32>,
    indices: &mut Vec<u16>,
    quad: &QuadDraw<'_>,
    texture_size: TextureSize,
    palette: f32,
    base: u16,
) {
    let width = texture_size.width_px() as f32;
    let height = texture_size.height_px() as f32;
    let u0 = quad.source_rect.x as f32 / width;
    let v0 = quad.source_rect.y as f32 / height;
    let u1 = (quad.source_rect.x + quad.source_rect.width) as f32 / width;
    let v1 = (quad.source_rect.y + quad.source_rect.height) as f32 / height;
    let [top_left, top_right, bottom_left, bottom_right] = quad.positions;
    // What every vertex of the quad shares, after its position and texture
    // coordinate: written once, copied into each.
    let shared = shared_attributes(quad.color_mod, quad.color_transform, palette);
    let corner = |x: f32, y: f32, u: f32, v: f32| {
        let mut vertex = [0.0; FLOATS_PER_VERTEX];
        vertex[..POSITION_AND_UV_FLOATS].copy_from_slice(&[x, y, FLAT_W, u, v]);
        vertex[POSITION_AND_UV_FLOATS..].copy_from_slice(&shared);
        vertex
    };
    let corners = [
        corner(top_left.x, top_left.y, u0, v0),
        corner(top_right.x, top_right.y, u1, v0),
        corner(bottom_left.x, bottom_left.y, u0, v1),
        corner(bottom_right.x, bottom_right.y, u1, v1),
    ];
    vertices.extend_from_slice(corners.as_flattened());
    indices.extend_from_slice(&[base, base + 1, base + 2, base + 2, base + 1, base + 3]);
}

/// Floats of a vertex before its color: position with `w`, then texture
/// coordinate.
const POSITION_AND_UV_FLOATS: usize = 5;

/// A vertex's floats after its position and texture coordinate.
fn shared_attributes(
    color: Color,
    transform: ColorTransform,
    palette: f32,
) -> [f32; FLOATS_PER_VERTEX - POSITION_AND_UV_FLOATS] {
    let add = transform.add_color();
    let weights = transform.grayscale_weights();
    [
        color.r,
        color.g,
        color.b,
        color.a,
        add.r,
        add.g,
        add.b,
        if transform.is_inverted() { 1.0 } else { 0.0 },
        transform.desaturate_amount(),
        weights.red(),
        weights.green(),
        palette,
    ]
}

/// Write `mesh`'s vertices and indices, and return whether every vertex it
/// wrote is untinted: its color exactly white and its `w` exactly 1. A
/// constant color interpolated in perspective is `interp(c/w) / interp(1/w)`,
/// which an fp16 GPU need not return as exactly 1.0, so a mesh drawn in
/// perspective keeps the general program (ADR 0086).
pub(crate) fn push_mesh(
    vertices: &mut Vec<f32>,
    indices: &mut Vec<u16>,
    mesh: &RenderMesh,
    palette: f32,
    base: u16,
) -> bool {
    let mut untinted = true;
    for vertex in mesh.vertices() {
        untinted &= is_white(vertex.color) && vertex.w == FLAT_W;
        push_render_vertex(vertices, vertex, palette);
    }
    indices.extend(mesh.indices().iter().map(|index| base + *index as u16));
    untinted
}

/// Whether `color` leaves what it multiplies unchanged, exactly: the tint
/// an untinted program assumes.
pub(crate) fn is_white(color: Color) -> bool {
    color == Color::WHITE
}

fn push_render_vertex(vertices: &mut Vec<f32>, vertex: RenderVertex, palette: f32) {
    push_vertex(
        vertices,
        vertex.position.x,
        vertex.position.y,
        vertex.w,
        vertex.uv.x,
        vertex.uv.y,
        vertex.color,
        vertex.color_transform,
        palette,
    );
}

#[allow(clippy::too_many_arguments)]
fn push_vertex(
    vertices: &mut Vec<f32>,
    x: f32,
    y: f32,
    w: f32,
    u: f32,
    v: f32,
    color: Color,
    transform: ColorTransform,
    palette: f32,
) {
    let add = transform.add_color();
    let weights = transform.grayscale_weights();
    vertices.extend_from_slice(&[
        x,
        y,
        w,
        u,
        v,
        color.r,
        color.g,
        color.b,
        color.a,
        add.r,
        add.g,
        add.b,
        if transform.is_inverted() { 1.0 } else { 0.0 },
        transform.desaturate_amount(),
        weights.red(),
        weights.green(),
        palette,
    ]);
}
