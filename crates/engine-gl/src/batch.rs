//! Contiguous primitive batching and retained frame scratch.
//!
//! Batch planning preserves retained renderer draw order and only merges adjacent
//! compatible primitives. `BatchScratch` owns reusable vectors for host render
//! loops; the deprecated allocation-returning helpers remain only as
//! conveniences for tests.

use std::ops::Range;

use engine_core::{
    AlphaMode, LayerColor, MeshWrap, RenderPrimitive, RenderPrimitiveState, RenderQuad,
    RenderTexture, TextureFilter, TextureWrap, UvRect,
};

use crate::buffer::GeometrySlot;
use crate::capabilities::{
    GlCapabilities, GlLimits, GlPlanError, SubmissionPath, ValidatedCapabilities,
};
use crate::shader::ShaderVariant;
use crate::state::LayerTransform;
use crate::texture::{
    batch_texture, batch_texture_key, palette_coordinate, texture_size, BatchTexture,
    BatchTextureKey,
};
use crate::vertex::{
    append_primitive_geometry, primitive_index_count, primitive_vertex_count, FLOATS_PER_VERTEX,
    INDICES_PER_QUAD, VERTICES_PER_QUAD,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchKey {
    pub texture: BatchTextureKey,
    pub filter: TextureFilter,
    pub shader: ShaderVariant,
    /// How a repeat program wraps each axis; clamped both ways for quads.
    pub wrap: MeshWrap,
    pub path: SubmissionPath,
    pub state: RenderPrimitiveState,
}

impl BatchKey {
    /// Whether a primitive with `next` can join a batch with this key. Color
    /// effects don't split batches: the batch upgrades to the effects program.
    fn accepts(&self, next: &BatchKey) -> bool {
        self.texture == next.texture
            && self.filter == next.filter
            && self.shader.repeat == next.shader.repeat
            && self.wrap == next.wrap
            && self.shader.premultiplied == next.shader.premultiplied
            && self.shader.seams == next.shader.seams
            && self.path == next.path
            && self.state == next.state
    }
}

#[derive(Debug, Clone)]
pub struct Batch {
    pub key: BatchKey,
    pub texture: BatchTexture,
    /// The GPU buffers this batch draws from; `start_vertex` and `start_index`
    /// are positions in them (`buffer.rs`).
    pub geometry: GeometrySlot,
    pub start_vertex: usize,
    pub vertex_count: usize,
    pub start_index: usize,
    pub index_count: usize,
    pub quad_count: usize,
    /// The layer transform the vertex shader applies to this batch's
    /// positions (`layer_cache.rs`); identity for baked positions.
    pub transform: LayerTransform,
    /// The layer color the vertex shader applies to this batch's colors
    /// (`layer_cache.rs`).
    pub color: LayerColor,
    /// The part of the texture one repeat covers, for a repeat program
    /// (`RenderMesh::repeat_rect`); the whole texture otherwise. A texture's
    /// repeat rectangle is the same for every mesh drawing it, so it never
    /// splits a batch the texture doesn't.
    pub repeat_rect: UvRect,
    /// The texture's size in texels along an axis a linearly filtered repeat
    /// covers whole, and 0 along the others (`RepeatUniforms::seams`). With
    /// no texels of the opposite edge beside the repeat's, the shader blends
    /// across the edge itself. Like `repeat_rect`, it follows from the
    /// texture.
    pub repeat_seams: [f32; 2],
}

impl Batch {
    /// The program this batch draws with. A layer color that adds, greys or
    /// inverts needs the effects program, whatever its primitives asked for;
    /// identity transforms give the same result there.
    pub fn program(&self) -> ShaderVariant {
        let mut program = self.key.shader;
        program.color_effects |= self.color.needs_color_effects();
        program
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BatchStats {
    pub extracted_quads: u32,
    pub extracted_primitives: PrimitiveStats,
    pub batches: u32,
    pub draw_calls: u32,
    pub texture_uploads: u32,
    pub buffer_uploads: u32,
    pub uploaded_vertex_bytes: u32,
    pub uploaded_index_bytes: u32,
    pub total_geometry_bytes: u32,
    pub max_batch_geometry_bytes: u32,
    pub capacities: BatchScratchCapacities,
    pub path: SubmissionPath,
    pub textures: TextureStats,
    /// Layer runs whose geometry was kept from an earlier frame.
    pub layers_reused: u32,
    /// Layer runs extracted and batched again this frame.
    pub layers_rebuilt: u32,
    /// Items engine-core culled in this frame's runs (ADR 0046).
    pub culled_items: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PrimitiveStats {
    pub quads: u32,
    pub meshes: u32,
    pub total: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TextureStats {
    pub retained_payloads: u32,
}

#[derive(Debug, Clone, Default)]
pub struct BatchFrame {
    pub(crate) vertices: Vec<f32>,
    pub(crate) indices: Vec<u16>,
    pub(crate) batches: Vec<Batch>,
    pub(crate) stats: BatchStats,
    /// What to send to the GPU this frame, out of `vertices` and `indices`.
    pub(crate) uploads: GeometryUploads,
    /// Where the upload-only prewarm batches start. Every frame builder sets
    /// it; the batches before it draw, and a repeated frame skips them
    /// (`SubmissionPlanner::plan_repeat_frame_into`).
    pub(crate) first_prewarm_batch: usize,
}

/// One slot's new geometry, as ranges of the frame's `vertices` and `indices`.
/// A kind with no range keeps what its buffer holds.
#[derive(Debug, Clone)]
pub(crate) struct GeometryUpload {
    pub(crate) slot: GeometrySlot,
    pub(crate) vertices: Option<Range<usize>>,
    pub(crate) indices: Option<Range<usize>>,
}

/// The buffer changes a frame asks for.
#[derive(Debug, Clone, Default)]
pub(crate) struct GeometryUploads {
    pub(crate) runs: Vec<GeometryUpload>,
    /// Slots no run uses any more.
    pub(crate) releases: Vec<GeometrySlot>,
}

impl GeometryUploads {
    fn clear(&mut self) {
        self.runs.clear();
        self.releases.clear();
    }
}

impl BatchFrame {
    /// Fill in a frame the layer run cache composed: the stats of what it
    /// draws, which is `total_geometry_bytes` in all, and of what it sends.
    pub(crate) fn finish(
        &mut self,
        primitives: PrimitiveStats,
        total_geometry_bytes: u64,
        layers: crate::layer_cache::LayerRunStats,
    ) {
        let path = self.stats.path;
        self.stats = BatchStats {
            extracted_quads: primitives.quads,
            extracted_primitives: primitives,
            batches: self.batches.len() as u32,
            draw_calls: self.batches.len() as u32,
            uploaded_vertex_bytes: byte_len::<f32>(self.vertices.len()) as u32,
            uploaded_index_bytes: byte_len::<u16>(self.indices.len()) as u32,
            total_geometry_bytes: total_geometry_bytes as u32,
            path,
            layers_reused: layers.reused,
            layers_rebuilt: layers.rebuilt,
            culled_items: layers.culled_items,
            ..BatchStats::default()
        };
        self.stats.textures.retained_payloads = self.batches.len() as u32;
        self.stats.capacities = self.capacities();
        self.stats.buffer_uploads = self
            .uploads
            .runs
            .iter()
            .map(|run| run.vertices.is_some() as u32 + run.indices.is_some() as u32)
            .sum();
    }
    pub fn vertices(&self) -> &[f32] {
        &self.vertices
    }

    pub fn indices(&self) -> &[u16] {
        &self.indices
    }

    pub fn batches(&self) -> &[Batch] {
        &self.batches
    }

    pub fn stats(&self) -> BatchStats {
        self.stats
    }

    pub(crate) fn clear(&mut self) {
        self.vertices.clear();
        self.indices.clear();
        self.batches.clear();
        self.stats = BatchStats::default();
        self.uploads.clear();
        self.first_prewarm_batch = 0;
    }

    fn release_capacity(&mut self) {
        self.vertices = Vec::new();
        self.indices = Vec::new();
        self.batches = Vec::new();
        self.stats = BatchStats::default();
        self.uploads = GeometryUploads::default();
        self.first_prewarm_batch = 0;
    }

    fn capacities(&self) -> BatchScratchCapacities {
        BatchScratchCapacities {
            vertex_floats: self.vertices.capacity(),
            indices: self.indices.capacity(),
            batches: self.batches.capacity(),
        }
    }

    fn reserve(&mut self, capacities: BatchScratchCapacities) -> anyhow::Result<()> {
        let vertex_floats = additional_to_reach(
            self.vertices.len(),
            self.vertices.capacity(),
            capacities.vertex_floats,
        );
        let indices = additional_to_reach(
            self.indices.len(),
            self.indices.capacity(),
            capacities.indices,
        );
        let batches = additional_to_reach(
            self.batches.len(),
            self.batches.capacity(),
            capacities.batches,
        );
        self.vertices
            .try_reserve(vertex_floats)
            .map_err(|_| GlPlanError::capacity("vertex floats"))?;
        self.indices
            .try_reserve(indices)
            .map_err(|_| GlPlanError::capacity("indices"))?;
        self.batches
            .try_reserve(batches)
            .map_err(|_| GlPlanError::capacity("batches"))?;
        // A planned frame fills one slot.
        self.uploads
            .runs
            .try_reserve(1)
            .map_err(|_| GlPlanError::capacity("geometry uploads"))?;
        Ok(())
    }
}

fn additional_to_reach(len: usize, capacity: usize, desired: usize) -> usize {
    if capacity >= desired {
        0
    } else {
        desired.saturating_sub(len)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BatchScratchCapacities {
    pub vertex_floats: usize,
    pub indices: usize,
    pub batches: usize,
}

impl BatchScratchCapacities {
    pub const fn for_quads(quads: usize) -> Self {
        Self {
            vertex_floats: quads * VERTICES_PER_QUAD * FLOATS_PER_VERTEX,
            indices: quads * INDICES_PER_QUAD,
            batches: 1,
        }
    }

    pub const fn with_batch_capacity(mut self, batches: usize) -> Self {
        self.batches = batches;
        self
    }
}

#[derive(Debug, Default)]
pub struct BatchScratch {
    frame: BatchFrame,
}

impl BatchScratch {
    /// Create empty batch scratch with no pre-reserved storage.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create scratch and reserve at least the requested named capacities.
    pub fn with_capacities(capacities: BatchScratchCapacities) -> anyhow::Result<Self> {
        let mut scratch = Self::new();
        scratch.reserve(capacities)?;
        Ok(scratch)
    }

    /// Ensure scratch can hold at least these total capacities.
    pub fn reserve(&mut self, capacities: BatchScratchCapacities) -> anyhow::Result<()> {
        self.frame.reserve(capacities)
    }

    /// Drop current frame contents and retained CPU texture snapshots without shrinking capacity.
    pub fn clear(&mut self) {
        self.frame.clear();
    }

    /// Drop current frame contents, retained CPU snapshots, and high-water capacity.
    pub fn release_capacity(&mut self) {
        self.frame.release_capacity();
    }

    /// Return the current frame view, valid until the next scratch mutation.
    pub fn frame(&self) -> &BatchFrame {
        &self.frame
    }

    pub fn capacities(&self) -> BatchScratchCapacities {
        self.frame.capacities()
    }
}

#[derive(Debug, Clone)]
pub struct BatchPlanner {
    capabilities: ValidatedCapabilities,
}

impl BatchPlanner {
    /// Validate normalized OpenGL-family capabilities and create a batch planner.
    pub fn new(capabilities: GlCapabilities) -> anyhow::Result<Self> {
        Ok(Self {
            capabilities: capabilities.validate()?,
        })
    }

    /// Rebuild a borrowed batch frame into reusable scratch, every primitive
    /// a drawn one: a repeat of this frame draws none of them.
    ///
    /// The returned `BatchFrame` is backed by `scratch`; hosts must fully consume
    /// it before calling `BatchScratch::clear`, `release_capacity`, or another
    /// `build_frame_into` call.
    pub fn build_frame_into<'a>(
        &self,
        primitives: &[RenderPrimitive],
        scratch: &'a mut BatchScratch,
    ) -> anyhow::Result<&'a BatchFrame> {
        self.build_frame_with_prewarm_into(primitives, &[], scratch)
    }

    /// Like `build_frame_into`, with the frame's upload-only prewarm
    /// primitives apart from the drawn ones, in batches of their own after
    /// them, so a repeat of the frame (`Renderer::repeat_frame`, ADR 0060)
    /// still uploads them and draws nothing visible. Flat extraction gives
    /// both lists (`RenderPrimitiveScratch::drawn` and `prewarm`).
    pub fn build_frame_with_prewarm_into<'a>(
        &self,
        drawn: &[RenderPrimitive],
        prewarm: &[RenderPrimitive],
        scratch: &'a mut BatchScratch,
    ) -> anyhow::Result<&'a BatchFrame> {
        if let Err(error) = build_frame_into(drawn, prewarm, self.capabilities, scratch) {
            scratch.clear();
            return Err(error);
        }
        Ok(scratch.frame())
    }
}

#[deprecated(note = "use BatchPlanner and BatchScratch")]
#[doc(hidden)]
/// Compatibility helper for tests and the transitional wasm renderer.
pub fn build_quad_batches(
    quads: &[RenderQuad],
    capabilities: GlCapabilities,
) -> anyhow::Result<BatchFrame> {
    let primitives = quads
        .iter()
        .cloned()
        .map(RenderPrimitive::Quad)
        .collect::<Vec<_>>();
    #[allow(deprecated)]
    build_render_batches(&primitives, capabilities)
}

#[deprecated(note = "use BatchPlanner and BatchScratch")]
#[doc(hidden)]
/// Compatibility helper that allocates scratch internally; not for host hot paths.
pub fn build_render_batches(
    primitives: &[RenderPrimitive],
    capabilities: GlCapabilities,
) -> anyhow::Result<BatchFrame> {
    let planner = BatchPlanner::new(capabilities)?;
    let mut scratch = BatchScratch::default();
    planner.build_frame_into(primitives, &mut scratch)?;
    Ok(std::mem::take(&mut scratch.frame))
}

fn build_frame_into(
    drawn: &[RenderPrimitive],
    prewarm: &[RenderPrimitive],
    capabilities: ValidatedCapabilities,
    scratch: &mut BatchScratch,
) -> anyhow::Result<()> {
    scratch.clear();
    let primitives = || drawn.iter().chain(prewarm);
    scratch.reserve(capacity_hint(primitives()))?;
    let frame = &mut scratch.frame;
    frame.stats.path = capabilities.path;
    frame.stats.extracted_primitives = primitive_stats(primitives());
    frame.stats.extracted_quads = frame.stats.extracted_primitives.quads;

    for primitive in drawn {
        append_primitive(frame, primitive, capabilities)?;
    }
    // Prewarm primitives never join a drawn batch, so a repeat can skip
    // every drawn one.
    frame.first_prewarm_batch = frame.batches.len();
    for primitive in prewarm {
        append_primitive(frame, primitive, capabilities)?;
    }

    if !frame.vertices.is_empty() {
        let upload = GeometryUpload {
            slot: GeometrySlot::default(),
            vertices: Some(0..frame.vertices.len()),
            indices: Some(0..frame.indices.len()),
        };
        frame.uploads.runs.push(upload);
    }
    frame.stats.batches = frame.batches.len() as u32;
    frame.stats.draw_calls = frame.stats.batches;
    frame.stats.uploaded_vertex_bytes = byte_len::<f32>(frame.vertices.len()) as u32;
    frame.stats.uploaded_index_bytes = byte_len::<u16>(frame.indices.len()) as u32;
    frame.stats.total_geometry_bytes =
        frame.stats.uploaded_vertex_bytes + frame.stats.uploaded_index_bytes;
    frame.stats.textures.retained_payloads = frame.batches.len() as u32;
    frame.stats.capacities = frame.capacities();
    if !frame.vertices.is_empty() || !frame.indices.is_empty() {
        frame.stats.buffer_uploads = 1;
    }
    Ok(())
}

fn append_primitive(
    frame: &mut BatchFrame,
    primitive: &RenderPrimitive,
    capabilities: ValidatedCapabilities,
) -> anyhow::Result<()> {
    let render_texture = primitive_texture(primitive);
    let mut key = BatchKey {
        texture: batch_texture_key(render_texture),
        filter: texture_filter(render_texture),
        shader: primitive_shader(primitive),
        wrap: primitive_wrap(primitive),
        path: capabilities.path,
        state: primitive_state(primitive),
    };
    key.shader.seams =
        repeat_seams(&key, render_texture, primitive_repeat_rect(primitive)) != [0.0; 2];
    let key_color_effects = key.shader.color_effects;
    let needed_vertices = primitive_vertex_count(primitive);
    let needed_indices = primitive_index_count(primitive);
    validate_primitive_geometry(
        primitive,
        needed_vertices,
        needed_indices,
        capabilities.limits,
    )?;
    ensure_batch_for(
        frame,
        key,
        render_texture,
        primitive_repeat_rect(primitive),
        needed_vertices,
        needed_indices,
        capabilities.limits,
    )?;

    let local_base_vertex = frame
        .batches
        .last()
        .map(|batch| batch.vertex_count)
        .unwrap_or_default();
    validate_rebased_indices(primitive, local_base_vertex)?;
    append_primitive_geometry(
        &mut frame.vertices,
        &mut frame.indices,
        primitive,
        texture_size(render_texture),
        palette_coordinate(render_texture),
        local_base_vertex as u16,
    );
    let batch = frame
        .batches
        .last_mut()
        .expect("batch should exist after insertion");
    // One color-effect primitive switches its whole batch to the effects
    // program; identity transforms give the same result there.
    batch.key.shader.color_effects |= key_color_effects;
    batch.vertex_count += needed_vertices;
    batch.index_count += needed_indices;
    batch.quad_count += match primitive {
        RenderPrimitive::Quad(_) => 1,
        RenderPrimitive::Mesh(_) => 0,
    };
    let batch_bytes = geometry_bytes(batch.vertex_count, batch.index_count);
    frame.stats.max_batch_geometry_bytes =
        frame.stats.max_batch_geometry_bytes.max(batch_bytes as u32);
    debug_assert_eq!(
        batch.start_vertex + batch.vertex_count,
        frame.vertices.len() / FLOATS_PER_VERTEX
    );
    debug_assert!(local_base_vertex <= u16::MAX as usize);
    Ok(())
}

fn ensure_batch_for(
    frame: &mut BatchFrame,
    key: BatchKey,
    render_texture: &RenderTexture,
    repeat_rect: UvRect,
    needed_vertices: usize,
    needed_indices: usize,
    limits: GlLimits,
) -> anyhow::Result<()> {
    if batch_fits(frame, &key, needed_vertices, needed_indices, limits) {
        debug_assert_eq!(
            frame.batches.last().map(|batch| batch.repeat_rect),
            Some(repeat_rect),
            "meshes repeating one texture repeat the same part of it"
        );
        return Ok(());
    }
    frame
        .batches
        .try_reserve(1)
        .map_err(|_| GlPlanError::capacity("batches"))?;
    let repeat_seams = repeat_seams(&key, render_texture, repeat_rect);
    frame.batches.push(Batch {
        geometry: GeometrySlot::default(),
        key,
        texture: batch_texture(render_texture),
        start_vertex: frame.vertices.len() / FLOATS_PER_VERTEX,
        vertex_count: 0,
        start_index: frame.indices.len(),
        index_count: 0,
        quad_count: 0,
        transform: LayerTransform::IDENTITY,
        color: LayerColor::identity(),
        repeat_rect,
        repeat_seams,
    });
    Ok(())
}

fn validate_primitive_geometry(
    primitive: &RenderPrimitive,
    needed_vertices: usize,
    needed_indices: usize,
    limits: GlLimits,
) -> Result<(), GlPlanError> {
    if geometry_bytes(needed_vertices, needed_indices) > limits.max_geometry_bytes_per_batch {
        return Err(GlPlanError::PrimitiveTooLarge(
            "primitive exceeds per-batch geometry span cap",
        ));
    }
    if needed_vertices > u16::MAX as usize + 1 {
        return Err(GlPlanError::PrimitiveTooLarge(
            "primitive has more than 65536 vertices",
        ));
    }
    if primitive_max_index(primitive).is_some_and(|index| index >= needed_vertices) {
        return Err(GlPlanError::PrimitiveTooLarge(
            "primitive index is outside vertex range",
        ));
    }
    Ok(())
}

fn validate_rebased_indices(
    primitive: &RenderPrimitive,
    local_base_vertex: usize,
) -> Result<(), GlPlanError> {
    let Some(max_index) = primitive_max_index(primitive) else {
        return Ok(());
    };
    if local_base_vertex + max_index > u16::MAX as usize {
        return Err(GlPlanError::PrimitiveTooLarge(
            "rebased primitive index exceeds u16",
        ));
    }
    Ok(())
}

fn primitive_max_index(primitive: &RenderPrimitive) -> Option<usize> {
    match primitive {
        RenderPrimitive::Quad(_) => Some(3),
        RenderPrimitive::Mesh(mesh) => mesh
            .indices()
            .iter()
            .copied()
            .map(|index| index as usize)
            .max(),
    }
}

fn batch_fits(
    frame: &BatchFrame,
    key: &BatchKey,
    needed_vertices: usize,
    needed_indices: usize,
    limits: GlLimits,
) -> bool {
    if frame.batches.len() <= frame.first_prewarm_batch {
        // No batch yet past the drawn ones, when prewarm batches start.
        return false;
    }
    let Some(batch) = frame.batches.last() else {
        return false;
    };
    if !batch.key.accepts(key) || batch.quad_count >= limits.max_quads_per_batch {
        return false;
    }
    if batch.vertex_count + needed_vertices > u16::MAX as usize + 1 {
        return false;
    }
    geometry_bytes(
        batch.vertex_count + needed_vertices,
        batch.index_count + needed_indices,
    ) <= limits.max_geometry_bytes_per_batch
}

fn capacity_hint<'a>(
    primitives: impl Iterator<Item = &'a RenderPrimitive>,
) -> BatchScratchCapacities {
    let mut vertex_floats = 0usize;
    let mut indices = 0usize;
    for primitive in primitives {
        vertex_floats += primitive_vertex_count(primitive) * FLOATS_PER_VERTEX;
        indices += primitive_index_count(primitive);
    }
    BatchScratchCapacities {
        vertex_floats,
        indices,
        batches: 0,
    }
}

fn primitive_stats<'a>(primitives: impl Iterator<Item = &'a RenderPrimitive>) -> PrimitiveStats {
    let mut stats = PrimitiveStats::default();
    for primitive in primitives {
        match primitive {
            RenderPrimitive::Quad(_) => stats.quads += 1,
            RenderPrimitive::Mesh(_) => stats.meshes += 1,
        }
    }
    stats.total = stats.quads + stats.meshes;
    stats
}

fn primitive_texture(primitive: &RenderPrimitive) -> &RenderTexture {
    match primitive {
        RenderPrimitive::Quad(quad) => &quad.texture,
        RenderPrimitive::Mesh(mesh) => &mesh.texture,
    }
}

fn primitive_shader(primitive: &RenderPrimitive) -> ShaderVariant {
    let texture = primitive_texture(primitive);
    let palette = matches!(texture, RenderTexture::Indexed { .. });
    let premultiplied = texture.alpha_mode() == AlphaMode::Premultiplied;
    let variant = match primitive {
        RenderPrimitive::Quad(quad) => {
            ShaderVariant::new(false, !quad.color_transform.is_identity())
        }
        RenderPrimitive::Mesh(mesh) => {
            ShaderVariant::new(mesh.wrap.repeats(), !mesh.color_transform.is_identity())
        }
    };
    variant
        .with_palette(palette)
        .with_premultiplied(premultiplied)
}

fn primitive_repeat_rect(primitive: &RenderPrimitive) -> UvRect {
    match primitive {
        RenderPrimitive::Mesh(mesh) if mesh.wrap.repeats() => mesh.repeat_rect,
        _ => UvRect::WHOLE,
    }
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

fn primitive_wrap(primitive: &RenderPrimitive) -> MeshWrap {
    match primitive {
        RenderPrimitive::Mesh(mesh) => mesh.wrap,
        RenderPrimitive::Quad(_) => MeshWrap::CLAMP_TO_EDGE,
    }
}

fn primitive_state(primitive: &RenderPrimitive) -> RenderPrimitiveState {
    match primitive {
        RenderPrimitive::Quad(quad) => quad.state,
        RenderPrimitive::Mesh(mesh) => mesh.state,
    }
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

fn geometry_bytes(vertex_count: usize, index_count: usize) -> usize {
    byte_len::<f32>(vertex_count * FLOATS_PER_VERTEX) + byte_len::<u16>(index_count)
}

fn byte_len<T>(elements: usize) -> usize {
    elements * std::mem::size_of::<T>()
}

#[cfg(test)]
mod tests;
