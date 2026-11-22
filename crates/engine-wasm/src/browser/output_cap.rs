//! Capping the canvas's backing store at the game's logical size (ADR 0084).
//!
//! Under `RenderResolution::Logical` and `LogicalCapped` the frame is made at
//! (at most) the logical size, and the present pass only scales it up onto a
//! backing store of CSS size x `devicePixelRatio`. The browser's compositor
//! scales the canvas onto the page anyway, so a store larger than the
//! picture's own pixels pays twice for the same scaling: the GPU fills the
//! larger store, then the compositor reads it. Here the store is made no
//! larger than what puts the projection's content rect at the logical size,
//! scaled uniformly so the canvas keeps its CSS aspect ratio (a 960x457 page
//! never gets a 1280x720 store stretched onto it), and the compositor does the
//! scaling, nearest or smooth as the present filter says (CSS
//! `image-rendering`). A store already smaller is left as it is, and no side
//! is ever made larger than requested, so the compositor only scales up.
//!
//! `Projection::IntegerScale` is not capped: the game asked for whole
//! multiples of its pixels, which the present pass gives and a compositor
//! scaling a capped store by the page's own ratio would not.
//!
//! Measured under Chromium 108 on a Mali-450 stick at a 1920x914 page: with the
//! store at 1280x720, 48 to 50% of the frames of the two-pass path made 60 fps,
//! and 82 to 84% when the scene was drawn straight into the store; at
//! 1920x914, straight drawing made 36%.

use engine_core::{PresentFilter, Projection, RenderResolution, UVec2, ViewportConfig};

/// The logical viewport a backing store is capped for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LogicalOutputCap {
    viewport: ViewportConfig,
}

impl LogicalOutputCap {
    /// The cap for a frame made at `resolution` in `viewport`: none when the
    /// frame is made at the store's size (`Output`) or scaled by whole
    /// multiples (`IntegerScale`).
    pub(crate) fn for_frame(
        resolution: RenderResolution,
        viewport: ViewportConfig,
    ) -> Option<Self> {
        match (resolution, viewport.projection) {
            (RenderResolution::Output, _) | (_, Projection::IntegerScale) => None,
            (RenderResolution::Logical | RenderResolution::LogicalCapped, _) => {
                Some(Self { viewport })
            }
        }
    }

    /// The largest store, at most `requested`, whose content rect is no larger
    /// than the logical size.
    pub(crate) fn limit(self, requested: UVec2) -> UVec2 {
        let logical = self.viewport.size.max(UVec2::ONE);
        let requested = requested.max(UVec2::ONE);
        let content = self
            .viewport
            .fit_to_physical_output(requested)
            .content_size_physical;
        if content.x <= logical.x && content.y <= logical.y {
            return requested;
        }
        match self.viewport.projection {
            // Stretch fills the store whatever its shape: the logical size,
            // where the request is larger.
            Projection::Stretch => requested.min(logical),
            // One scale for both axes: the side that limits the content is
            // made the logical size, the other one keeps the request's shape
            // and is never shorter than the logical size, so the content rect
            // is exactly the logical size.
            Projection::Letterbox => {
                let width_limited =
                    requested.x as u64 * logical.y as u64 <= requested.y as u64 * logical.x as u64;
                if width_limited {
                    let height = scaled_axis(requested.y, logical.x, requested.x).max(logical.y);
                    UVec2::new(logical.x, height.min(requested.y))
                } else {
                    let width = scaled_axis(requested.x, logical.y, requested.y).max(logical.x);
                    UVec2::new(width.min(requested.x), logical.y)
                }
            }
            // `for_frame` makes no cap for it; uncapped if one is made anyway.
            Projection::IntegerScale => requested,
        }
    }
}

/// How the compositor scales the canvas's backing store onto the page: the
/// CSS `image-rendering` the canvas is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CanvasImageRendering {
    /// No value of the engine's: the page's own CSS applies. The store is the
    /// page's size, so the compositor barely scales it.
    PageDefault,
    /// `auto`: smooth scaling, for `PresentFilter::Linear`.
    Smooth,
    /// `pixelated`: nearest-neighbour scaling, for `PresentFilter::Nearest`.
    Pixelated,
}

impl CanvasImageRendering {
    /// While the store is capped the compositor does the present pass's
    /// scaling, so it takes the present filter.
    pub(crate) fn for_frame(cap: Option<LogicalOutputCap>, filter: PresentFilter) -> Self {
        match (cap, filter) {
            (None, _) => Self::PageDefault,
            (Some(_), PresentFilter::Linear) => Self::Smooth,
            (Some(_), PresentFilter::Nearest) => Self::Pixelated,
        }
    }

    /// The CSS value, or `None` to leave the page's own.
    pub(crate) fn css_value(self) -> Option<&'static str> {
        match self {
            Self::PageDefault => None,
            Self::Smooth => Some("auto"),
            Self::Pixelated => Some("pixelated"),
        }
    }
}

/// `value * numerator / denominator`, rounded.
fn scaled_axis(value: u32, numerator: u32, denominator: u32) -> u32 {
    let scaled = value as f64 * numerator as f64 / denominator.max(1) as f64;
    scaled.round().clamp(1.0, u32::MAX as f64) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine_core::uvec2;

    fn viewport(size: UVec2, projection: Projection) -> ViewportConfig {
        ViewportConfig { size, projection }
    }

    fn cap(size: UVec2, projection: Projection) -> LogicalOutputCap {
        LogicalOutputCap::for_frame(RenderResolution::LogicalCapped, viewport(size, projection))
            .expect("a logical render resolution is capped")
    }

    fn content(cap: LogicalOutputCap, store: UVec2) -> UVec2 {
        cap.viewport
            .fit_to_physical_output(store)
            .content_size_physical
    }

    #[test]
    fn a_wide_page_keeps_its_shape_and_the_content_is_the_logical_size() {
        let cap = cap(uvec2(1280, 720), Projection::Letterbox);
        let store = cap.limit(uvec2(1920, 936));
        assert_eq!(store, uvec2(1477, 720));
        assert_eq!(content(cap, store), uvec2(1280, 720));
    }

    #[test]
    fn a_tall_page_keeps_its_shape_and_the_content_is_the_logical_size() {
        let cap = cap(uvec2(1280, 720), Projection::Letterbox);
        let store = cap.limit(uvec2(2160, 1920));
        assert_eq!(store, uvec2(1280, 1138));
        assert_eq!(content(cap, store), uvec2(1280, 720));
    }

    #[test]
    fn a_store_whose_content_fits_is_left_as_it_is() {
        let cap = cap(uvec2(1280, 720), Projection::Letterbox);
        assert_eq!(cap.limit(uvec2(960, 457)), uvec2(960, 457));
        assert_eq!(cap.limit(uvec2(1280, 720)), uvec2(1280, 720));
    }

    #[test]
    fn a_capped_store_is_never_larger_than_requested() {
        let cap = cap(uvec2(320, 240), Projection::Letterbox);
        for requested in [
            uvec2(321, 1),
            uvec2(1, 241),
            uvec2(1919, 1081),
            uvec2(4000, 241),
        ] {
            let store = cap.limit(requested);
            assert!(
                store.x <= requested.x && store.y <= requested.y,
                "{requested} gave {store}"
            );
        }
    }

    #[test]
    fn stretch_is_capped_per_axis() {
        let cap = cap(uvec2(640, 480), Projection::Stretch);
        assert_eq!(cap.limit(uvec2(1920, 400)), uvec2(640, 400));
    }

    #[test]
    fn integer_scale_and_output_are_not_capped() {
        let integer = viewport(uvec2(320, 240), Projection::IntegerScale);
        let letterbox = viewport(uvec2(320, 240), Projection::Letterbox);
        assert_eq!(
            LogicalOutputCap::for_frame(RenderResolution::Logical, integer),
            None
        );
        assert_eq!(
            LogicalOutputCap::for_frame(RenderResolution::Output, letterbox),
            None
        );
        assert!(LogicalOutputCap::for_frame(RenderResolution::Logical, letterbox).is_some());
    }

    #[test]
    fn the_compositor_takes_the_present_filter_only_while_the_store_is_capped() {
        let cap = Some(cap(uvec2(320, 240), Projection::Letterbox));
        assert_eq!(
            CanvasImageRendering::for_frame(cap, PresentFilter::Nearest).css_value(),
            Some("pixelated")
        );
        assert_eq!(
            CanvasImageRendering::for_frame(cap, PresentFilter::Linear).css_value(),
            Some("auto")
        );
        assert_eq!(
            CanvasImageRendering::for_frame(None, PresentFilter::Nearest).css_value(),
            None
        );
    }
}
