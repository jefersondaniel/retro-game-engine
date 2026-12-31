//! How much texture data hosts move to and keep on the GPU (ADR 0042).
//!
//! `TextureBudget` is the game-facing setting: `GameConfig::texture_budget`
//! sets it at startup and `Renderer::set_texture_budget` changes it between
//! frames, for example to upload faster behind a loading screen. Hosts read
//! `Renderer::texture_budget` every frame and hand it to the GL residency
//! planner in `engine-gl`, which owns the actual pacing and eviction
//! (ADR 0020, ADR 0030). This module only holds the numbers.

/// How much texture data the host uploads to the GPU per frame and keeps
/// there. Both count real bytes per format: an RGBA pixel is 4 bytes, an
/// indexed pixel 1. A large picture that is opaque and grey throughout also
/// takes 1 on most hosts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextureBudget {
    /// Texture bytes uploaded in one frame for prewarm requests, after what
    /// the frame draws. What a frame draws always uploads that frame, over
    /// this if it must, so nothing drawn is ever missing; the frame takes
    /// longer instead, and `RenderStats::texture_bytes_over_upload_budget`
    /// counts the excess (ADR 0069). Prewarm uploads that don't fit wait for
    /// a later frame, but the first upload of a frame always goes through, so
    /// a prewarmed picture larger than the budget still uploads. Higher values
    /// load scenes in fewer frames but make the frames that upload slower.
    /// Default 8 MiB.
    pub upload_bytes_per_frame: u64,
    /// Most texture bytes kept on the GPU. Beyond it, the textures drawn
    /// least recently are freed and upload again the next time they are
    /// drawn; textures drawn this frame are never freed. Higher values avoid
    /// re-uploads but use more GPU memory, which phones have little of.
    /// Default 64 MiB.
    pub resident_bytes: u64,
}

impl TextureBudget {
    /// Default upload budget: two 1024 x 1024 RGBA pictures per frame.
    pub const DEFAULT_UPLOAD_BYTES_PER_FRAME: u64 = 8 * 1024 * 1024;
    /// Default resident budget: a busy 2D scene with room to spare on
    /// phones with 1 GB of memory.
    pub const DEFAULT_RESIDENT_BYTES: u64 = 64 * 1024 * 1024;
}

impl Default for TextureBudget {
    fn default() -> Self {
        Self {
            upload_bytes_per_frame: Self::DEFAULT_UPLOAD_BYTES_PER_FRAME,
            resident_bytes: Self::DEFAULT_RESIDENT_BYTES,
        }
    }
}
