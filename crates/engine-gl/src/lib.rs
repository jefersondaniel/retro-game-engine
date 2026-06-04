//! Shared OpenGL-family quad batching model.
//!
//! This crate is intentionally pure Rust: it plans contiguous batches and
//! expands retained `RenderQuad`s into simple vertex streams, but it never owns
//! a GL context, framebuffer, host window, or backend-native handle. Host
//! runners provide capabilities and consume the resulting spans with their own
//! WebGL/OpenGL calls.

use engine_core::{
    BitmapFontPageTexture, Color, ColorTransform, GlyphAtlasTexture, ImageSnapshot, RenderMesh,
    RenderPrimitive, RenderPrimitiveState, RenderQuad, RenderTexture, RenderVertex, TextureFilter,
    TextureWrap,
};

pub const FLOATS_PER_VERTEX: usize = 13;
pub const VERTICES_PER_QUAD: usize = 4;
pub const INDICES_PER_QUAD: usize = 6;
pub const DEFAULT_MAX_QUADS_PER_BATCH: usize = 4096;
pub const DEFAULT_MAX_UPLOAD_BYTES_PER_BATCH: usize = 1_048_576;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlPath {
    DynamicVertex,
    Advanced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlCapabilities {
    pub advanced: bool,
    pub max_quads_per_batch: usize,
}

impl GlCapabilities {
    pub fn fallback() -> Self {
        Self {
            advanced: false,
            max_quads_per_batch: DEFAULT_MAX_QUADS_PER_BATCH,
        }
    }

    pub fn selected_path(self) -> GlPath {
        if self.advanced {
            GlPath::Advanced
        } else {
            GlPath::DynamicVertex
        }
    }

    fn chunk_limit(self) -> usize {
        self.max_quads_per_batch.max(1)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum BatchTextureKey {
    Image {
        id: u64,
    },
    PaletteVariant {
        id: u64,
    },
    GlyphAtlas {
        id: u64,
        version: u64,
    },
    BitmapFontPage {
        font_id: u64,
        page_id: u32,
        revision: u64,
    },
}

#[derive(Debug, Clone)]
pub enum BatchTexture {
    Image(ImageSnapshot),
    PaletteVariant {
        snapshot: ImageSnapshot,
        version: u64,
    },
    GlyphAtlas(GlyphAtlasTexture),
    BitmapFontPage(BitmapFontPageTexture),
}

impl BatchTexture {
    pub fn key(&self) -> BatchTextureKey {
        match self {
            Self::Image(snapshot) => BatchTextureKey::Image { id: snapshot.id },
            Self::PaletteVariant { snapshot, .. } => {
                BatchTextureKey::PaletteVariant { id: snapshot.id }
            }
            Self::GlyphAtlas(page) => BatchTextureKey::GlyphAtlas {
                id: page.id,
                version: page.version,
            },
            Self::BitmapFontPage(page) => BatchTextureKey::BitmapFontPage {
                font_id: page.font_id,
                page_id: page.page_id,
                revision: page.revision,
            },
        }
    }

    pub fn dimensions(&self) -> (u32, u32) {
        match self {
            Self::Image(snapshot) | Self::PaletteVariant { snapshot, .. } => {
                (snapshot.width, snapshot.height)
            }
            Self::GlyphAtlas(page) => (page.width, page.height),
            Self::BitmapFontPage(page) => (page.width, page.height),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchKey {
    pub texture: BatchTextureKey,
    pub filter: TextureFilter,
    pub wrap: TextureWrap,
    pub path: GlPath,
    pub state: RenderPrimitiveState,
}

#[derive(Debug, Clone)]
pub struct Batch {
    pub key: BatchKey,
    pub texture: BatchTexture,
    pub start_vertex: usize,
    pub vertex_count: usize,
    pub start_index: usize,
    pub index_count: usize,
    pub quad_count: usize,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BatchStats {
    pub extracted_quads: u32,
    pub batches: u32,
    pub draw_calls: u32,
    pub texture_uploads: u32,
    pub buffer_uploads: u32,
    pub uploaded_vertex_bytes: u32,
    pub path: RenderPathStats,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RenderPathStats {
    #[default]
    DynamicVertex,
    Advanced,
}

#[derive(Debug, Clone, Default)]
pub struct BatchFrame {
    pub vertices: Vec<f32>,
    pub indices: Vec<u16>,
    pub batches: Vec<Batch>,
    pub stats: BatchStats,
}

pub fn build_quad_batches(quads: &[RenderQuad], capabilities: GlCapabilities) -> BatchFrame {
    let primitives = quads
        .iter()
        .cloned()
        .map(RenderPrimitive::Quad)
        .collect::<Vec<_>>();
    build_render_batches(&primitives, capabilities)
}

pub fn build_render_batches(
    primitives: &[RenderPrimitive],
    capabilities: GlCapabilities,
) -> BatchFrame {
    let path = capabilities.selected_path();
    let mut frame = BatchFrame::default();
    frame.stats.extracted_quads = primitives.len() as u32;
    frame.stats.path = match path {
        GlPath::DynamicVertex => RenderPathStats::DynamicVertex,
        GlPath::Advanced => RenderPathStats::Advanced,
    };

    let limit = capabilities.chunk_limit();
    for primitive in primitives {
        let render_texture = primitive_texture(primitive);
        let texture = batch_texture(render_texture);
        let key = BatchKey {
            texture: texture.key(),
            filter: texture_filter(render_texture),
            wrap: primitive_wrap(primitive),
            path,
            state: primitive_state(primitive),
        };
        let needed_vertices = primitive_vertex_count(primitive);
        let needed_indices = primitive_index_count(primitive);
        let needs_new_batch = needs_new_batch(&frame, &key, needed_vertices, needed_indices, limit);
        if needs_new_batch {
            frame.batches.push(Batch {
                key,
                texture: texture.clone(),
                start_vertex: frame.vertices.len() / FLOATS_PER_VERTEX,
                vertex_count: 0,
                start_index: frame.indices.len(),
                index_count: 0,
                quad_count: 0,
            });
        }

        let local_base_vertex = frame
            .batches
            .last()
            .map(|batch| batch.vertex_count)
            .unwrap_or_default();
        match primitive {
            RenderPrimitive::Quad(quad) => push_quad(
                &mut frame.vertices,
                &mut frame.indices,
                quad,
                &texture,
                local_base_vertex as u16,
            ),
            RenderPrimitive::Mesh(mesh) => push_mesh(
                &mut frame.vertices,
                &mut frame.indices,
                mesh,
                local_base_vertex as u16,
            ),
        }
        let batch = frame
            .batches
            .last_mut()
            .expect("batch should exist after insertion");
        batch.vertex_count += needed_vertices;
        batch.index_count += needed_indices;
        batch.quad_count += match primitive {
            RenderPrimitive::Quad(_) => 1,
            RenderPrimitive::Mesh(_) => 0,
        };
        debug_assert_eq!(
            batch.start_vertex + batch.vertex_count,
            frame.vertices.len() / FLOATS_PER_VERTEX
        );
        debug_assert!(local_base_vertex <= u16::MAX as usize);
    }

    frame.stats.batches = frame.batches.len() as u32;
    frame.stats.draw_calls = frame.stats.batches;
    frame.stats.uploaded_vertex_bytes = (frame.vertices.len() * std::mem::size_of::<f32>()) as u32;
    if !frame.vertices.is_empty() || !frame.indices.is_empty() {
        frame.stats.buffer_uploads = 1;
    }
    frame
}

fn needs_new_batch(
    frame: &BatchFrame,
    key: &BatchKey,
    needed_vertices: usize,
    needed_indices: usize,
    quad_limit: usize,
) -> bool {
    let Some(batch) = frame.batches.last() else {
        return true;
    };
    if &batch.key != key || batch.quad_count >= quad_limit {
        return true;
    }
    if batch.vertex_count + needed_vertices > u16::MAX as usize + 1 {
        return true;
    }
    let upload_bytes =
        (batch.vertex_count + needed_vertices) * FLOATS_PER_VERTEX * std::mem::size_of::<f32>()
            + (batch.index_count + needed_indices) * std::mem::size_of::<u16>();
    upload_bytes > DEFAULT_MAX_UPLOAD_BYTES_PER_BATCH
}

fn primitive_texture(primitive: &RenderPrimitive) -> &RenderTexture {
    match primitive {
        RenderPrimitive::Quad(quad) => &quad.texture,
        RenderPrimitive::Mesh(mesh) => &mesh.texture,
    }
}

fn primitive_wrap(primitive: &RenderPrimitive) -> TextureWrap {
    match primitive {
        RenderPrimitive::Quad(_) => TextureWrap::ClampToEdge,
        RenderPrimitive::Mesh(mesh) => mesh.wrap,
    }
}

fn primitive_state(primitive: &RenderPrimitive) -> RenderPrimitiveState {
    match primitive {
        RenderPrimitive::Quad(quad) => quad.state,
        RenderPrimitive::Mesh(mesh) => mesh.state,
    }
}

fn primitive_vertex_count(primitive: &RenderPrimitive) -> usize {
    match primitive {
        RenderPrimitive::Quad(_) => VERTICES_PER_QUAD,
        RenderPrimitive::Mesh(mesh) => mesh.vertices.len(),
    }
}

fn primitive_index_count(primitive: &RenderPrimitive) -> usize {
    match primitive {
        RenderPrimitive::Quad(_) => INDICES_PER_QUAD,
        RenderPrimitive::Mesh(mesh) => mesh.indices.len(),
    }
}

fn batch_texture(texture: &RenderTexture) -> BatchTexture {
    match texture {
        RenderTexture::Image { snapshot, .. } => BatchTexture::Image(snapshot.clone()),
        RenderTexture::PaletteVariant {
            snapshot, revision, ..
        } => BatchTexture::PaletteVariant {
            snapshot: snapshot.clone(),
            version: *revision,
        },
        RenderTexture::GlyphAtlas { page, .. } => BatchTexture::GlyphAtlas(page.clone()),
        RenderTexture::BitmapFontPage { page, .. } => BatchTexture::BitmapFontPage(page.clone()),
    }
}

fn texture_filter(texture: &RenderTexture) -> TextureFilter {
    match texture {
        RenderTexture::Image { filter, .. }
        | RenderTexture::PaletteVariant { filter, .. }
        | RenderTexture::GlyphAtlas { filter, .. }
        | RenderTexture::BitmapFontPage { filter, .. } => *filter,
    }
}

fn push_quad(
    vertices: &mut Vec<f32>,
    indices: &mut Vec<u16>,
    quad: &RenderQuad,
    texture: &BatchTexture,
    base: u16,
) {
    let (width, height) = texture.dimensions();
    let u0 = quad.source_rect.x as f32 / width as f32;
    let v0 = quad.source_rect.y as f32 / height as f32;
    let u1 = (quad.source_rect.x + quad.source_rect.width) as f32 / width as f32;
    let v1 = (quad.source_rect.y + quad.source_rect.height) as f32 / height as f32;
    let c = quad.color_mod;
    let t = quad.color_transform;
    let [top_left, top_right, bottom_left, bottom_right] = quad.positions;

    push_vertex(vertices, top_left.x, top_left.y, u0, v0, c, t);
    push_vertex(vertices, top_right.x, top_right.y, u1, v0, c, t);
    push_vertex(vertices, bottom_left.x, bottom_left.y, u0, v1, c, t);
    push_vertex(vertices, bottom_right.x, bottom_right.y, u1, v1, c, t);
    indices.extend_from_slice(&[base, base + 1, base + 2, base + 2, base + 1, base + 3]);
}

fn push_mesh(vertices: &mut Vec<f32>, indices: &mut Vec<u16>, mesh: &RenderMesh, base: u16) {
    for vertex in &mesh.vertices {
        push_render_vertex(vertices, *vertex);
    }
    indices.extend(mesh.indices.iter().map(|index| base + *index as u16));
}

fn push_render_vertex(vertices: &mut Vec<f32>, vertex: RenderVertex) {
    push_vertex(
        vertices,
        vertex.position.x,
        vertex.position.y,
        vertex.uv.x,
        vertex.uv.y,
        vertex.color,
        vertex.color_transform,
    );
}

fn push_vertex(
    vertices: &mut Vec<f32>,
    x: f32,
    y: f32,
    u: f32,
    v: f32,
    color: Color,
    transform: ColorTransform,
) {
    let add = transform.add_color();
    vertices.extend_from_slice(&[
        x,
        y,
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
    ]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    use engine_core::{
        vec2, AtlasRegionRect, BitmapFontPageTexture, BlendMode, ImageSnapshot, ItemId,
        RenderClipRect, RenderMesh, RenderPrimitive, RenderPrimitiveState, RenderTexture,
        RenderVertex, TextureWrap,
    };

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
                    id: 10 + id_offset,
                    width: 2,
                    height: 2,
                    pixels: Arc::from(vec![255; 16].into_boxed_slice()),
                },
                filter,
            },
            source_rect: AtlasRegionRect::new(0, 0, 2, 2).expect("rect"),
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
            },
            source_rect: AtlasRegionRect::new(source_x, 0, 2, 2).expect("rect"),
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

    #[test]
    fn contiguous_compatible_quads_merge() {
        let quads = vec![image_quad(1, 0.0), image_quad(1, 2.0)];
        let frame = build_quad_batches(&quads, GlCapabilities::fallback());
        assert_eq!(frame.batches.len(), 1);
        assert_eq!(frame.batches[0].quad_count, 2);
    }

    #[test]
    fn interleaved_textures_preserve_order() {
        let quads = vec![image_quad(1, 0.0), image_quad(2, 2.0), image_quad(1, 4.0)];
        let frame = build_quad_batches(&quads, GlCapabilities::fallback());
        assert_eq!(frame.batches.len(), 3);
    }

    #[test]
    fn chunk_limit_splits_large_runs() {
        let quads = vec![image_quad(1, 0.0); 3];
        let frame = build_quad_batches(
            &quads,
            GlCapabilities {
                advanced: false,
                max_quads_per_batch: 2,
            },
        );
        assert_eq!(frame.batches.len(), 2);
        assert_eq!(frame.batches[0].quad_count, 2);
        assert_eq!(frame.batches[1].quad_count, 1);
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
        let frame = build_quad_batches(&quads, GlCapabilities::fallback());
        assert_eq!(frame.batches.len(), 2);
    }

    #[test]
    fn color_is_vertex_data_not_batch_key() {
        let red = Color::rgba(1.0, 0.0, 0.0, 1.0);
        let blue = Color::rgba(0.0, 0.0, 1.0, 0.5);
        let quads = vec![
            image_quad_with(
                1,
                0.0,
                TextureFilter::Nearest,
                red,
                ColorTransform::identity(),
            ),
            image_quad_with(
                1,
                2.0,
                TextureFilter::Nearest,
                blue,
                ColorTransform::identity(),
            ),
        ];
        let frame = build_quad_batches(&quads, GlCapabilities::fallback());
        assert_eq!(frame.batches.len(), 1);
        let second_quad_first_vertex = VERTICES_PER_QUAD * FLOATS_PER_VERTEX;
        assert_eq!(
            &frame.vertices[second_quad_first_vertex + 4..second_quad_first_vertex + 8],
            &[blue.r, blue.g, blue.b, blue.a]
        );
    }

    #[test]
    fn color_transform_is_vertex_data_not_batch_key() {
        let flash = ColorTransform::flash(Color::rgb(0.5, 0.25, 0.0));
        let grayscale_invert = ColorTransform::grayscale(0.75).with_invert();
        let quads = vec![
            image_quad_with(1, 0.0, TextureFilter::Nearest, Color::WHITE, flash),
            image_quad_with(
                1,
                2.0,
                TextureFilter::Nearest,
                Color::WHITE,
                grayscale_invert,
            ),
        ];

        let frame = build_quad_batches(&quads, GlCapabilities::fallback());

        assert_eq!(frame.batches.len(), 1);
        assert_eq!(frame.vertices[8..13], [0.5, 0.25, 0.0, 0.0, 0.0]);
        let second_quad_first_vertex = VERTICES_PER_QUAD * FLOATS_PER_VERTEX;
        assert_eq!(
            frame.vertices[second_quad_first_vertex + 8..second_quad_first_vertex + 13],
            [0.0, 0.0, 0.0, 1.0, 0.75]
        );
    }

    #[test]
    fn full_default_quad_run_stays_one_batch_at_new_stride() {
        let quads = vec![image_quad(1, 0.0); DEFAULT_MAX_QUADS_PER_BATCH];

        let frame = build_quad_batches(&quads, GlCapabilities::fallback());

        assert_eq!(frame.batches.len(), 1);
        assert_eq!(frame.batches[0].quad_count, DEFAULT_MAX_QUADS_PER_BATCH);
        assert_eq!(
            frame.stats.uploaded_vertex_bytes as usize,
            DEFAULT_MAX_QUADS_PER_BATCH
                * VERTICES_PER_QUAD
                * FLOATS_PER_VERTEX
                * std::mem::size_of::<f32>()
        );
    }

    #[test]
    fn vertex_stride_and_transform_offsets_match_layout_contract() {
        let transform = ColorTransform::flash(Color::rgba(0.2, 0.3, 0.4, 0.5))
            .desaturate(0.6)
            .with_invert();
        let quad = image_quad_with(
            1,
            0.0,
            TextureFilter::Nearest,
            Color::rgba(0.7, 0.8, 0.9, 1.0),
            transform,
        );

        let frame = build_quad_batches(&[quad], GlCapabilities::fallback());

        assert_eq!(FLOATS_PER_VERTEX, 13);
        assert_eq!(frame.vertices.len(), VERTICES_PER_QUAD * FLOATS_PER_VERTEX);
        assert_eq!(frame.vertices[0..2], [0.0, 0.0]);
        assert_eq!(frame.vertices[2..4], [0.0, 0.0]);
        assert_eq!(frame.vertices[4..8], [0.7, 0.8, 0.9, 1.0]);
        assert_eq!(frame.vertices[8..11], [0.2, 0.3, 0.4]);
        assert_eq!(frame.vertices[11..13], [1.0, 0.6]);
    }

    #[test]
    fn bitmap_font_source_rect_and_color_do_not_split_batches() {
        let quads = vec![
            bitmap_font_quad(7, 0, 1, 0.0, 0, Color::WHITE),
            bitmap_font_quad(7, 0, 1, 2.0, 2, Color::rgba(1.0, 0.0, 0.0, 0.5)),
        ];

        let frame = build_quad_batches(&quads, GlCapabilities::fallback());

        assert_eq!(frame.batches.len(), 1);
        assert_eq!(frame.batches[0].quad_count, 2);
    }

    #[test]
    fn bitmap_font_page_identity_and_revision_split_batches() {
        let quads = vec![
            bitmap_font_quad(7, 0, 1, 0.0, 0, Color::WHITE),
            bitmap_font_quad(7, 1, 1, 2.0, 0, Color::WHITE),
            bitmap_font_quad(7, 1, 2, 4.0, 0, Color::WHITE),
        ];

        let frame = build_quad_batches(&quads, GlCapabilities::fallback());

        assert_eq!(frame.batches.len(), 3);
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

        let frame = build_quad_batches(&[first, second], GlCapabilities::fallback());

        assert_eq!(frame.batches.len(), 1);
        assert_eq!(&frame.vertices[0..2], &[0.0, 0.0]);
        assert_eq!(
            &frame.vertices[FLOATS_PER_VERTEX..FLOATS_PER_VERTEX + 2],
            &[2.0, 1.0]
        );
        let second_quad_first_vertex = VERTICES_PER_QUAD * FLOATS_PER_VERTEX;
        assert_eq!(
            &frame.vertices[second_quad_first_vertex..second_quad_first_vertex + 2],
            &[4.0, 0.0]
        );
    }

    #[test]
    fn advanced_and_fallback_keep_batch_spans() {
        let quads = vec![image_quad(1, 0.0), image_quad(1, 2.0)];
        let fallback = build_quad_batches(&quads, GlCapabilities::fallback());
        let advanced = build_quad_batches(
            &quads,
            GlCapabilities {
                advanced: true,
                max_quads_per_batch: DEFAULT_MAX_QUADS_PER_BATCH,
            },
        );
        assert_eq!(fallback.batches.len(), advanced.batches.len());
        assert_eq!(fallback.vertices, advanced.vertices);
    }

    fn render_mesh(id: u64, vertex_count: usize) -> RenderPrimitive {
        let vertices = (0..vertex_count)
            .map(|index| RenderVertex {
                position: vec2(index as f32, 0.0),
                uv: vec2(0.0, 0.0),
                color: Color::WHITE,
                color_transform: ColorTransform::identity(),
            })
            .collect::<Vec<_>>();
        RenderPrimitive::Mesh(RenderMesh {
            item: ItemId::from_raw_for_tests(id),
            texture: RenderTexture::Image {
                snapshot: ImageSnapshot {
                    id: 99,
                    width: 2,
                    height: 2,
                    pixels: Arc::from(vec![255; 16].into_boxed_slice()),
                },
                filter: TextureFilter::Nearest,
            },
            wrap: TextureWrap::ClampToEdge,
            vertices,
            indices: vec![0, (vertex_count / 2) as u32, (vertex_count - 1) as u32],
            state: RenderPrimitiveState::default(),
        })
    }

    #[test]
    fn mesh_indices_are_rebased_and_split_before_u16_overflow() {
        let first = render_mesh(1, 40_000);
        let second = render_mesh(2, 40_000);

        let frame = build_render_batches(&[first, second], GlCapabilities::fallback());

        assert_eq!(frame.batches.len(), 2);
        assert_eq!(frame.batches[0].index_count, 3);
        assert_eq!(frame.batches[1].index_count, 3);
        assert_eq!(frame.indices[0], 0);
        assert_eq!(frame.indices[2], 39_999);
        assert_eq!(frame.indices[3], 0);
        assert_eq!(frame.indices[5], 39_999);
    }

    #[test]
    fn wrap_state_splits_batches() {
        let first = render_mesh(1, 4);
        let mut second = render_mesh(2, 4);
        if let RenderPrimitive::Mesh(mesh) = &mut second {
            mesh.wrap = TextureWrap::Repeat;
        }

        let frame = build_render_batches(&[first, second], GlCapabilities::fallback());

        assert_eq!(frame.batches.len(), 2);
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

        let frame = build_quad_batches(&[first, second, third], GlCapabilities::fallback());

        assert_eq!(frame.batches.len(), 3);
    }

    #[test]
    fn interleaved_render_state_preserves_order() {
        let a1 = image_quad(1, 0.0);
        let mut b = image_quad(1, 2.0);
        b.state.blend = BlendMode::Multiply;
        let a2 = image_quad(1, 4.0);

        let frame = build_quad_batches(&[a1, b, a2], GlCapabilities::fallback());

        assert_eq!(frame.batches.len(), 3);
        assert_eq!(frame.batches[0].key.state.blend, BlendMode::Alpha);
        assert_eq!(frame.batches[1].key.state.blend, BlendMode::Multiply);
        assert_eq!(frame.batches[2].key.state.blend, BlendMode::Alpha);
    }
}
