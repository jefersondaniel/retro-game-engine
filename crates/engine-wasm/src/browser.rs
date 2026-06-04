//! DOM and browser utility functions shared by wasm host subsystems.
//!
//! This module owns canvas lookup/creation, frame scheduling helpers, size
//! normalization, and JavaScript error conversion. It should not own engine
//! frame sequencing or WebGL/WebAudio state.

use std::cell::RefCell;
use std::rc::Rc;

use engine_core::{PresentationRect, UVec2, Vec2};
use js_sys::Array;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::JsCast;
use web_sys::{Event, EventTarget, HtmlCanvasElement, ResizeObserver};

const DEFAULT_MAX_CANVAS_PIXELS: u32 = 16_777_216;

pub(crate) fn request_animation_frame(callback: &Closure<dyn FnMut(f64)>) -> anyhow::Result<i32> {
    let window = web_sys::window().ok_or_else(|| anyhow::anyhow!("window is unavailable"))?;
    window
        .request_animation_frame(callback.as_ref().unchecked_ref())
        .map_err(|error| js_error("requestAnimationFrame failed", error))
}

pub(crate) fn canvas(title: &str, size: UVec2) -> anyhow::Result<HtmlCanvasElement> {
    let window = web_sys::window().ok_or_else(|| anyhow::anyhow!("window is unavailable"))?;
    let document = window
        .document()
        .ok_or_else(|| anyhow::anyhow!("document is unavailable"))?;

    document.set_title(title);

    let canvas = match document.get_element_by_id("engine-canvas") {
        Some(element) => element
            .dyn_into::<HtmlCanvasElement>()
            .map_err(|_| anyhow::anyhow!("#engine-canvas is not a canvas element"))?,
        None => {
            let canvas = document
                .create_element("canvas")
                .map_err(|error| js_error("failed to create canvas", error))?
                .dyn_into::<HtmlCanvasElement>()
                .map_err(|_| anyhow::anyhow!("created canvas had an unexpected type"))?;
            canvas.set_id("engine-canvas");
            let body = document
                .body()
                .ok_or_else(|| anyhow::anyhow!("document body is unavailable"))?;
            body.append_child(&canvas)
                .map_err(|error| js_error("failed to append canvas", error))?;
            canvas
        }
    };

    canvas.set_width(size.x);
    canvas.set_height(size.y);
    Ok(canvas)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CanvasOutputLimits {
    pub max_side: u32,
    pub max_pixels: u32,
}

impl CanvasOutputLimits {
    pub(crate) fn new(max_side: u32) -> Self {
        Self {
            max_side: max_side.max(1),
            max_pixels: DEFAULT_MAX_CANVAS_PIXELS,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) struct CanvasOutputDiagnostics {
    pub layout_reads: u32,
    pub canvas_size_writes: u32,
    pub backing_store_mutations: u32,
    pub clamped_sizes: u32,
}

#[derive(Debug)]
pub(crate) struct CanvasOutputState {
    desired_presentation_size: UVec2,
    presentation_rect: PresentationRect,
    physical_output_size: UVec2,
    limits: CanvasOutputLimits,
    layout_dirty: bool,
    backing_store_dirty: bool,
    diagnostics: CanvasOutputDiagnostics,
}

impl CanvasOutputState {
    pub(crate) fn new(initial_size: UVec2, limits: CanvasOutputLimits) -> Self {
        Self {
            desired_presentation_size: initial_size,
            presentation_rect: PresentationRect {
                origin_presentation: Vec2::ZERO,
                size_presentation: initial_size.as_vec2(),
            },
            physical_output_size: initial_size,
            limits,
            layout_dirty: true,
            backing_store_dirty: true,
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
            self.diagnostics.canvas_size_writes += 1;
            self.mark_layout_dirty();
        }
        Ok(())
    }

    pub(crate) fn prepare_for_frame(&mut self, canvas: &HtmlCanvasElement) {
        if self.layout_dirty {
            self.refresh_observed_rect(canvas);
            self.update_physical_output_size();
            self.layout_dirty = false;
            self.backing_store_dirty = true;
        }
        if self.backing_store_dirty {
            self.apply_backing_store(canvas);
            self.backing_store_dirty = false;
        }
    }

    pub(crate) fn presentation_rect_for_pointer(
        &mut self,
        canvas: &HtmlCanvasElement,
    ) -> PresentationRect {
        if self.layout_dirty {
            self.refresh_observed_rect(canvas);
            self.update_physical_output_size();
            self.layout_dirty = false;
            self.backing_store_dirty = true;
        }
        self.presentation_rect
    }

    pub(crate) fn physical_output_size(&self) -> UVec2 {
        self.physical_output_size
    }

    #[allow(dead_code)]
    pub(crate) fn diagnostics(&self) -> CanvasOutputDiagnostics {
        self.diagnostics
    }

    fn refresh_observed_rect(&mut self, canvas: &HtmlCanvasElement) {
        self.diagnostics.layout_reads += 1;
        let rect = canvas.get_bounding_client_rect();
        let width = finite_positive_or(
            canvas.client_width() as f32,
            self.desired_presentation_size.x as f32,
        );
        let height = finite_positive_or(
            canvas.client_height() as f32,
            self.desired_presentation_size.y as f32,
        );
        self.presentation_rect = PresentationRect {
            origin_presentation: engine_core::vec2(rect.left() as f32, rect.top() as f32),
            size_presentation: engine_core::vec2(width, height),
        };
    }

    fn update_physical_output_size(&mut self) {
        let observed_size = UVec2::new(
            self.presentation_rect.size_presentation.x.round().max(1.0) as u32,
            self.presentation_rect.size_presentation.y.round().max(1.0) as u32,
        );
        let clamped = clamp_canvas_size(observed_size, self.limits);
        if clamped != observed_size {
            self.diagnostics.clamped_sizes += 1;
        }
        self.physical_output_size = clamped;
    }

    fn apply_backing_store(&mut self, canvas: &HtmlCanvasElement) {
        let clamped = self.physical_output_size;
        if canvas.width() != clamped.x {
            canvas.set_width(clamped.x);
            self.diagnostics.backing_store_mutations += 1;
        }
        if canvas.height() != clamped.y {
            canvas.set_height(clamped.y);
            self.diagnostics.backing_store_mutations += 1;
        }
    }
}

pub(crate) struct CanvasOutputListeners {
    _window_resize: Closure<dyn FnMut(Event)>,
    _resize_observer: Option<ResizeObserver>,
    _resize_observer_callback: Option<Closure<dyn FnMut(Array, ResizeObserver)>>,
}

pub(crate) fn install_canvas_output_listeners(
    canvas: &HtmlCanvasElement,
    output_state: Rc<RefCell<CanvasOutputState>>,
) -> anyhow::Result<CanvasOutputListeners> {
    let window = web_sys::window().ok_or_else(|| anyhow::anyhow!("window is unavailable"))?;
    let target: EventTarget = window.unchecked_into();
    let window_resize = Closure::wrap(Box::new({
        let output_state = Rc::clone(&output_state);
        move |_event: Event| {
            output_state.borrow_mut().mark_layout_dirty();
        }
    }) as Box<dyn FnMut(Event)>);
    target
        .add_event_listener_with_callback("resize", window_resize.as_ref().unchecked_ref())
        .map_err(|error| js_error("failed to register canvas resize listener", error))?;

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

pub(crate) fn set_document_title(title: &str) -> anyhow::Result<()> {
    let document = web_sys::window()
        .and_then(|window| window.document())
        .ok_or_else(|| anyhow::anyhow!("document is unavailable"))?;
    document.set_title(title);
    Ok(())
}

pub(crate) fn set_canvas_presentation_size(
    canvas: &HtmlCanvasElement,
    size: UVec2,
) -> anyhow::Result<()> {
    let style = canvas.style();
    style
        .set_property("width", &format!("{}px", size.x))
        .map_err(|error| js_error("failed to set canvas CSS width", error))?;
    style
        .set_property("height", &format!("{}px", size.y))
        .map_err(|error| js_error("failed to set canvas CSS height", error))?;
    Ok(())
}

pub(crate) fn normalize_size(size: UVec2) -> UVec2 {
    match (size.x, size.y) {
        (0, 0) => UVec2::new(640, 480),
        (0, height) => UVec2::new(640, height),
        (width, 0) => UVec2::new(width, 480),
        _ => size,
    }
}

fn finite_positive_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        fallback.max(1.0)
    }
}

fn clamp_canvas_size(size: UVec2, limits: CanvasOutputLimits) -> UVec2 {
    let mut width = size.x.clamp(1, limits.max_side);
    let mut height = size.y.clamp(1, limits.max_side);
    let max_pixels = limits.max_pixels.max(1);
    if width.saturating_mul(height) > max_pixels {
        let scale = (max_pixels as f64 / (width as f64 * height as f64)).sqrt();
        width = ((width as f64 * scale).floor() as u32).max(1);
        height = ((height as f64 * scale).floor() as u32).max(1);
    }
    UVec2::new(width, height)
}

pub(crate) fn js_error(context: &str, error: wasm_bindgen::JsValue) -> anyhow::Error {
    anyhow::anyhow!("{context}: {error:?}")
}
