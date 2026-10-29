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
mod frame_target;
mod layout;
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
    AppliedBufferActionPrefix, BufferAction, BufferCapacityState, BufferKind, BufferUploadPlan,
    BufferUsageBytes, BufferUsageStats, GpuBufferByteCapacity, GpuBufferByteCount,
};
pub use capabilities::{
    BufferUpdatePath, DesktopGlProfile, GlCapabilities, GlLimits, GlPlanError, IndexCaps,
    LibretroGlContext, ShaderSupport, SubmissionCaps, SubmissionPath, TextureCaps,
};
pub use frame_target::{
    FramebufferIntent, GlContentRect, GlFrameTarget, GlLogicalResolution, PhysicalTargetSize,
    ScissorOrigin,
};
pub use layout::{VertexAttribute, VertexComponentType, VertexLayout, VertexSemantic};
pub use residency::{
    AppliedTextureActionPrefix, DrawableFrameIndex, ResidentTextureKey, SamplerKey, TextureAction,
    TextureActionPlan, TextureResidency, TextureResidencyPolicy, TextureResidencyScratch,
    TextureResidencyScratchCapacities, TextureResidencyStats, TextureUploadBudget,
    TextureUploadBytes, TextureUploadReason, TextureUploadStats, TextureUseOrdinal,
    UnusedFrameGrace,
};
pub use shader::{
    shader_source, ShaderContract, ShaderDialect, ShaderSource, GLSL_120_COMPAT_SOURCE,
    GLSL_ES_100_SOURCE, STANDARD_SHADER_CONTRACT,
};
pub use state::{
    lower_blend, BlendCommand, BlendConstant, BlendEquation, BlendFactor, ClearCommand,
    GlClearColor, GlScissorRect, GlViewport, RepeatCommand, ScissorCommand, SourceScale,
    StateCommand,
};
pub use submission::{
    BatchIndex, DrawCommand, DrawOrdinal, DrawableBatch, IndexBufferByteOffset, IndexCount,
    SubmissionCommand, SubmissionPlan, SubmissionPlanner, SubmissionScratch,
    SubmissionScratchCapacities, SubmissionStats, VertexBase,
};
pub use texture::{
    BatchTexture, BatchTextureKey, TextureIdentity, TextureRevision, TextureSize,
    TextureUploadSource,
};
#[allow(deprecated)]
pub use vertex::DEFAULT_MAX_UPLOAD_BYTES_PER_BATCH;
pub use vertex::{
    DEFAULT_MAX_GEOMETRY_BYTES_PER_BATCH, DEFAULT_MAX_QUADS_PER_BATCH, FLOATS_PER_VERTEX,
    INDICES_PER_QUAD, STANDARD_VERTEX_LAYOUT, VERTICES_PER_QUAD,
};

#[doc(hidden)]
pub type GlPath = SubmissionPath;

#[doc(hidden)]
pub type RenderPathStats = SubmissionPath;
