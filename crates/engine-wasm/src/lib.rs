use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use engine_core::host::{GameAdapter, HostAdapter};
use engine_core::{
    Assets, Audio, FrameContext, Game, HostEffect, Renderer, RendererConfig, SampledInputs,
    ViewportConfig,
};
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::JsCast;
use web_sys::{HtmlCanvasElement, WebGl2RenderingContext, WebGlRenderingContext};

pub use wasm_bindgen as __wasm_bindgen;

#[macro_export]
macro_rules! export_start {
    ($game:ty) => {
        #[allow(unused_imports)]
        use $crate::__wasm_bindgen as wasm_bindgen;

        #[wasm_bindgen::prelude::wasm_bindgen(start)]
        pub fn __engine_start() {
            if let Err(error) = $crate::run::<$game>() {
                $crate::log_error(&format!("engine wasm startup failed: {error:#}"));
                panic!("engine wasm startup failed: {error:#}");
            }
        }
    };
}

pub fn run<G: Game>() -> anyhow::Result<()> {
    let config = G::config();
    let size = normalize_size(config.internal_resolution);
    let canvas = canvas(config.title, size)?;
    let gl = BrowserGl::new(&canvas)?;

    let mut assets = Assets::new();
    for loader in G::loaders() {
        assets.register_boxed(loader);
    }
    let mut renderer = Renderer::new(RendererConfig {
        viewport: ViewportConfig { size },
        ..RendererConfig::default()
    })?;
    let mut audio = Audio::new(config.audio)?;
    let input = SampledInputs::default();
    let mut host_effects = Vec::new();

    let mut first_ctx = FrameContext {
        frame: 0,
        dt: Duration::ZERO,
        input: &input,
        assets: &mut assets,
        renderer: &mut renderer,
        audio: &mut audio,
        host_effects: &mut host_effects,
    };
    let adapter = GameAdapter::<G>::new(&mut first_ctx)?;

    let runtime = Rc::new(RefCell::new(WasmRuntime {
        adapter,
        assets,
        renderer,
        audio,
        input,
        host_effects,
        gl,
        frame: 0,
        last_timestamp_ms: None,
        stopped: false,
    }));

    start_animation_loop(runtime)?;
    Ok(())
}

pub fn log_error(message: &str) {
    web_sys::console::error_1(&message.into());
}

struct WasmRuntime<G: Game> {
    adapter: GameAdapter<G>,
    assets: Assets,
    renderer: Renderer,
    audio: Audio,
    input: SampledInputs,
    host_effects: Vec<HostEffect>,
    gl: BrowserGl,
    frame: u64,
    last_timestamp_ms: Option<f64>,
    stopped: bool,
}

impl<G: Game> WasmRuntime<G> {
    fn tick(&mut self, timestamp_ms: f64) -> anyhow::Result<()> {
        if self.stopped {
            return Ok(());
        }

        let dt = self
            .last_timestamp_ms
            .map(|last| Duration::from_secs_f64(((timestamp_ms - last) / 1000.0).max(0.0)))
            .unwrap_or(Duration::ZERO);
        self.last_timestamp_ms = Some(timestamp_ms);
        self.host_effects.clear();

        self.assets.prepare()?;
        self.renderer.prepare()?;
        self.audio.prepare()?;

        let mut ctx = FrameContext {
            frame: self.frame,
            dt,
            input: &self.input,
            assets: &mut self.assets,
            renderer: &mut self.renderer,
            audio: &mut self.audio,
            host_effects: &mut self.host_effects,
        };
        self.adapter.frame(&mut ctx)?;
        drop(ctx);

        self.gl.clear(self.renderer.clear_color());

        if self
            .host_effects
            .iter()
            .any(|effect| matches!(effect, HostEffect::RequestQuit))
        {
            self.stopped = true;
        }
        self.frame += 1;
        Ok(())
    }
}

enum BrowserGl {
    WebGl2(WebGl2RenderingContext),
    WebGl1(WebGlRenderingContext),
}

impl BrowserGl {
    fn new(canvas: &HtmlCanvasElement) -> anyhow::Result<Self> {
        if let Some(context) = canvas
            .get_context("webgl2")
            .map_err(|error| js_error("failed to request WebGL 2 context", error))?
        {
            return Ok(Self::WebGl2(
                context
                    .dyn_into::<WebGl2RenderingContext>()
                    .map_err(|_| anyhow::anyhow!("WebGL 2 context had an unexpected type"))?,
            ));
        }

        let context = canvas
            .get_context("webgl")
            .map_err(|error| js_error("failed to request WebGL context", error))?
            .ok_or_else(|| anyhow::anyhow!("browser did not provide WebGL 2 or WebGL context"))?;
        Ok(Self::WebGl1(
            context
                .dyn_into::<WebGlRenderingContext>()
                .map_err(|_| anyhow::anyhow!("WebGL context had an unexpected type"))?,
        ))
    }

    fn clear(&self, color: engine_core::Color) {
        match self {
            Self::WebGl2(gl) => {
                gl.viewport(0, 0, gl.drawing_buffer_width(), gl.drawing_buffer_height());
                gl.clear_color(color.r, color.g, color.b, color.a);
                gl.clear(WebGl2RenderingContext::COLOR_BUFFER_BIT);
            }
            Self::WebGl1(gl) => {
                gl.viewport(0, 0, gl.drawing_buffer_width(), gl.drawing_buffer_height());
                gl.clear_color(color.r, color.g, color.b, color.a);
                gl.clear(WebGlRenderingContext::COLOR_BUFFER_BIT);
            }
        }
    }
}

fn start_animation_loop<G: Game>(runtime: Rc<RefCell<WasmRuntime<G>>>) -> anyhow::Result<()> {
    let callback_cell: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::new(RefCell::new(None));
    let callback_cell_for_closure = Rc::clone(&callback_cell);

    *callback_cell.borrow_mut() = Some(Closure::wrap(Box::new(move |timestamp_ms: f64| {
        let should_continue = {
            let mut runtime = runtime.borrow_mut();
            match runtime.tick(timestamp_ms) {
                Ok(()) => !runtime.stopped,
                Err(error) => {
                    log_error(&format!("engine wasm frame failed: {error:#}"));
                    runtime.stopped = true;
                    false
                }
            }
        };

        if should_continue {
            if let Some(callback) = callback_cell_for_closure.borrow().as_ref() {
                if let Err(error) = request_animation_frame(callback) {
                    log_error(&format!("requestAnimationFrame failed: {error:#}"));
                }
            }
        }
    }) as Box<dyn FnMut(f64)>));

    {
        let callback_ref = callback_cell.borrow();
        let callback = callback_ref
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("animation callback was not installed"))?;
        request_animation_frame(callback)?;
    }

    // The browser owns the frame loop after `run` returns. Keep the closure alive.
    let _ = Rc::into_raw(callback_cell);
    Ok(())
}

fn request_animation_frame(callback: &Closure<dyn FnMut(f64)>) -> anyhow::Result<i32> {
    let window = web_sys::window().ok_or_else(|| anyhow::anyhow!("window is unavailable"))?;
    window
        .request_animation_frame(callback.as_ref().unchecked_ref())
        .map_err(|error| js_error("requestAnimationFrame failed", error))
}

fn canvas(title: &str, size: (u32, u32)) -> anyhow::Result<HtmlCanvasElement> {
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

    canvas.set_width(size.0);
    canvas.set_height(size.1);
    Ok(canvas)
}

fn normalize_size(size: (u32, u32)) -> (u32, u32) {
    match size {
        (0, 0) => (640, 480),
        (0, height) => (640, height),
        (width, 0) => (width, 480),
        size => size,
    }
}

fn js_error(context: &str, error: wasm_bindgen::JsValue) -> anyhow::Error {
    anyhow::anyhow!("{context}: {error:?}")
}
