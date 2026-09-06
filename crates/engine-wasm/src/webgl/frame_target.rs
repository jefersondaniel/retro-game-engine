//! Frame-target construction for WebGL submission planning.
//!
//! The browser renderer uses the current canvas backing-store size as the
//! drawable target and keeps the actual WebGL default framebuffer host-local.
//! This helper adapts `engine-core` projection fits into the pure `engine-gl`
//! target descriptor without duplicating projection or scissor math.

use engine_core::{ProjectionFit, ViewportConfig};
use engine_gl::{FramebufferIntent, GlFrameTarget, GlLogicalResolution, ScissorOrigin};

pub(super) fn drawable_frame_target(
    viewport: ViewportConfig,
    fit: ProjectionFit,
) -> Option<GlFrameTarget> {
    GlFrameTarget::drawable(
        fit,
        GlLogicalResolution::from_uvec2(viewport.size),
        FramebufferIntent::UseCurrentDrawable,
        ScissorOrigin::UpperLeft,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine_core::{uvec2, Projection};

    #[test]
    fn zero_physical_output_uses_skip_path() {
        let viewport = ViewportConfig {
            size: uvec2(320, 240),
            projection: Projection::Letterbox,
        };
        let fit = viewport.fit_to_physical_output(uvec2(0, 240));
        assert!(drawable_frame_target(viewport, fit).is_none());
    }

    #[test]
    fn drawable_target_uses_current_drawable_and_upper_left_scissors() {
        let viewport = ViewportConfig {
            size: uvec2(320, 240),
            projection: Projection::Letterbox,
        };
        let fit = viewport.fit_to_physical_output(uvec2(640, 480));
        let target = drawable_frame_target(viewport, fit).expect("drawable target");
        assert_eq!(
            target.framebuffer_intent(),
            FramebufferIntent::UseCurrentDrawable
        );
        assert_eq!(target.scissor_origin(), ScissorOrigin::UpperLeft);
        assert_eq!(target.logical_resolution().as_uvec2(), uvec2(320, 240));
    }
}
