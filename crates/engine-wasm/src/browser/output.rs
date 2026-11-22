//! Wasm canvas output sizing and backing-store policy.
//!
//! This module keeps browser presentation units, private DPR observation, WebGL
//! output limits, and physical backing-store mutation in one place. Game-facing
//! logical viewport APIs stay in `engine-core`; this file only computes the
//! host-runner snapshot consumed by wasm rendering and input projection.

use std::cell::RefCell;
use std::rc::Rc;

use engine_core::{PresentationRect, UVec2, Vec2};
use js_sys::Array;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::JsCast;
use web_sys::{Event, EventTarget, HtmlCanvasElement, ResizeObserver};

use super::output_cap::LogicalOutputCap;
use super::set_canvas_presentation_size;

pub(crate) const DEFAULT_MAX_CANVAS_PIXELS: u32 = 16_777_216;
const CLAMP_TRANSITION_COOLDOWN_FRAMES: u8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CanvasOutputLimits {
    pub max_size: UVec2,
    pub max_pixels: u32,
}

impl CanvasOutputLimits {
    pub(crate) fn with_max_size(max_size: UVec2) -> Self {
        Self {
            max_size: max_size.max(UVec2::ONE),
            max_pixels: DEFAULT_MAX_CANVAS_PIXELS,
        }
    }

    #[cfg(test)]
    fn with_pixel_budget(mut self, max_pixels: u32) -> Self {
        self.max_pixels = max_pixels.max(1);
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CanvasOutputSnapshot {
    pub presentation_rect: PresentationRect,
    pub physical_output_size: UVec2,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) struct CanvasOutputDiagnostics {
    pub layout_reads: u32,
    pub dpr_reads: u32,
    pub presentation_size_writes: u32,
    pub backing_store_dimension_writes: u32,
    pub backing_store_mutations: u32,
    pub dpr_changes: u32,
    pub backing_store_changes: u32,
    pub clamped_sizes: u32,
    pub clamp_transition_logs: u32,
    pub clamp_transition_suppressed: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CanvasOutputClampReason {
    SideLimit,
    PixelBudget,
    SideLimitAndPixelBudget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CanvasOutputClampTransition {
    pub previous: Option<CanvasOutputClampReason>,
    pub current: Option<CanvasOutputClampReason>,
    pub suppressed_transitions: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CanvasOutputUpdate {
    pub snapshot: CanvasOutputSnapshot,
    pub backing_store_changed: bool,
    pub dpr_changed: bool,
    /// The canvas's size on the page changed (not only its position) since
    /// the last frame; set by `prepare_for_frame` only.
    pub presentation_size_changed: bool,
    pub clamp_transition: Option<CanvasOutputClampTransition>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct CanvasOutputMetrics {
    presentation_rect: PresentationRect,
    observed_dpr: f64,
}

#[derive(Debug)]
pub(crate) struct CanvasOutputState {
    desired_presentation_size: UVec2,
    presentation_rect: PresentationRect,
    observed_dpr: f64,
    requested_physical_output_size: UVec2,
    physical_output_size: UVec2,
    limits: CanvasOutputLimits,
    /// The logical viewport the store is capped for, while the frame is made
    /// at the logical size (`output_cap.rs`).
    logical_cap: Option<LogicalOutputCap>,
    current_clamp_reason: Option<CanvasOutputClampReason>,
    reported_clamp_reason: Option<CanvasOutputClampReason>,
    clamp_transition_cooldown: u8,
    suppressed_clamp_transitions: u32,
    layout_dirty: bool,
    backing_store_dirty: bool,
    /// The presentation size changed since the last frame took it: pointer
    /// events observe the layout too, so it is kept until a frame does.
    presentation_size_changed: bool,
    diagnostics: CanvasOutputDiagnostics,
}

impl CanvasOutputState {
    pub(crate) fn new(initial_size: UVec2, limits: CanvasOutputLimits) -> Self {
        let presentation_rect = PresentationRect {
            origin_presentation: Vec2::ZERO,
            size_presentation: initial_size.as_vec2(),
        };
        let requested_physical_output_size = desired_physical_size(presentation_rect, 1.0);
        let clamp = clamp_physical_size(requested_physical_output_size, limits);
        Self {
            desired_presentation_size: initial_size,
            presentation_rect,
            observed_dpr: 1.0,
            requested_physical_output_size,
            physical_output_size: clamp.size,
            limits,
            logical_cap: None,
            current_clamp_reason: clamp.reason,
            reported_clamp_reason: None,
            clamp_transition_cooldown: 0,
            suppressed_clamp_transitions: 0,
            layout_dirty: true,
            backing_store_dirty: true,
            presentation_size_changed: false,
            diagnostics: CanvasOutputDiagnostics::default(),
        }
    }

    pub(crate) fn mark_layout_dirty(&mut self) {
        self.layout_dirty = true;
    }

    pub(crate) fn request_presentation_size(
        &mut self,
        canvas: &HtmlCanvasElement,
        size: UVec2,
    ) -> anyhow::Result<()> {
        if size != self.desired_presentation_size {
            set_canvas_presentation_size(canvas, size)?;
            self.desired_presentation_size = size;
            self.diagnostics.presentation_size_writes += 1;
            self.mark_layout_dirty();
        }
        Ok(())
    }

    pub(crate) fn set_limits(&mut self, limits: CanvasOutputLimits) {
        if limits == self.limits {
            return;
        }
        self.limits = limits;
        self.update_physical_output_size();
    }

    /// Cap the store for `cap`'s logical viewport, or stop capping it.
    pub(crate) fn set_logical_cap(&mut self, cap: Option<LogicalOutputCap>) {
        if cap == self.logical_cap {
            return;
        }
        self.logical_cap = cap;
        self.update_physical_output_size();
    }

    pub(crate) fn prepare_for_frame(&mut self, canvas: &HtmlCanvasElement) -> CanvasOutputUpdate {
        if self.clamp_transition_cooldown > 0 {
            self.clamp_transition_cooldown -= 1;
        }

        let presentation_rect = if self.layout_dirty {
            let presentation_rect = self.observe_presentation_rect(canvas);
            self.layout_dirty = false;
            presentation_rect
        } else {
            self.presentation_rect
        };

        let browser_dpr = observed_browser_dpr();
        self.diagnostics.dpr_reads += 1;
        let mut update = self.prepare_observed_output(CanvasOutputMetrics {
            presentation_rect,
            observed_dpr: browser_dpr,
        });
        if self.backing_store_dirty || update.backing_store_changed {
            self.apply_backing_store(canvas);
            self.backing_store_dirty = false;
        }
        update.clamp_transition = self.take_clamp_transition();
        update.presentation_size_changed = self.take_presentation_size_changed();
        update
    }

    /// Resize the store now if its size changed since `prepare_for_frame`
    /// (a cap set after the game's frame), giving the new snapshot.
    pub(crate) fn apply_changed_backing_store(
        &mut self,
        canvas: &HtmlCanvasElement,
    ) -> Option<CanvasOutputSnapshot> {
        if !self.backing_store_dirty {
            return None;
        }
        self.apply_backing_store(canvas);
        self.backing_store_dirty = false;
        self.diagnostics.backing_store_changes += 1;
        Some(self.snapshot())
    }

    pub(crate) fn snapshot_for_pointer(
        &mut self,
        canvas: &HtmlCanvasElement,
    ) -> CanvasOutputSnapshot {
        if self.layout_dirty {
            let presentation_rect = self.observe_presentation_rect(canvas);
            self.layout_dirty = false;
            self.prepare_observed_output(CanvasOutputMetrics {
                presentation_rect,
                observed_dpr: self.observed_dpr,
            });
        }
        self.snapshot()
    }

    pub(crate) fn snapshot(&self) -> CanvasOutputSnapshot {
        CanvasOutputSnapshot {
            presentation_rect: self.presentation_rect,
            physical_output_size: self.physical_output_size,
        }
    }

    #[allow(dead_code)]
    pub(crate) fn requested_physical_output_size(&self) -> UVec2 {
        self.requested_physical_output_size
    }

    #[allow(dead_code)]
    pub(crate) fn observed_dpr(&self) -> f64 {
        self.observed_dpr
    }

    #[allow(dead_code)]
    pub(crate) fn diagnostics(&self) -> CanvasOutputDiagnostics {
        self.diagnostics
    }

    fn prepare_observed_output(&mut self, metrics: CanvasOutputMetrics) -> CanvasOutputUpdate {
        let previous_backing_store = self.physical_output_size;
        let rect_changed = metrics.presentation_rect != self.presentation_rect;
        self.presentation_size_changed |=
            metrics.presentation_rect.size_presentation != self.presentation_rect.size_presentation;
        if rect_changed {
            self.presentation_rect = metrics.presentation_rect;
        }

        let observed_dpr = normalize_dpr(metrics.observed_dpr);
        let dpr_changed = observed_dpr != self.observed_dpr;
        if dpr_changed {
            self.observed_dpr = observed_dpr;
            self.diagnostics.dpr_changes += 1;
        }

        if rect_changed || dpr_changed || self.backing_store_dirty {
            self.update_physical_output_size();
        }

        let backing_store_changed = previous_backing_store != self.physical_output_size;
        if backing_store_changed {
            self.diagnostics.backing_store_changes += 1;
        }

        CanvasOutputUpdate {
            snapshot: self.snapshot(),
            backing_store_changed,
            dpr_changed,
            presentation_size_changed: false,
            clamp_transition: None,
        }
    }

    fn observe_presentation_rect(&mut self, canvas: &HtmlCanvasElement) -> PresentationRect {
        self.diagnostics.layout_reads += 1;
        let rect = canvas.get_bounding_client_rect();
        let width = finite_positive_or_else(
            rect.width() as f32,
            || canvas.client_width() as f32,
            self.desired_presentation_size.x as f32,
        );
        let height = finite_positive_or_else(
            rect.height() as f32,
            || canvas.client_height() as f32,
            self.desired_presentation_size.y as f32,
        );
        PresentationRect {
            origin_presentation: engine_core::vec2(rect.left() as f32, rect.top() as f32),
            size_presentation: engine_core::vec2(width, height),
        }
    }

    fn update_physical_output_size(&mut self) {
        self.requested_physical_output_size =
            desired_physical_size(self.presentation_rect, self.observed_dpr);
        let capped = match self.logical_cap {
            Some(cap) => cap.limit(self.requested_physical_output_size),
            None => self.requested_physical_output_size,
        };
        let clamp = clamp_physical_size(capped, self.limits);
        if clamp.reason.is_some() {
            self.diagnostics.clamped_sizes += 1;
        }
        if clamp.size != self.physical_output_size {
            self.backing_store_dirty = true;
        }
        self.physical_output_size = clamp.size;
        self.current_clamp_reason = clamp.reason;
    }

    fn apply_backing_store(&mut self, canvas: &HtmlCanvasElement) {
        let clamped = self.physical_output_size;
        let mut changed = false;
        if canvas.width() != clamped.x {
            canvas.set_width(clamped.x);
            self.diagnostics.backing_store_dimension_writes += 1;
            changed = true;
        }
        if canvas.height() != clamped.y {
            canvas.set_height(clamped.y);
            self.diagnostics.backing_store_dimension_writes += 1;
            changed = true;
        }
        if changed {
            self.diagnostics.backing_store_mutations += 1;
        }
    }

    fn take_presentation_size_changed(&mut self) -> bool {
        std::mem::take(&mut self.presentation_size_changed)
    }

    fn take_clamp_transition(&mut self) -> Option<CanvasOutputClampTransition> {
        if self.current_clamp_reason == self.reported_clamp_reason {
            return None;
        }

        if self.clamp_transition_cooldown > 0 {
            self.suppressed_clamp_transitions += 1;
            self.diagnostics.clamp_transition_suppressed += 1;
            return None;
        }
        let transition = CanvasOutputClampTransition {
            previous: self.reported_clamp_reason,
            current: self.current_clamp_reason,
            suppressed_transitions: self.suppressed_clamp_transitions,
        };
        self.reported_clamp_reason = self.current_clamp_reason;
        self.clamp_transition_cooldown = CLAMP_TRANSITION_COOLDOWN_FRAMES;
        self.suppressed_clamp_transitions = 0;
        self.diagnostics.clamp_transition_logs += 1;
        Some(transition)
    }
}

pub(crate) struct CanvasOutputListeners {
    _window_resize: super::EventListener,
    _resize_observer: Option<ResizeObserver>,
    _resize_observer_callback: Option<Closure<dyn FnMut(Array, ResizeObserver)>>,
}

impl Drop for CanvasOutputListeners {
    fn drop(&mut self) {
        if let Some(observer) = &self._resize_observer {
            observer.disconnect();
        }
    }
}

pub(crate) fn install_canvas_output_listeners(
    canvas: &HtmlCanvasElement,
    output_state: Rc<RefCell<CanvasOutputState>>,
) -> anyhow::Result<CanvasOutputListeners> {
    let window = web_sys::window().ok_or_else(|| anyhow::anyhow!("window is unavailable"))?;
    let target: EventTarget = window.unchecked_into();
    let window_resize = super::EventListener::new(&target, "resize", {
        let output_state = Rc::clone(&output_state);
        move |_event: Event| {
            output_state.borrow_mut().mark_layout_dirty();
        }
    })?;

    let resize_observer_callback =
        Closure::wrap(Box::new(move |_entries: Array, _observer: ResizeObserver| {
            output_state.borrow_mut().mark_layout_dirty();
        }) as Box<dyn FnMut(Array, ResizeObserver)>);
    let resize_observer =
        match ResizeObserver::new(resize_observer_callback.as_ref().unchecked_ref()) {
            Ok(observer) => {
                observer.observe(canvas);
                Some(observer)
            }
            Err(error) => {
                web_sys::console::warn_1(
                    &format!(
                        "ResizeObserver unavailable; falling back to window resize: {error:?}"
                    )
                    .into(),
                );
                None
            }
        };

    Ok(CanvasOutputListeners {
        _window_resize: window_resize,
        _resize_observer: resize_observer,
        _resize_observer_callback: Some(resize_observer_callback),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ClampResult {
    size: UVec2,
    reason: Option<CanvasOutputClampReason>,
}

/// Read every frame, through the kept window: nothing tells a page every
/// change of the ratio (a `resolution` media query fires for one value only,
/// and a page may redefine the property itself), and the store follows it
/// (ADR 0084).
fn observed_browser_dpr() -> f64 {
    super::with_window(|window| normalize_dpr(window.device_pixel_ratio())).unwrap_or(1.0)
}

fn normalize_dpr(value: f64) -> f64 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        1.0
    }
}

fn desired_physical_size(presentation_rect: PresentationRect, observed_dpr: f64) -> UVec2 {
    let dpr = normalize_dpr(observed_dpr);
    UVec2::new(
        rounded_physical_axis(presentation_rect.size_presentation.x as f64 * dpr),
        rounded_physical_axis(presentation_rect.size_presentation.y as f64 * dpr),
    )
}

fn rounded_physical_axis(value: f64) -> u32 {
    if value.is_nan() || value <= 0.0 {
        return 1;
    }
    if value.is_infinite() {
        return u32::MAX;
    }
    value.round().clamp(1.0, u32::MAX as f64) as u32
}

fn clamp_physical_size(size: UVec2, limits: CanvasOutputLimits) -> ClampResult {
    let desired = size.max(UVec2::ONE);
    let max_size = limits.max_size.max(UVec2::ONE);
    let max_pixels = limits.max_pixels.max(1) as u64;
    let desired_pixels = desired.x as u64 * desired.y as u64;

    let side_scale = (max_size.x as f64 / desired.x as f64)
        .min(max_size.y as f64 / desired.y as f64)
        .min(1.0);
    let pixel_scale = if desired_pixels > max_pixels {
        (max_pixels as f64 / desired_pixels as f64).sqrt()
    } else {
        1.0
    };
    let scale = side_scale.min(pixel_scale).min(1.0);
    let mut clamped = if scale < 1.0 {
        UVec2::new(
            ((desired.x as f64 * scale).floor() as u32).max(1),
            ((desired.y as f64 * scale).floor() as u32).max(1),
        )
    } else {
        desired
    };
    clamped = clamped.min(max_size).max(UVec2::ONE);
    clamped = enforce_pixel_budget(clamped, max_pixels);

    let side_limited = clamped.x < desired.x && desired.x > max_size.x
        || clamped.y < desired.y && desired.y > max_size.y;
    let pixel_limited =
        (clamped.x as u64 * clamped.y as u64) < desired_pixels && desired_pixels > max_pixels;
    let reason = match (side_limited, pixel_limited) {
        (false, false) => None,
        (true, false) => Some(CanvasOutputClampReason::SideLimit),
        (false, true) => Some(CanvasOutputClampReason::PixelBudget),
        (true, true) => Some(CanvasOutputClampReason::SideLimitAndPixelBudget),
    };

    ClampResult {
        size: clamped,
        reason,
    }
}

fn enforce_pixel_budget(mut size: UVec2, max_pixels: u64) -> UVec2 {
    for _ in 0..4 {
        if size.x as u64 * size.y as u64 <= max_pixels {
            return size;
        }
        if size.x >= size.y && size.x > 1 {
            size.x -= 1;
        } else if size.y > 1 {
            size.y -= 1;
        } else {
            return UVec2::ONE;
        }
    }

    if size.x as u64 * size.y as u64 <= max_pixels {
        return size;
    }

    let scale = (max_pixels as f64 / (size.x as f64 * size.y as f64)).sqrt();
    size = UVec2::new(
        ((size.x as f64 * scale).floor() as u32).max(1),
        ((size.y as f64 * scale).floor() as u32).max(1),
    );
    if size.x as u64 * size.y as u64 <= max_pixels {
        return size;
    }
    clamp_larger_axis_to_budget(size, max_pixels)
}

fn clamp_larger_axis_to_budget(mut size: UVec2, max_pixels: u64) -> UVec2 {
    if size.x >= size.y {
        let max_width = (max_pixels / size.y.max(1) as u64).max(1);
        size.x = size.x.min(max_width.min(u32::MAX as u64) as u32).max(1);
    } else {
        let max_height = (max_pixels / size.x.max(1) as u64).max(1);
        size.y = size.y.min(max_height.min(u32::MAX as u64) as u32).max(1);
    }
    if size.x as u64 * size.y as u64 <= max_pixels {
        return size;
    }
    if size.x >= size.y {
        let max_height = (max_pixels / size.x.max(1) as u64).max(1);
        size.y = size.y.min(max_height.min(u32::MAX as u64) as u32).max(1);
    } else {
        let max_width = (max_pixels / size.y.max(1) as u64).max(1);
        size.x = size.x.min(max_width.min(u32::MAX as u64) as u32).max(1);
    }
    size.max(UVec2::ONE)
}

fn finite_positive_or_else(value: f32, fallback: impl FnOnce() -> f32, default: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        let fallback = fallback();
        if fallback.is_finite() && fallback > 0.0 {
            fallback
        } else {
            default.max(1.0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine_core::{uvec2, vec2};
    use std::cell::Cell;

    fn rect(width: f32, height: f32) -> PresentationRect {
        PresentationRect {
            origin_presentation: Vec2::ZERO,
            size_presentation: vec2(width, height),
        }
    }

    #[test]
    fn a_size_change_seen_by_a_pointer_event_is_kept_for_the_next_frame() {
        let mut state = CanvasOutputState::new(
            uvec2(640, 360),
            CanvasOutputLimits::with_max_size(uvec2(4096, 4096)),
        );
        let observe = |state: &mut CanvasOutputState, presentation_rect| {
            state.prepare_observed_output(CanvasOutputMetrics {
                presentation_rect,
                observed_dpr: 1.0,
            });
        };
        // A pointer event observes the new size first, then the frame does.
        observe(&mut state, rect(800.0, 450.0));
        observe(&mut state, rect(800.0, 450.0));
        assert!(state.take_presentation_size_changed());
        assert!(!state.take_presentation_size_changed());
        // A move alone is not a size change.
        let mut moved = rect(800.0, 450.0);
        moved.origin_presentation = vec2(10.0, 20.0);
        observe(&mut state, moved);
        assert!(!state.take_presentation_size_changed());
    }

    #[test]
    fn a_cap_set_after_the_frame_began_changes_the_store_at_once() {
        use engine_core::{Projection, RenderResolution, ViewportConfig};
        let mut state = CanvasOutputState::new(
            uvec2(1920, 1080),
            CanvasOutputLimits::with_max_size(uvec2(4096, 4096)),
        );
        state.backing_store_dirty = false;
        let viewport = ViewportConfig {
            size: uvec2(1280, 720),
            projection: Projection::Letterbox,
        };
        state.set_logical_cap(LogicalOutputCap::for_frame(
            RenderResolution::LogicalCapped,
            viewport,
        ));
        assert_eq!(state.snapshot().physical_output_size, uvec2(1280, 720));
        assert!(state.backing_store_dirty);
        // Back to `Output`: the store follows the page again.
        state.backing_store_dirty = false;
        state.set_logical_cap(None);
        assert_eq!(state.snapshot().physical_output_size, uvec2(1920, 1080));
        assert!(state.backing_store_dirty);
    }

    #[test]
    fn dpr_normalization_uses_one_for_invalid_values() {
        assert_eq!(normalize_dpr(f64::NAN), 1.0);
        assert_eq!(normalize_dpr(f64::INFINITY), 1.0);
        assert_eq!(normalize_dpr(0.0), 1.0);
        assert_eq!(normalize_dpr(-2.0), 1.0);
        assert_eq!(normalize_dpr(0.75), 0.75);
        assert_eq!(normalize_dpr(2.0), 2.0);
    }

    #[test]
    fn physical_size_uses_fractional_presentation_and_dpr() {
        assert_eq!(
            desired_physical_size(rect(320.0, 240.0), 1.0),
            uvec2(320, 240)
        );
        assert_eq!(
            desired_physical_size(rect(320.0, 240.0), 2.0),
            uvec2(640, 480)
        );
        assert_eq!(
            desired_physical_size(rect(333.4, 111.6), 1.5),
            uvec2(500, 167)
        );
        assert_eq!(
            desired_physical_size(rect(320.0, 240.0), 0.5),
            uvec2(160, 120)
        );
        assert_eq!(desired_physical_size(rect(0.0, f32::NAN), 2.0), uvec2(1, 1));
    }

    #[test]
    fn huge_finite_dpr_saturates_requested_size() {
        assert_eq!(
            desired_physical_size(rect(10_000.0, 10_000.0), f64::MAX),
            uvec2(u32::MAX, u32::MAX)
        );
    }

    #[test]
    fn clamp_preserves_aspect_for_side_limits() {
        let limits = CanvasOutputLimits::with_max_size(uvec2(1000, 500));
        let clamped = clamp_physical_size(uvec2(2000, 1000), limits);
        assert_eq!(clamped.size, uvec2(1000, 500));
        assert_eq!(clamped.reason, Some(CanvasOutputClampReason::SideLimit));
    }

    #[test]
    fn clamp_preserves_aspect_for_pixel_budget() {
        let limits =
            CanvasOutputLimits::with_max_size(uvec2(10_000, 10_000)).with_pixel_budget(1_000_000);
        let clamped = clamp_physical_size(uvec2(2000, 2000), limits);
        assert_eq!(clamped.size, uvec2(1000, 1000));
        assert_eq!(clamped.reason, Some(CanvasOutputClampReason::PixelBudget));
        assert!(clamped.size.x as u64 * clamped.size.y as u64 <= 1_000_000);
    }

    #[test]
    fn final_guard_keeps_product_under_pixel_budget() {
        let limits =
            CanvasOutputLimits::with_max_size(uvec2(10_000, 10_000)).with_pixel_budget(16_777_216);
        let clamped = clamp_physical_size(uvec2(10_000, 10_000), limits);
        assert!(clamped.size.x as u64 * clamped.size.y as u64 <= 16_777_216);
        let ratio = clamped.size.x as f64 / clamped.size.y as f64;
        assert!((ratio - 1.0).abs() < 0.01);
    }

    #[test]
    fn final_guard_handles_extreme_aspect_ratio_under_pixel_budget() {
        let limits = CanvasOutputLimits::with_max_size(uvec2(u32::MAX, u32::MAX))
            .with_pixel_budget(16_777_216);
        let wide = clamp_physical_size(uvec2(u32::MAX, 2), limits);
        assert!(wide.size.x as u64 * wide.size.y as u64 <= 16_777_216);
        let tall = clamp_physical_size(uvec2(2, u32::MAX), limits);
        assert!(tall.size.x as u64 * tall.size.y as u64 <= 16_777_216);
    }

    #[test]
    fn no_clamp_when_within_limits_and_budget() {
        let limits = CanvasOutputLimits::with_max_size(uvec2(4096, 4096));
        let clamped = clamp_physical_size(uvec2(640, 480), limits);
        assert_eq!(clamped.size, uvec2(640, 480));
        assert_eq!(clamped.reason, None);
    }

    #[test]
    fn state_limit_refresh_reclamps_without_layout_dirty() {
        let mut state = CanvasOutputState::new(
            uvec2(800, 600),
            CanvasOutputLimits::with_max_size(uvec2(4096, 4096)),
        );
        state.layout_dirty = false;
        state.backing_store_dirty = false;
        state.set_limits(CanvasOutputLimits::with_max_size(uvec2(400, 400)));
        assert_eq!(state.snapshot().physical_output_size, uvec2(400, 300));
        assert!(state.backing_store_dirty);
        assert!(!state.layout_dirty);
    }

    #[test]
    fn pure_metrics_update_handles_dpr_change_without_layout_dirty() {
        let mut state = CanvasOutputState::new(
            uvec2(320, 240),
            CanvasOutputLimits::with_max_size(uvec2(4096, 4096)),
        );
        state.layout_dirty = false;
        state.backing_store_dirty = false;

        let update = state.prepare_observed_output(CanvasOutputMetrics {
            presentation_rect: rect(320.0, 240.0),
            observed_dpr: 2.0,
        });

        assert!(update.dpr_changed);
        assert!(update.backing_store_changed);
        assert_eq!(update.snapshot.physical_output_size, uvec2(640, 480));
        assert_eq!(state.diagnostics.layout_reads, 0);
        assert_eq!(state.diagnostics.dpr_changes, 1);
        assert_eq!(state.diagnostics.backing_store_changes, 1);

        state.backing_store_dirty = false;
        let idle = state.prepare_observed_output(CanvasOutputMetrics {
            presentation_rect: rect(320.0, 240.0),
            observed_dpr: 2.0,
        });
        assert!(!idle.dpr_changed);
        assert!(!idle.backing_store_changed);
        assert_eq!(state.diagnostics.layout_reads, 0);
    }

    #[test]
    fn presentation_axis_fallback_is_lazy_for_valid_rect_size() {
        let fallback_called = Cell::new(false);
        let value = finite_positive_or_else(
            123.0,
            || {
                fallback_called.set(true);
                456.0
            },
            789.0,
        );
        assert_eq!(value, 123.0);
        assert!(!fallback_called.get());

        let value = finite_positive_or_else(
            0.0,
            || {
                fallback_called.set(true);
                456.0
            },
            789.0,
        );
        assert_eq!(value, 456.0);
        assert!(fallback_called.get());
    }

    #[test]
    fn clamp_transition_logs_only_bucket_changes_and_suppresses_flapping() {
        let mut state = CanvasOutputState::new(
            uvec2(800, 600),
            CanvasOutputLimits::with_max_size(uvec2(4096, 4096)),
        );
        state.layout_dirty = false;
        state.current_clamp_reason = Some(CanvasOutputClampReason::PixelBudget);
        let first = state.take_clamp_transition().unwrap();
        assert_eq!(first.current, Some(CanvasOutputClampReason::PixelBudget));

        state.current_clamp_reason = None;
        assert!(state.take_clamp_transition().is_none());
        state.current_clamp_reason = Some(CanvasOutputClampReason::PixelBudget);
        assert!(state.take_clamp_transition().is_none());
        assert_eq!(state.diagnostics.clamp_transition_suppressed, 1);
    }

    #[test]
    fn clamp_transition_suppressed_state_logs_after_cooldown_if_stable() {
        let mut state = CanvasOutputState::new(
            uvec2(800, 600),
            CanvasOutputLimits::with_max_size(uvec2(4096, 4096)),
        );
        state.layout_dirty = false;
        state.current_clamp_reason = Some(CanvasOutputClampReason::PixelBudget);
        assert!(state.take_clamp_transition().is_some());

        state.current_clamp_reason = None;
        assert!(state.take_clamp_transition().is_none());
        for _ in 0..CLAMP_TRANSITION_COOLDOWN_FRAMES {
            state.clamp_transition_cooldown = state.clamp_transition_cooldown.saturating_sub(1);
        }
        let transition = state.take_clamp_transition().unwrap();
        assert_eq!(
            transition.previous,
            Some(CanvasOutputClampReason::PixelBudget)
        );
        assert_eq!(transition.current, None);
        assert_eq!(transition.suppressed_transitions, 1);
    }
}
