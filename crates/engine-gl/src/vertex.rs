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

use engine_core::{Color, ColorTransform, RenderMesh, RenderPrimitive, RenderQuad, RenderVertex};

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

pub(crate) fn append_primitive_geometry(
    vertices: &mut Vec<f32>,
    indices: &mut Vec<u16>,
    primitive: &RenderPrimitive,
    texture_size: TextureSize,
    palette: f32,
    local_base_vertex: u16,
) {
    match primitive {
        RenderPrimitive::Quad(quad) => push_quad(
            vertices,
            indices,
            quad,
            texture_size,
            palette,
            local_base_vertex,
        ),
        RenderPrimitive::Mesh(mesh) => {
            push_mesh(vertices, indices, mesh, palette, local_base_vertex)
        }
    }
}

fn push_quad(
    vertices: &mut Vec<f32>,
    indices: &mut Vec<u16>,
    quad: &RenderQuad,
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
    let c = quad.color_mod;
    let t = quad.color_transform;
    let [top_left, top_right, bottom_left, bottom_right] = quad.positions;

    push_vertex(
        vertices, top_left.x, top_left.y, FLAT_W, u0, v0, c, t, palette,
    );
    push_vertex(
        vertices,
        top_right.x,
        top_right.y,
        FLAT_W,
        u1,
        v0,
        c,
        t,
        palette,
    );
    push_vertex(
        vertices,
        bottom_left.x,
        bottom_left.y,
        FLAT_W,
        u0,
        v1,
        c,
        t,
        palette,
    );
    push_vertex(
        vertices,
        bottom_right.x,
        bottom_right.y,
        FLAT_W,
        u1,
        v1,
        c,
        t,
        palette,
    );
    indices.extend_from_slice(&[base, base + 1, base + 2, base + 2, base + 1, base + 3]);
}

fn push_mesh(
    vertices: &mut Vec<f32>,
    indices: &mut Vec<u16>,
    mesh: &RenderMesh,
    palette: f32,
    base: u16,
) {
    for vertex in mesh.vertices() {
        push_render_vertex(vertices, vertex, palette);
    }
    indices.extend(mesh.indices().iter().map(|index| base + *index as u16));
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
