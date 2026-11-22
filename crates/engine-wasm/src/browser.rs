//! DOM and browser utility functions shared by wasm host subsystems.
//!
//! This module owns canvas lookup/creation, frame scheduling helpers, size
//! normalization, the monotonic clock, and JavaScript error conversion. It should not own engine
//! frame sequencing or WebGL/WebAudio state.

use engine_core::UVec2;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::JsCast;
use web_sys::HtmlCanvasElement;

mod fullscreen;
mod gesture;
mod listener;
mod output;
mod output_cap;
mod page;
mod television;
mod wake_lock;
pub(crate) use fullscreen::CanvasFullscreen;
pub(crate) use gesture::{Activation, UserGestures, Waits, WeakUserGestures};
pub(crate) use listener::EventListener;
pub(crate) use page::{now_ms, with_navigator, with_window};
pub(crate) use wake_lock::ScreenWakeLock;

pub(crate) use output::{
    install_canvas_output_listeners, CanvasOutputClampReason, CanvasOutputClampTransition,
    CanvasOutputLimits, CanvasOutputListeners, CanvasOutputSnapshot, CanvasOutputState,
};
pub(crate) use output_cap::{CanvasImageRendering, LogicalOutputCap};

pub(crate) fn request_animation_frame(callback: &Closure<dyn FnMut(f64)>) -> anyhow::Result<i32> {
    with_window(|window| window.request_animation_frame(callback.as_ref().unchecked_ref()))
        .ok_or_else(|| anyhow::anyhow!("window is unavailable"))?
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

/// Give the canvas the CSS `image-rendering` the compositor scales its
/// backing store with, or remove the engine's so the page's own applies.
pub(crate) fn set_canvas_image_rendering(
    canvas: &HtmlCanvasElement,
    rendering: CanvasImageRendering,
) -> anyhow::Result<()> {
    let style = canvas.style();
    match rendering.css_value() {
        Some(value) => style
            .set_property("image-rendering", value)
            .map_err(|error| js_error("failed to set the canvas's image-rendering", error)),
        None => style
            .remove_property("image-rendering")
            .map(drop)
            .map_err(|error| js_error("failed to remove the canvas's image-rendering", error)),
    }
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

/// Frame time for the game: page-clock time since `started_ms` (the same
/// clock as `requestAnimationFrame` and `performance.now()`) and `Date.now()`.
/// The wall clock is read each frame rather than derived from the page clock
/// and an origin: those miss a clock set after load and time the page clock
/// does not count, such as a suspended system (ADR 0085).
pub(crate) fn frame_time(now_ms: f64, started_ms: f64) -> engine_core::FrameTime {
    let seconds = |ms: f64| std::time::Duration::from_secs_f64((ms / 1000.0).max(0.0));
    engine_core::FrameTime::new_for_host(
        seconds(now_ms - started_ms),
        seconds(js_sys::Date::now()),
        engine_core::FramePacing::Variable,
    )
}

/// True while the page is visible and its document has focus. The frame
/// loop asks it through `lifecycle::PageFocus`, only when it may have changed.
pub(crate) fn page_focused() -> bool {
    web_sys::window()
        .and_then(|window| window.document())
        .map(|document| !document.hidden() && document.has_focus().unwrap_or(true))
        .unwrap_or(true)
}
