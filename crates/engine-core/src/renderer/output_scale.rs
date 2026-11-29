//! Host-owned output-scale context for render extraction.
//!
//! Hosts derive this context from the actual `ProjectionFit` they will render
//! into. The renderer uses it for internal TTF raster scale decisions and
//! physical-pixel snapping without exposing browser DPR, window-system scale, or
//! physical output policy to game code.

use glam::Vec2;

use super::{ProjectionFit, ViewportConfig};

const SCALE_STEPS_PER_UNIT: u16 = 64;
const MIN_SCALE_STEPS: u16 = 16;
const MAX_SCALE_STEPS: u16 = 256;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RendererOutputContext {
    fit: ProjectionFit,
}

impl RendererOutputContext {
    #[doc(hidden)]
    pub fn from_projection_fit(fit: ProjectionFit) -> Self {
        Self { fit }
    }

    pub(crate) fn default_for_viewport(viewport: ViewportConfig) -> Self {
        Self {
            fit: viewport.fit_to_physical_output(viewport.size),
        }
    }

    pub(crate) fn ttf_raster_scale(self, previous: QuantizedOutputScale) -> QuantizedOutputScale {
        let scale = self.fit.logical_to_physical_scale;
        let actual = scale.x.max(scale.y);
        QuantizedOutputScale::from_actual_with_hysteresis(actual, previous)
    }

    /// Whether the scene is drawn with fewer pixels than the logical
    /// viewport on either axis: what `TextSnap::WhenMinified` snaps in.
    pub(crate) fn is_minified(self) -> bool {
        let scale = self.fit.logical_to_physical_scale;
        !self.fit.is_empty() && (scale.x < 1.0 || scale.y < 1.0)
    }

    /// `positions` moved by the one delta that puts the first on the
    /// floor of its pixel in the fit's physical grid, so the quad keeps its
    /// size and shape.
    pub(crate) fn snap_quad_origin(self, positions: [Vec2; 4]) -> [Vec2; 4] {
        let fit = self.fit;
        let scale = fit.logical_to_physical_scale;
        if fit.is_empty() || scale.x <= 0.0 || scale.y <= 0.0 {
            return positions;
        }

        let origin = positions[0];
        let physical = fit.content_origin_physical.as_vec2() + origin * scale;
        let snapped = physical.floor();
        let snapped_logical = (snapped - fit.content_origin_physical.as_vec2()) / scale;
        let delta = snapped_logical - origin;
        [
            positions[0] + delta,
            positions[1] + delta,
            positions[2] + delta,
            positions[3] + delta,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct QuantizedOutputScale {
    steps: u16,
}

impl QuantizedOutputScale {
    pub(crate) const ONE: Self = Self {
        steps: SCALE_STEPS_PER_UNIT,
    };

    pub(crate) fn from_actual(actual: f32) -> Self {
        let actual = if actual.is_finite() && actual > 0.0 {
            actual
        } else {
            1.0
        };
        let steps = (actual * SCALE_STEPS_PER_UNIT as f32)
            .round()
            .clamp(MIN_SCALE_STEPS as f32, MAX_SCALE_STEPS as f32) as u16;
        Self { steps }
    }

    pub(crate) fn from_actual_with_hysteresis(actual: f32, previous: Self) -> Self {
        let actual = if actual.is_finite() && actual > 0.0 {
            actual
        } else {
            1.0
        };
        let actual_steps = (actual * SCALE_STEPS_PER_UNIT as f32)
            .clamp(MIN_SCALE_STEPS as f32, MAX_SCALE_STEPS as f32);
        if (actual_steps - previous.steps as f32).abs() <= 1.0 {
            previous
        } else {
            Self::from_actual(actual)
        }
    }

    pub(crate) fn as_f32(self) -> f32 {
        self.steps as f32 / SCALE_STEPS_PER_UNIT as f32
    }
}

#[cfg(test)]
fn fallback_fit_for_tests(scale: Vec2) -> ProjectionFit {
    ProjectionFit {
        physical_output_size: glam::UVec2::new(640, 480),
        content_origin_physical: glam::IVec2::ZERO,
        content_size_physical: glam::UVec2::new(640, 480),
        logical_to_physical_scale: glam::vec2(scale.x, scale.y),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quantizes_to_one_sixty_fourth_steps() {
        assert_eq!(QuantizedOutputScale::from_actual(1.0).as_f32(), 1.0);
        assert_eq!(QuantizedOutputScale::from_actual(1.02).steps, 65);
        assert_eq!(QuantizedOutputScale::from_actual(0.01).as_f32(), 0.25);
        assert_eq!(QuantizedOutputScale::from_actual(99.0).as_f32(), 4.0);
    }

    #[test]
    fn hysteresis_keeps_current_bin_until_boundary_is_clear() {
        let current = QuantizedOutputScale::from_actual(1.0);
        assert_eq!(
            QuantizedOutputScale::from_actual_with_hysteresis(1.01, current),
            current
        );
        assert_ne!(
            QuantizedOutputScale::from_actual_with_hysteresis(1.04, current),
            current
        );
    }

    #[test]
    fn snaps_final_logical_origin_through_projection_fit() {
        let context = RendererOutputContext::from_projection_fit(fallback_fit_for_tests(
            glam::vec2(2.0, 2.0),
        ));
        let snapped = context.snap_quad_origin([
            glam::vec2(10.4, 20.6),
            glam::vec2(18.4, 20.6),
            glam::vec2(10.4, 28.6),
            glam::vec2(18.4, 28.6),
        ]);
        assert_eq!(snapped[0], glam::vec2(10.0, 20.5));
        assert_eq!(snapped[1] - snapped[0], glam::vec2(8.0, 0.0));
    }
}
