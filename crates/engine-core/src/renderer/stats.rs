//! Render diagnostics types shared by game code and host runners.
//!
//! These types describe the most recently completed host render as read-only
//! observations. They are intentionally counts and coarse path labels, not
//! controls for batching, upload policy, backend capability selection, or GPU
//! profiling.

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RenderPrimitiveStats {
    /// Extracted quad primitives observed for the render attempt.
    pub quads: u32,
    /// Extracted mesh primitives observed for the render attempt.
    pub meshes: u32,
    /// Total extracted primitives observed for the render attempt.
    ///
    /// Engine-produced values currently equal `quads + meshes`. If future
    /// primitive kinds are added, `total` remains the all-primitives count while
    /// named fields continue to report their individual categories.
    pub total: u32,
}

/// Read-only diagnostics for the most recently completed host render attempt.
///
/// These fields are observations, not batching controls, performance guarantees,
/// or backend policy knobs. Host runners may report default zero stats for
/// skipped unavailable or zero-sized drawable frames.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RenderStats {
    /// Primitive counts extracted from retained renderer state.
    pub primitive_counts: RenderPrimitiveStats,
    /// Number of compatible contiguous batches planned by the host renderer.
    pub batches: u32,
    /// Number of backend draw calls submitted for the render attempt.
    pub draw_calls: u32,
    /// Number of backend texture uploads applied during the render attempt.
    pub texture_uploads: u32,
    /// Number of textures whose upload was deferred to a later frame by the
    /// host's per-frame upload budget. Draws using them were skipped, so this
    /// is non-zero while newly loaded or rebuilt textures are still streaming in.
    /// Textures requested with `Renderer::prewarm` count too: when this is 0,
    /// every texture drawn or prewarmed in that render is resident.
    pub deferred_texture_uploads: u32,
    /// Bytes of GPU texture memory resident after the render, counted per
    /// format (an index texel is one byte). Hosts keep it under a resident
    /// budget by evicting the least recently drawn textures (ADR 0030).
    pub resident_texture_bytes: u64,
    /// Number of backend dynamic-buffer upload actions applied during the render attempt.
    pub buffer_uploads: u32,
    /// Bytes of vertex data uploaded by the dynamic vertex path.
    pub uploaded_vertex_bytes: u32,
    /// Coarse renderer path used by the host renderer.
    pub path: RenderPath,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[doc(hidden)]
pub struct ImageInstallStats {
    pub installed_images: u32,
    pub installed_bytes: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RenderPath {
    /// Dynamic vertex/index buffers updated by the host renderer each frame.
    #[default]
    DynamicVertex,
    /// Reserved for a future advanced path selected by a host renderer.
    Advanced,
}
