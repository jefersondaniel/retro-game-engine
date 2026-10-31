//! Per-frame texture upload budget for the residency planner (ADR 0020).
//!
//! `TextureUploadBudget` is the host-facing policy value. `UploadAllowance` is
//! the private per-frame counter the planner spends in draw order. The first
//! upload of a frame is always granted, so a texture larger than the whole
//! budget still uploads eventually instead of starving forever.

/// Maximum bytes the residency planner schedules for upload per drawable
/// frame, counted per texture format (an index texel is one byte). Uses that
/// don't fit are deferred to a later frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextureUploadBudget {
    max_bytes_per_frame: Option<u64>,
}

impl TextureUploadBudget {
    /// Default budget: two 1024x1024 RGBA8 textures per frame.
    pub const DEFAULT_BYTES_PER_FRAME: u64 = 8 * 1024 * 1024;

    pub const fn bytes_per_frame(bytes: u64) -> Self {
        Self {
            max_bytes_per_frame: Some(bytes),
        }
    }

    /// Never defer uploads. Intended for tests and tools, not host frame loops.
    pub const fn unlimited() -> Self {
        Self {
            max_bytes_per_frame: None,
        }
    }

    pub const fn max_bytes_per_frame(self) -> Option<u64> {
        self.max_bytes_per_frame
    }
}

impl Default for TextureUploadBudget {
    fn default() -> Self {
        Self::bytes_per_frame(Self::DEFAULT_BYTES_PER_FRAME)
    }
}

/// Remaining upload allowance for the frame being planned.
#[derive(Debug, Clone, Copy)]
pub(super) struct UploadAllowance {
    remaining_bytes: Option<u64>,
    granted_uploads: u32,
}

impl UploadAllowance {
    pub(super) const fn new(budget: TextureUploadBudget) -> Self {
        Self {
            remaining_bytes: budget.max_bytes_per_frame,
            granted_uploads: 0,
        }
    }

    /// Grant an upload of `bytes` if it fits, or if nothing was granted yet.
    pub(super) fn try_grant(&mut self, bytes: u64) -> bool {
        let Some(remaining) = self.remaining_bytes else {
            self.granted_uploads += 1;
            return true;
        };
        if self.granted_uploads > 0 && bytes > remaining {
            return false;
        }
        self.remaining_bytes = Some(remaining.saturating_sub(bytes));
        self.granted_uploads += 1;
        true
    }
}
