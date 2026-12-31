//! Batching primitives one at a time, as they come.
//!
//! `BatchWriter` appends each primitive's vertices and indices and either
//! joins it to the last batch or starts a new one, keeping draw order. It
//! borrows the vectors it writes into, so a rebuilt layer run
//! (`layer_cache.rs`) writes its vertices straight into the frame's, where
//! the host uploads them from, while `BatchPlanner` (`batch.rs`) writes into
//! its scratch. As a `PrimitiveSink`, it takes quads straight from
//! extraction with their textures borrowed: a quad becomes vertices without
//! ever being a `RenderPrimitive`, and only a batch's first quad clones its
//! texture, for the batch to keep.

use engine_core::host::{PrimitiveSink, QuadDraw};
use engine_core::{
    AlphaMode, ColorTransform, LayerColor, MeshWrap, RenderMesh, RenderPrimitive, RenderTexture,
    TextureFilter, TextureWrap, UvRect,
};

use super::{byte_len, Batch, BatchKey, PrimitiveStats};
use crate::buffer::GeometrySlot;
use crate::capabilities::{GlLimits, GlPlanError, ValidatedCapabilities};
use crate::shader::ShaderVariant;
use crate::state::LayerTransform;
use crate::texture::{batch_texture, batch_texture_key, palette_coordinate, texture_size};
use crate::vertex::{
    is_white, push_mesh, push_quad, FLOATS_PER_VERTEX, INDICES_PER_QUAD, VERTICES_PER_QUAD,
};

/// The largest index a quad's four vertices use.
const QUAD_MAX_INDEX: usize = VERTICES_PER_QUAD - 1;

/// Writes primitives as batches into borrowed vectors.
pub(crate) struct BatchWriter<'a> {
    vertices: &'a mut Vec<f32>,
    /// Where this writer's vertices start in `vertices`; batches count their
    /// vertices from there.
    first_vertex_float: usize,
    /// Indices count from the start of `indices`, which hold only these
    /// batches' indices.
    indices: &'a mut Vec<u16>,
    batches: &'a mut Vec<Batch>,
    /// Batches before this one are closed: no primitive joins them.
    first_open_batch: usize,
    capabilities: ValidatedCapabilities,
    /// Whether these batches only upload textures (prewarm): they draw
    /// nothing, so they keep the general programs and never cost an
    /// untinted program's compile or a program switch.
    prewarm: bool,
    primitives: PrimitiveStats,
    max_batch_geometry_bytes: u32,
    /// The first error a primitive met as a `PrimitiveSink`, which can't
    /// return one; every later primitive is dropped.
    error: Option<GlPlanError>,
}

impl<'a> BatchWriter<'a> {
    /// A writer appending to `vertices`, `indices` and `batches`, whose
    /// batches count vertices from `first_vertex_float` of `vertices` and
    /// indices from the start of `indices`, and join only batches from
    /// `first_open_batch` on.
    pub(crate) fn new(
        vertices: &'a mut Vec<f32>,
        first_vertex_float: usize,
        indices: &'a mut Vec<u16>,
        batches: &'a mut Vec<Batch>,
        first_open_batch: usize,
        capabilities: ValidatedCapabilities,
    ) -> Self {
        Self {
            first_vertex_float,
            vertices,
            indices,
            batches,
            first_open_batch,
            capabilities,
            prewarm: false,
            primitives: PrimitiveStats::default(),
            max_batch_geometry_bytes: 0,
            error: None,
        }
    }

    /// A writer of prewarm batches, which always draw with the general
    /// programs.
    pub(crate) fn for_prewarm(mut self) -> Self {
        self.prewarm = true;
        self
    }

    /// What was written: the kinds of primitive, and the largest batch's
    /// geometry in bytes; or the first error a primitive met.
    pub(crate) fn finish(self) -> Result<(PrimitiveStats, u32), GlPlanError> {
        let mut primitives = self.primitives;
        primitives.total = primitives.quads + primitives.meshes;
        match self.error {
            Some(error) => Err(error),
            None => Ok((primitives, self.max_batch_geometry_bytes)),
        }
    }

    pub(crate) fn append(&mut self, primitive: &RenderPrimitive) -> Result<(), GlPlanError> {
        match primitive {
            RenderPrimitive::Quad(quad) => self.append_quad(&QuadDraw::from(quad)),
            RenderPrimitive::Mesh(mesh) => self.append_mesh(mesh),
        }
    }

    pub(crate) fn append_quad(&mut self, quad: &QuadDraw<'_>) -> Result<(), GlPlanError> {
        let texture = quad.texture;
        let key = BatchKey {
            texture: batch_texture_key(texture),
            filter: texture_filter(texture),
            shader: shader(texture, false, quad.color_transform),
            wrap: MeshWrap::CLAMP_TO_EDGE,
            path: self.capabilities.path,
            state: quad.state,
        };
        let base = self.open_batch(
            key,
            texture,
            UvRect::WHOLE,
            VERTICES_PER_QUAD,
            INDICES_PER_QUAD,
            Some(QUAD_MAX_INDEX),
        )?;
        push_quad(
            self.vertices,
            self.indices,
            quad,
            texture_size(texture),
            palette_coordinate(texture),
            base,
        );
        self.primitives.quads += 1;
        // A quad is flat: every corner's `w` is 1.
        let untinted_vertices = is_white(quad.color_mod);
        self.close_primitive(
            quad.color_transform,
            untinted_vertices,
            VERTICES_PER_QUAD,
            INDICES_PER_QUAD,
            1,
        );
        Ok(())
    }

    pub(crate) fn append_mesh(&mut self, mesh: &RenderMesh) -> Result<(), GlPlanError> {
        let texture = &mesh.texture;
        let key = BatchKey {
            texture: batch_texture_key(texture),
            filter: texture_filter(texture),
            shader: shader(texture, mesh.wrap.repeats(), mesh.color_transform),
            wrap: mesh.wrap,
            path: self.capabilities.path,
            state: mesh.state,
        };
        let repeat_rect = if mesh.wrap.repeats() {
            mesh.repeat_rect
        } else {
            UvRect::WHOLE
        };
        let vertex_count = mesh.vertex_count();
        let index_count = mesh.indices().len();
        let max_index = mesh.indices().iter().map(|&index| index as usize).max();
        let base = self.open_batch(
            key,
            texture,
            repeat_rect,
            vertex_count,
            index_count,
            max_index,
        )?;
        let untinted_vertices = push_mesh(
            self.vertices,
            self.indices,
            mesh,
            palette_coordinate(texture),
            base,
        );
        self.primitives.meshes += 1;
        self.close_primitive(
            mesh.color_transform,
            untinted_vertices,
            vertex_count,
            index_count,
            0,
        );
        Ok(())
    }

    /// Check a primitive of `vertex_count` vertices and `index_count`
    /// indices, make sure a batch with `key` is open for it, and return the
    /// vertex its indices count from in that batch.
    fn open_batch(
        &mut self,
        mut key: BatchKey,
        texture: &RenderTexture,
        repeat_rect: UvRect,
        vertex_count: usize,
        index_count: usize,
        max_index: Option<usize>,
    ) -> Result<u16, GlPlanError> {
        let limits = self.capabilities.limits;
        key.shader.seams = repeat_seams(&key, texture, repeat_rect) != [0.0; 2];
        validate_primitive_geometry(vertex_count, index_count, max_index, limits)?;
        self.vertices
            .try_reserve(vertex_count * FLOATS_PER_VERTEX)
            .map_err(|_| GlPlanError::capacity("vertex floats"))?;
        self.indices
            .try_reserve(index_count)
            .map_err(|_| GlPlanError::capacity("indices"))?;
        if self.batch_fits(&key, vertex_count, index_count, limits) {
            // A batch draws through one page, whose rows can differ.
            if let Some(batch) = self.batches.last_mut() {
                batch.key.shader.solid &= key.shader.solid;
            }
            debug_assert_eq!(
                self.batches.last().map(|batch| batch.repeat_rect),
                Some(repeat_rect),
                "meshes repeating one texture repeat the same part of it"
            );
        } else {
            self.batches
                .try_reserve(1)
                .map_err(|_| GlPlanError::capacity("batches"))?;
            let repeat_seams = repeat_seams(&key, texture, repeat_rect);
            self.batches.push(Batch {
                geometry: GeometrySlot::default(),
                key,
                texture: batch_texture(texture),
                start_vertex: (self.vertices.len() - self.first_vertex_float) / FLOATS_PER_VERTEX,
                vertex_count: 0,
                start_index: self.indices.len(),
                index_count: 0,
                quad_count: 0,
                transform: LayerTransform::IDENTITY,
                color: LayerColor::identity(),
                repeat_rect,
                repeat_seams,
            });
        }
        let base = self
            .batches
            .last()
            .map(|batch| batch.vertex_count)
            .unwrap_or_default();
        if let Some(max_index) = max_index {
            if base + max_index > u16::MAX as usize {
                return Err(GlPlanError::PrimitiveTooLarge(
                    "rebased primitive index exceeds u16",
                ));
            }
        }
        debug_assert!(base <= u16::MAX as usize);
        Ok(base as u16)
    }

    /// Count a primitive whose geometry was just written into the open batch,
    /// with `untinted_vertices` if every vertex it wrote is exactly white and
    /// flat (`w` 1).
    fn close_primitive(
        &mut self,
        color_transform: ColorTransform,
        untinted_vertices: bool,
        vertex_count: usize,
        index_count: usize,
        quads: usize,
    ) {
        let first_vertex_float = self.first_vertex_float;
        let vertices = self.vertices.len();
        let batch = self
            .batches
            .last_mut()
            .expect("batch should exist after insertion");
        // One color-effect primitive switches its whole batch to the effects
        // program; identity transforms give the same result there. Likewise
        // one tinted primitive takes it off the untinted program.
        batch.key.shader.color_effects |= !color_transform.is_identity();
        batch.key.shader.untinted &=
            untinted_vertices && color_transform.is_identity() && !self.prewarm;
        batch.vertex_count += vertex_count;
        batch.index_count += index_count;
        batch.quad_count += quads;
        let batch_bytes = geometry_bytes(batch.vertex_count, batch.index_count);
        self.max_batch_geometry_bytes = self.max_batch_geometry_bytes.max(batch_bytes as u32);
        debug_assert_eq!(
            batch.start_vertex + batch.vertex_count,
            (vertices - first_vertex_float) / FLOATS_PER_VERTEX
        );
    }

    fn batch_fits(
        &self,
        key: &BatchKey,
        vertex_count: usize,
        index_count: usize,
        limits: GlLimits,
    ) -> bool {
        if self.batches.len() <= self.first_open_batch {
            return false;
        }
        let Some(batch) = self.batches.last() else {
            return false;
        };
        if !batch.key.accepts(key) || batch.quad_count >= limits.max_quads_per_batch {
            return false;
        }
        if batch.vertex_count + vertex_count > u16::MAX as usize + 1 {
            return false;
        }
        geometry_bytes(
            batch.vertex_count + vertex_count,
            batch.index_count + index_count,
        ) <= limits.max_geometry_bytes_per_batch
    }

    fn keep_error(&mut self, result: Result<(), GlPlanError>) {
        if let Err(error) = result {
            self.error = Some(error);
        }
    }
}

impl PrimitiveSink for BatchWriter<'_> {
    fn quad(&mut self, quad: &QuadDraw<'_>) {
        if self.error.is_none() {
            let result = self.append_quad(quad);
            self.keep_error(result);
        }
    }

    fn primitive(&mut self, primitive: RenderPrimitive) {
        if self.error.is_none() {
            let result = self.append(&primitive);
            self.keep_error(result);
        }
    }
}

fn validate_primitive_geometry(
    vertex_count: usize,
    index_count: usize,
    max_index: Option<usize>,
    limits: GlLimits,
) -> Result<(), GlPlanError> {
    if geometry_bytes(vertex_count, index_count) > limits.max_geometry_bytes_per_batch {
        return Err(GlPlanError::PrimitiveTooLarge(
            "primitive exceeds per-batch geometry span cap",
        ));
    }
    if vertex_count > u16::MAX as usize + 1 {
        return Err(GlPlanError::PrimitiveTooLarge(
            "primitive has more than 65536 vertices",
        ));
    }
    if max_index.is_some_and(|index| index >= vertex_count) {
        return Err(GlPlanError::PrimitiveTooLarge(
            "primitive index is outside vertex range",
        ));
    }
    Ok(())
}

/// Whether `texture` is drawn through a palette of only opaque and fully
/// transparent colors.
fn has_solid_palette(texture: &RenderTexture) -> bool {
    match texture {
        RenderTexture::Indexed {
            palette,
            palette_row,
            ..
        } => palette.solid_rows.contains(*palette_row),
        _ => false,
    }
}

/// The program a primitive drawing `texture` asks for. Untinted as far as its
/// color transform says: its vertex colors are checked as they are written
/// (`close_primitive`).
fn shader(texture: &RenderTexture, repeat: bool, color_transform: ColorTransform) -> ShaderVariant {
    let palette = matches!(texture, RenderTexture::Indexed { .. });
    let premultiplied = texture.alpha_mode() == AlphaMode::Premultiplied;
    let identity = color_transform.is_identity();
    ShaderVariant::new(repeat, !identity)
        .with_palette(palette)
        .with_premultiplied(premultiplied)
        .with_untinted(identity)
        .with_solid(has_solid_palette(texture))
}

/// Along each axis a linear repeat covers its whole texture, the texture's
/// size in texels; 0 along the others. Hardware clamps there, so only the
/// shader can blend the last texel with the first (`u_repeat_seams`).
fn repeat_seams(key: &BatchKey, texture: &RenderTexture, rect: UvRect) -> [f32; 2] {
    if !key.shader.repeat || key.filter != TextureFilter::Linear {
        return [0.0; 2];
    }
    let size = texture_size(texture);
    let seam = |wrap, extent: f32, texels: u32| match wrap {
        TextureWrap::Repeat if extent >= 1.0 => texels as f32,
        _ => 0.0,
    };
    [
        seam(key.wrap.horizontal, rect.width, size.width_px()),
        seam(key.wrap.vertical, rect.height, size.height_px()),
    ]
}

fn texture_filter(texture: &RenderTexture) -> TextureFilter {
    match texture {
        RenderTexture::Image { filter, .. }
        | RenderTexture::GlyphAtlas { filter, .. }
        | RenderTexture::BitmapFontPage { filter, .. } => *filter,
        // Interpolated indices are meaningless.
        RenderTexture::Indexed { .. } => TextureFilter::Nearest,
    }
}

pub(super) fn geometry_bytes(vertex_count: usize, index_count: usize) -> usize {
    byte_len::<f32>(vertex_count * FLOATS_PER_VERTEX) + byte_len::<u16>(index_count)
}
