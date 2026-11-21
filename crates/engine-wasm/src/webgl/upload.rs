//! Upload action boundaries, and the one GL error check the web host makes.
//!
//! `getError` is not a cheap read in a browser. Chromium answers it from the
//! GPU process, so the call waits until that process has run every command sent
//! before it (`GLES2Implementation::GetGLError` sends `GetError` and waits for
//! the result). Measured on Mali-450 and Mali-G52 under Chromium 108, two calls
//! inside a frame took its callback from about 1 ms to 13 and 32 ms. So the
//! web host asks only where a texture's storage is allocated (`texImage2D`),
//! which happens when content loads or a texture is replaced whole, and never
//! after buffer uploads, region uploads into an existing texture, draws or
//! state changes (ADR 0082). The native GL host keeps its checks, where the
//! call is cheap.
//!
//! An unchecked call that failed leaves its error flag set, and the next check
//! reads it. A check can't tell its own allocation's error from one left
//! earlier, so it judges by kind ([`classify_allocation_error`]):
//!
//! - `OUT_OF_MEMORY`: the allocation failed, whoever set the flag. The GPU is
//!   out of memory either way; the texture is deleted, the frame fails, and the
//!   residency plan uploads it again on a later frame.
//! - `CONTEXT_LOST_WEBGL`: the context is gone; the frame fails and the next
//!   poll handles the loss.
//! - Any other error: an earlier call's. The allocation's own arguments are
//!   valid by construction (a size within the context's limits, matching format
//!   and type, a source of exactly the texture's bytes), so the texture is kept
//!   and the error is reported through the rate-limited console diagnostics.
//!
//! What an unchecked failure does instead of failing the frame: a buffer
//! upload that failed leaves an empty store, and Chromium skips the draws that
//! read it with an `INVALID_OPERATION`, so that run is missing from the picture
//! until it is uploaded again. Current Chromium creates WebGL contexts that are
//! lost on a real `OUT_OF_MEMORY` from the driver, which the loss path then
//! rebuilds. A failed region upload leaves those texels stale until the
//! texture's next upload. Either error is logged at the next allocation check.

use std::fmt;

use web_sys::WebGlRenderingContext;

/// Apply `actions` in order and stop at the first host-side error, returning
/// how many were applied. The applied prefix is what the shared plan commits,
/// so a failure part way leaves the rest to be planned again.
pub(super) fn apply_actions_until_error<T>(
    actions: &[T],
    mut apply: impl FnMut(&T) -> anyhow::Result<()>,
) -> (usize, anyhow::Result<()>) {
    for (index, action) in actions.iter().enumerate() {
        if let Err(error) = apply(action) {
            return (index, Err(error));
        }
    }
    (actions.len(), Ok(()))
}

/// A GL error code, as `getError` returns it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct GlErrorCode(u32);

impl GlErrorCode {
    pub(crate) fn new(code: u32) -> Self {
        Self(code)
    }
}

impl fmt::Display for GlErrorCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "0x{:04x}", self.0)
    }
}

/// What the error flag says after a texture's storage was allocated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AllocationCheck {
    /// No error: the storage exists.
    Allocated,
    /// The storage exists; the flag held an error that an earlier, unchecked
    /// call left, to report.
    AllocatedAfterEarlierError(GlErrorCode),
    /// The allocation failed, or the context is lost: the texture is unusable.
    Failed(GlErrorCode),
}

/// Judge the error `getError` returned right after a storage allocation.
pub(super) fn classify_allocation_error(error: u32) -> AllocationCheck {
    match error {
        WebGlRenderingContext::NO_ERROR => AllocationCheck::Allocated,
        WebGlRenderingContext::OUT_OF_MEMORY | WebGlRenderingContext::CONTEXT_LOST_WEBGL => {
            AllocationCheck::Failed(GlErrorCode::new(error))
        }
        other => AllocationCheck::AllocatedAfterEarlierError(GlErrorCode::new(other)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_action_keeps_the_prefix_and_stops_later_actions() {
        for failed_index in 0..4 {
            let mut visited = Vec::new();
            let (applied, result) = apply_actions_until_error(&[0, 1, 2, 3], |&action| {
                visited.push(action);
                if action == failed_index {
                    anyhow::bail!("upload {action} failed");
                }
                Ok(())
            });
            assert_eq!(applied, failed_index);
            assert_eq!(visited, (0..=failed_index).collect::<Vec<_>>());
            assert!(result.is_err());
        }
        let (applied, result) = apply_actions_until_error(&[0, 1, 2, 3], |_| Ok(()));
        assert_eq!(applied, 4);
        assert!(result.is_ok());
    }

    #[test]
    fn out_of_memory_and_a_lost_context_fail_the_allocation() {
        for error in [
            WebGlRenderingContext::OUT_OF_MEMORY,
            WebGlRenderingContext::CONTEXT_LOST_WEBGL,
        ] {
            assert_eq!(
                classify_allocation_error(error),
                AllocationCheck::Failed(GlErrorCode::new(error))
            );
        }
    }

    #[test]
    fn other_errors_are_an_earlier_calls_and_keep_the_texture() {
        for error in [
            WebGlRenderingContext::INVALID_ENUM,
            WebGlRenderingContext::INVALID_VALUE,
            WebGlRenderingContext::INVALID_OPERATION,
            WebGlRenderingContext::INVALID_FRAMEBUFFER_OPERATION,
        ] {
            assert_eq!(
                classify_allocation_error(error),
                AllocationCheck::AllocatedAfterEarlierError(GlErrorCode::new(error))
            );
        }
        assert_eq!(
            classify_allocation_error(WebGlRenderingContext::NO_ERROR),
            AllocationCheck::Allocated
        );
    }

    #[test]
    fn error_codes_print_as_gl_writes_them() {
        assert_eq!(
            GlErrorCode::new(WebGlRenderingContext::OUT_OF_MEMORY).to_string(),
            "0x0505"
        );
    }
}
