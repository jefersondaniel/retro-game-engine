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
    /// Pictures copied to the GPU in this frame: pictures drawn for the
    /// first time, and pictures that changed. 0 on most frames.
    pub texture_uploads: u32,
    /// Bytes those copies sent. A picture that changed in place sends only
    /// what changed: a picture added to an atlas page, a palette's row, a
    /// letter of text shown for the first time (ADR 0045).
    pub uploaded_texture_bytes: u64,
    /// Number of prewarm uploads deferred to a later frame by the per-frame
    /// upload budget. What a frame draws is never deferred: it uploads that
    /// frame, over the budget if it must (ADR 0069). Loading screens should ask
    /// `Renderer::has_pending_work` instead, which also covers sources still
    /// loading and requests made this frame.
    pub deferred_texture_uploads: u32,
    /// Bytes the textures this frame draws uploaded beyond the per-frame
    /// upload budget, which they may so that nothing drawn is missing. 0 when
    /// the budget held them; a frame that went over may have taken longer.
    pub texture_bytes_over_upload_budget: u64,
    /// Bytes of GPU texture memory resident after the render, counted per
    /// format (an index texel is one byte). Hosts keep it under a resident
    /// budget by evicting the least recently drawn textures (ADR 0030).
    pub resident_texture_bytes: u64,
    /// Number of backend buffer upload actions applied during the render attempt.
    pub buffer_uploads: u32,
    /// Bytes of shape data (the corners of sprites, letters and meshes)
    /// sent to the GPU. A layer that changed sends only itself, and layers
    /// that did not change send nothing, so this is 0 when nothing changed
    /// or only layers moved (ADR 0044, ADR 0052).
    pub uploaded_vertex_bytes: u32,
    /// Layers drawn from what an earlier frame built, because nothing on
    /// them changed; they cost almost nothing. Layers that share a priority
    /// with another layer can count as several parts.
    pub layers_reused: u32,
    /// Layers built again this frame because an item on them, or a picture
    /// they show, changed. Changing one item rebuilds its whole layer;
    /// moving the layer itself with `set_layer_transform` does not.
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
