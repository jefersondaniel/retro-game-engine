//! Contiguous primitive batching and retained frame scratch.
//!
//! Batch planning preserves retained renderer draw order and only merges adjacent
//! compatible primitives. `BatchScratch` owns reusable vectors for host render
//! loops; the deprecated allocation-returning helpers remain only as
//! conveniences for tests.

use std::ops::Range;

use engine_core::{
    Color, LayerColor, MeshWrap, RenderPrimitive, RenderPrimitiveState, RenderQuad, TextureFilter,
    UvRect,
};

use crate::buffer::GeometrySlot;
use crate::capabilities::{GlCapabilities, GlPlanError, SubmissionPath, ValidatedCapabilities};
use crate::shader::ShaderVariant;
use crate::state::{lower_blend, LayerTransform, SourceScale};
use crate::texture::{BatchTexture, BatchTextureKey};
use crate::vertex::{
    primitive_index_count, primitive_vertex_count, FLOATS_PER_VERTEX, INDICES_PER_QUAD,
    VERTICES_PER_QUAD,
};

mod writer;

pub(crate) use writer::BatchWriter;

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
    /// Nor does a tint: one tinted primitive takes the batch off the untinted
    /// program.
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
    ///
    /// A batch whose primitives are all untinted (white, flat vertices, no
    /// color transform) and that draws (not prewarm) draws with the untinted
    /// program while nothing else tints
    /// it: a source scale of exactly one, so any blend mode but `AlphaSrcDst`
    /// with weights other than (1, 0), and a layer color that leaves colors
    /// unchanged. A kept run gets its layer's color every frame, so a layer
    /// fading takes its batches to the general program for as long as it
    /// fades, without rebuilding them. Both programs draw the same pixels
    /// there (ADR 0086).
    pub fn program(&self) -> ShaderVariant {
        let mut program = self.key.shader;
        program.color_effects |= self.color.needs_color_effects();
        program.untinted &= !program.color_effects && self.color.multiply_color() == Color::WHITE;
        if !program.untinted {
            return program.general_twin();
        }
        program.weighted = lower_blend(self.key.state.blend).source_scale != SourceScale::ONE;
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

    pub(crate) fn capabilities(&self) -> ValidatedCapabilities {
        self.capabilities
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

    let mut writer = BatchWriter::new(
        &mut frame.vertices,
        0,
        &mut frame.indices,
        &mut frame.batches,
        0,
        capabilities,
    );
    for primitive in drawn {
        writer.append(primitive)?;
    }
    let (_, drawn_max_bytes) = writer.finish()?;
    // Prewarm primitives never join a drawn batch, so a repeat can skip
    // every drawn one.
    frame.first_prewarm_batch = frame.batches.len();
    let mut writer = BatchWriter::new(
        &mut frame.vertices,
        0,
        &mut frame.indices,
        &mut frame.batches,
        frame.first_prewarm_batch,
        capabilities,
    )
    .for_prewarm();
    for primitive in prewarm {
        writer.append(primitive)?;
    }
    let (_, prewarm_max_bytes) = writer.finish()?;
    frame.stats.max_batch_geometry_bytes = drawn_max_bytes.max(prewarm_max_bytes);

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

fn byte_len<T>(elements: usize) -> usize {
    elements * std::mem::size_of::<T>()
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod untinted_tests;
