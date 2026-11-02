//! Render diagnostics types shared by game code and host runners.
//!
//! These types describe the most recently completed host render as read-only
//! observations. They are intentionally counts, not controls for batching,
//! upload policy, backend capability selection, or GPU profiling.

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RenderPrimitiveStats {
    /// Quads (sprites, sprite tiles, text glyphs) drawn in the render
    /// attempt, whether extracted this frame or kept from an earlier one.
    /// Culled items and the culled tiles and glyphs of partly visible ones
    /// are not counted.
    pub quads: u32,
    /// Meshes drawn in the render attempt.
    pub meshes: u32,
    /// Total primitives drawn in the render attempt.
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
    /// What the render attempt drew.
    pub primitive_counts: RenderPrimitiveStats,
    /// Number of compatible contiguous batches planned by the host renderer.
    pub batches: u32,
    /// Number of backend draw calls submitted for the render attempt.
    pub draw_calls: u32,
    /// Number of backend texture uploads applied during the render attempt.
    pub texture_uploads: u32,
    /// Bytes of texel data those uploads sent. A texture that changed in
    /// place (an image added to an atlas page, a palette row written, a new
    /// glyph) sends only the rectangles that changed (ADR 0045).
    pub uploaded_texture_bytes: u64,
    /// Number of textures whose upload was deferred to a later frame by the
    /// host's per-frame upload budget, prewarm requests included. Draws
    /// using them were skipped. Loading screens should ask
    /// `Renderer::has_pending_work` instead, which also covers sources still
    /// loading and requests made this frame.
    pub deferred_texture_uploads: u32,
    /// Bytes of GPU texture memory resident after the render, counted per
    /// format (an index texel is one byte). Hosts keep it under a resident
    /// budget by evicting the least recently drawn textures (ADR 0030).
    pub resident_texture_bytes: u64,
    /// Number of backend buffer upload actions applied during the render attempt.
    pub buffer_uploads: u32,
    /// Bytes of vertex data uploaded. Layers that did not change upload
    /// nothing, so this is 0 when nothing changed or only layer transforms
    /// moved (ADR 0044).
    pub uploaded_vertex_bytes: u32,
    /// Parts of layers (runs of the draw order on one layer) whose geometry
    /// was kept from an earlier frame because nothing in them changed.
    pub layers_reused: u32,
    /// Parts of layers extracted and uploaded again because something in
    /// them, or a resource they draw, changed.
    pub layers_rebuilt: u32,
    /// Items not drawn because nothing of them can show: they lie outside
    /// the screen or their clip, or their clips leave nothing (ADR 0046).
    /// On layers whose transform the GPU applies, items up to half a screen
    /// beyond the edges are still drawn and not counted, so the layer can
    /// move without being extracted again. Hidden items are not counted.
    pub culled_items: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[doc(hidden)]
pub struct ImageInstallStats {
    pub installed_images: u32,
    pub installed_bytes: u64,
}
