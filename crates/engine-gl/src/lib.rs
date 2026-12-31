//! Pure Rust OpenGL-family rendering plans for host runners.
//!
//! This crate contains backend-neutral data used by WebGL, GLES, desktop GL,
//! and libretro GL host renderers: normalized capabilities, shader/layout
//! contracts, contiguous batch planning, and reusable per-frame scratch. It
//! never owns a GL context, framebuffer, host window, or backend-native handle.
//! Host crates compile shaders, bind attributes, upload buffers/textures, and
//! submit draws through their platform APIs.

mod batch;
mod buffer;
mod capabilities;
mod edge_repeat;
mod frame_target;
mod layer_cache;
mod layout;
mod present;
mod residency;
mod shader;
mod state;
mod submission;
mod texture;
mod vertex;

#[cfg(test)]
mod allocation_counter;
#[cfg(test)]
mod recording;
#[cfg(test)]
mod test_support;

#[cfg(test)]
#[global_allocator]
static TEST_ALLOCATOR: allocation_counter::CountingAllocator =
    allocation_counter::CountingAllocator;

#[allow(deprecated)]
pub use batch::{build_quad_batches, build_render_batches};
pub use batch::{
    Batch, BatchFrame, BatchKey, BatchPlanner, BatchScratch, BatchScratchCapacities, BatchStats,
    PrimitiveStats, TextureStats,
};
pub use buffer::{
    AppliedBufferActionPrefix, BufferAction, BufferKind, BufferUploadPlan, BufferUsageBytes,
    BufferUsageStats, GeometrySlot, GpuBufferByteCount,
};
pub use capabilities::{
    BufferUpdatePath, DesktopGlProfile, GlCapabilities, GlLimits, GlPlanError, IndexCaps,
    LibretroGlContext, ShaderSupport, SubmissionCaps, SubmissionPath, TextureCaps,
};
pub use edge_repeat::EdgeRepeat;
pub use frame_target::{
    FramebufferIntent, GlContentRect, GlFrameTarget, GlLogicalResolution, PhysicalTargetSize,
    ScissorOrigin,
};
pub use layer_cache::{LayerRunCache, LayerRunStats, RendererRunSource, RunSource};
pub use layout::{VertexAttribute, VertexComponentType, VertexLayout, VertexSemantic};
pub use present::{
    present_quad, present_shader_source, PresentPass, PresentQuadUpload, PRESENT_ADD_UNIFORM,
    PRESENT_MULTIPLY_UNIFORM, PRESENT_POSITION_ATTRIBUTE, PRESENT_POSITION_LOCATION,
    PRESENT_QUAD_BYTES, PRESENT_TEXTURE_UNIFORM, PRESENT_TEX_COORD_ATTRIBUTE,
    PRESENT_TEX_COORD_LOCATION, PRESENT_VERTEX_FLOATS,
};
pub use residency::{
    AppliedTextureActionPrefix, DrawableFrameIndex, ResidentTextureKey, ResidentTextureMap,
    SamplerKey, TextureAction, TextureActionPlan, TextureKeyHasher, TextureResidency,
    TextureResidencyPolicy, TextureResidencyScratch, TextureResidencyScratchCapacities,
    TextureResidencyStats, TextureResidentBudget, TextureUploadBudget, TextureUploadBytes,
    TextureUploadReason, TextureUploadStats, TextureUseOrdinal,
};
pub use shader::{
    layer_effects_uniform, shader_source, ShaderContract, ShaderDialect, ShaderSource,
    ShaderVariant, STANDARD_SHADER_CONTRACT,
};
pub use state::{
    lower_blend, BlendCommand, BlendEquation, BlendFactor, ClearCommand, GlClearColor,
    GlScissorRect, GlViewport, LayerTransform, RepeatUniforms, ScissorCommand, SourceScale,
    StateCommand,
};
pub use submission::{
    BatchIndex, DrawCommand, DrawOrdinal, DrawableBatch, IndexBufferByteOffset, IndexCount,
    SubmissionCommand, SubmissionPlan, SubmissionPlanner, SubmissionScratch,
    SubmissionScratchCapacities, SubmissionStats, VertexBase,
};
pub use texture::{
    region_texels, BatchTexture, BatchTextureKey, TextureFormat, TextureIdentity, TextureRevision,
    TextureSize, TextureUploadSource, UploadTexels,
};
#[allow(deprecated)]
pub use vertex::DEFAULT_MAX_UPLOAD_BYTES_PER_BATCH;
pub use vertex::{
    DEFAULT_MAX_GEOMETRY_BYTES_PER_BATCH, DEFAULT_MAX_QUADS_PER_BATCH, FLOATS_PER_VERTEX,
    INDICES_PER_QUAD, STANDARD_VERTEX_LAYOUT, VERTICES_PER_QUAD,
};

// Sizes of private structs the per-frame planning walks, for measuring tools.
#[doc(hidden)]
pub use layer_cache::CACHED_RUN_BYTES;
#[doc(hidden)]
pub use residency::{RESIDENT_TEXTURE_BYTES, TEXTURE_FRAME_USE_BYTES};

#[doc(hidden)]
pub type GlPath = SubmissionPath;

#[doc(hidden)]
pub type RenderPathStats = SubmissionPath;
