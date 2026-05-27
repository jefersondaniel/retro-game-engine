//! Shared OpenGL-family quad batching model.
//!
//! This crate is intentionally pure Rust: it plans contiguous batches and
//! expands retained `RenderQuad`s into simple vertex streams, but it never owns
//! a GL context, framebuffer, host window, or backend-native handle. Host
//! runners provide capabilities and consume the resulting spans with their own
//! WebGL/OpenGL calls.

use engine_core::{
    Color, GlyphAtlasTexture, ImageSnapshot, RenderQuad, RenderTexture, TextureFilter,
};

pub const FLOATS_PER_VERTEX: usize = 8;
pub const VERTICES_PER_QUAD: usize = 6;
pub const DEFAULT_MAX_QUADS_PER_BATCH: usize = 4096;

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BatchTextureKey {
    Image { id: u64 },
    GlyphAtlas { id: u64, version: u64 },
}

#[derive(Debug, Clone)]
pub enum BatchTexture {
    Image(ImageSnapshot),
    GlyphAtlas(GlyphAtlasTexture),
}

impl BatchTexture {
    pub fn key(&self) -> BatchTextureKey {
        match self {
            Self::Image(snapshot) => BatchTextureKey::Image { id: snapshot.id },
            Self::GlyphAtlas(page) => BatchTextureKey::GlyphAtlas {
                id: page.id,
                version: page.version,
            },
        }
    }

    pub fn dimensions(&self) -> (u32, u32) {
        match self {
            Self::Image(snapshot) => (snapshot.width, snapshot.height),
            Self::GlyphAtlas(page) => (page.width, page.height),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchKey {
    pub texture: BatchTextureKey,
    pub filter: TextureFilter,
    pub path: GlPath,
}

#[derive(Debug, Clone)]
pub struct Batch {
    pub key: BatchKey,
    pub texture: BatchTexture,
    pub start_vertex: usize,
    pub vertex_count: usize,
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
    pub batches: Vec<Batch>,
    pub stats: BatchStats,
}

pub fn build_quad_batches(quads: &[RenderQuad], capabilities: GlCapabilities) -> BatchFrame {
    let path = capabilities.selected_path();
    let mut frame = BatchFrame::default();
    frame.stats.extracted_quads = quads.len() as u32;
    frame.stats.path = match path {
        GlPath::DynamicVertex => RenderPathStats::DynamicVertex,
        GlPath::Advanced => RenderPathStats::Advanced,
    };

    let limit = capabilities.chunk_limit();
    for quad in quads {
        let texture = batch_texture(&quad.texture);
        let key = BatchKey {
            texture: texture.key(),
            filter: texture_filter(&quad.texture),
            path,
        };
        let needs_new_batch = frame
            .batches
            .last()
            .map(|batch| batch.key != key || batch.quad_count >= limit)
            .unwrap_or(true);
        if needs_new_batch {
            frame.batches.push(Batch {
                key,
                texture: texture.clone(),
                start_vertex: frame.vertices.len() / FLOATS_PER_VERTEX,
                vertex_count: 0,
                quad_count: 0,
            });
        }

        push_quad_vertices(&mut frame.vertices, quad, &texture);
        let batch = frame
            .batches
            .last_mut()
            .expect("batch should exist after insertion");
        batch.vertex_count += VERTICES_PER_QUAD;
        batch.quad_count += 1;
    }

    frame.stats.batches = frame.batches.len() as u32;
    frame.stats.draw_calls = frame.stats.batches;
    frame.stats.uploaded_vertex_bytes = (frame.vertices.len() * std::mem::size_of::<f32>()) as u32;
    if !frame.vertices.is_empty() {
        frame.stats.buffer_uploads = 1;
    }
    frame
}

fn batch_texture(texture: &RenderTexture) -> BatchTexture {
    match texture {
        RenderTexture::Image { snapshot, .. } => BatchTexture::Image(snapshot.clone()),
        RenderTexture::GlyphAtlas { page, .. } => BatchTexture::GlyphAtlas(page.clone()),
    }
}

fn texture_filter(texture: &RenderTexture) -> TextureFilter {
    match texture {
        RenderTexture::Image { filter, .. } | RenderTexture::GlyphAtlas { filter, .. } => *filter,
    }
}

fn push_quad_vertices(vertices: &mut Vec<f32>, quad: &RenderQuad, texture: &BatchTexture) {
    let (width, height) = texture.dimensions();
    let u0 = quad.source_rect.x as f32 / width as f32;
    let v0 = quad.source_rect.y as f32 / height as f32;
    let u1 = (quad.source_rect.x + quad.source_rect.width) as f32 / width as f32;
    let v1 = (quad.source_rect.y + quad.source_rect.height) as f32 / height as f32;
    let c = quad.color_mod;
    let [top_left, top_right, bottom_left, bottom_right] = quad.positions;

    push_vertex(vertices, top_left.x, top_left.y, u0, v0, c);
    push_vertex(vertices, top_right.x, top_right.y, u1, v0, c);
    push_vertex(vertices, bottom_left.x, bottom_left.y, u0, v1, c);
    push_vertex(vertices, bottom_left.x, bottom_left.y, u0, v1, c);
    push_vertex(vertices, top_right.x, top_right.y, u1, v0, c);
    push_vertex(vertices, bottom_right.x, bottom_right.y, u1, v1, c);
}

fn push_vertex(vertices: &mut Vec<f32>, x: f32, y: f32, u: f32, v: f32, color: Color) {
    vertices.extend_from_slice(&[x, y, u, v, color.r, color.g, color.b, color.a]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    use engine_core::{vec2, AtlasRegionRect, ImageSnapshot, ItemId, RenderTexture};

    fn image_quad(id_offset: u64, x: f32) -> RenderQuad {
        image_quad_with(id_offset, x, TextureFilter::Nearest, Color::WHITE)
    }

    fn image_quad_with(id_offset: u64, x: f32, filter: TextureFilter, color: Color) -> RenderQuad {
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
            image_quad_with(1, 0.0, TextureFilter::Nearest, Color::WHITE),
            image_quad_with(1, 2.0, TextureFilter::Linear, Color::WHITE),
        ];
        let frame = build_quad_batches(&quads, GlCapabilities::fallback());
        assert_eq!(frame.batches.len(), 2);
    }

    #[test]
    fn color_is_vertex_data_not_batch_key() {
        let red = Color::rgba(1.0, 0.0, 0.0, 1.0);
        let blue = Color::rgba(0.0, 0.0, 1.0, 0.5);
        let quads = vec![
            image_quad_with(1, 0.0, TextureFilter::Nearest, red),
            image_quad_with(1, 2.0, TextureFilter::Nearest, blue),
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
}
