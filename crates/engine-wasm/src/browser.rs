//! DOM and browser utility functions shared by wasm host subsystems.
//!
//! This module owns canvas lookup/creation, frame scheduling helpers, size
//! normalization, the monotonic clock, and JavaScript error conversion. It should not own engine
//! frame sequencing or WebGL/WebAudio state.

use engine_core::UVec2;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::JsCast;
use web_sys::HtmlCanvasElement;

mod listener;
mod output;
pub(crate) use listener::EventListener;

pub(crate) use output::{
    install_canvas_output_listeners, CanvasOutputClampReason, CanvasOutputClampTransition,
    CanvasOutputLimits, CanvasOutputListeners, CanvasOutputSnapshot, CanvasOutputState,
};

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
            set_canvas_presentation_size(&canvas, size)?;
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

pub(crate) fn js_error(context: &str, error: wasm_bindgen::JsValue) -> anyhow::Error {
    anyhow::anyhow!("{context}: {error:?}")
}

/// Monotonic milliseconds from `performance.now()`; `0.0` when unavailable.
/// `std::time::Instant` panics on `wasm32-unknown-unknown`.
pub(crate) fn now_ms() -> f64 {
    web_sys::window()
        .and_then(|window| window.performance())
        .map(|performance| performance.now())
        .unwrap_or(0.0)
}
