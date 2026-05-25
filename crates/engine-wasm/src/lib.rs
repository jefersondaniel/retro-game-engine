use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::mpsc::TryRecvError;
use std::time::Duration;

use engine_core::host::{GameAdapter, HostAdapter};
use engine_core::{
    decode_load_request, Assets, Audio, CompletedLoad, CompletedLoadTx, FrameContext, Game,
    HostEffect, LoadRequest, LoadRequestRx, RenderSprite, Renderer, RendererConfig, SampledInputs,
    ViewportConfig,
};
use js_sys::{Float32Array, Uint8Array};
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{
    HtmlCanvasElement, Response, WebGlBuffer, WebGlProgram, WebGlRenderingContext, WebGlShader,
    WebGlTexture, WebGlUniformLocation,
};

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
    let load_channels = assets
        .load_channels()
        .ok_or_else(|| anyhow::anyhow!("asset load channels were already taken"))?;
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
        asset_requests: load_channels.requests,
        asset_completions: load_channels.completions,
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
    asset_requests: LoadRequestRx,
    asset_completions: CompletedLoadTx,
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

        self.drain_load_requests();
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

        self.gl.render(&self.renderer)?;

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

    fn drain_load_requests(&mut self) {
        loop {
            match self.asset_requests.try_recv() {
                Ok(request) => spawn_load(request, self.asset_completions.clone()),
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => return,
            }
        }
    }
}

fn spawn_load(request: LoadRequest, completions: CompletedLoadTx) {
    spawn_local(async move {
        let completed = match fetch_asset_bytes(&request.path).await {
            Ok(bytes) => decode_load_request(&request, bytes),
            Err(error) => CompletedLoad::failed(&request, error.to_string()),
        };

        if let Err(error) = completions.send(completed) {
            log_error(&format!("failed to deliver asset load completion: {error}"));
        }
    });
}

async fn fetch_asset_bytes(path: &str) -> anyhow::Result<Vec<u8>> {
    let url = asset_url(path)?;
    let window = web_sys::window().ok_or_else(|| anyhow::anyhow!("window is unavailable"))?;
    let response_value = JsFuture::from(window.fetch_with_str(&url))
        .await
        .map_err(|error| js_error("asset fetch failed", error))?;
    let response = response_value
        .dyn_into::<Response>()
        .map_err(|_| anyhow::anyhow!("asset fetch did not return a Response"))?;

    if !response.ok() {
        anyhow::bail!("asset fetch failed for {url}: HTTP {}", response.status());
    }

    let buffer = JsFuture::from(
        response
            .array_buffer()
            .map_err(|error| js_error("failed to read asset response", error))?,
    )
    .await
    .map_err(|error| js_error("failed to resolve asset response buffer", error))?;
    Ok(Uint8Array::new(&buffer).to_vec())
}

fn asset_url(path: &str) -> anyhow::Result<String> {
    if path.starts_with('/') || path.contains("://") {
        anyhow::bail!("asset paths must be workspace-relative, got {path:?}");
    }
    if path.split('/').any(|segment| segment == "..") {
        anyhow::bail!("asset paths may not contain '..', got {path:?}");
    }
    Ok(format!("/{path}"))
}

struct BrowserGl {
    gl: WebGlRenderingContext,
    program: WebGlProgram,
    vertex_buffer: WebGlBuffer,
    position_location: u32,
    tex_coord_location: u32,
    resolution_uniform: WebGlUniformLocation,
    color_uniform: WebGlUniformLocation,
    textures: HashMap<u64, WebGlTexture>,
}

impl BrowserGl {
    fn new(canvas: &HtmlCanvasElement) -> anyhow::Result<Self> {
        let gl = if let Some(context) = canvas
            .get_context("webgl2")
            .map_err(|error| js_error("failed to request WebGL 2 context", error))?
        {
            context.unchecked_into::<WebGlRenderingContext>()
        } else {
            canvas
                .get_context("webgl")
                .map_err(|error| js_error("failed to request WebGL context", error))?
                .ok_or_else(|| anyhow::anyhow!("browser did not provide WebGL 2 or WebGL context"))?
                .dyn_into::<WebGlRenderingContext>()
                .map_err(|_| anyhow::anyhow!("WebGL context had an unexpected type"))?
        };

        let vertex_shader = compile_shader(
            &gl,
            WebGlRenderingContext::VERTEX_SHADER,
            r#"
            attribute vec2 a_position;
            attribute vec2 a_tex_coord;
            uniform vec2 u_resolution;
            varying vec2 v_tex_coord;

            void main() {
                vec2 zero_to_one = a_position / u_resolution;
                vec2 clip = zero_to_one * 2.0 - 1.0;
                gl_Position = vec4(clip * vec2(1.0, -1.0), 0.0, 1.0);
                v_tex_coord = a_tex_coord;
            }
            "#,
        )?;
        let fragment_shader = compile_shader(
            &gl,
            WebGlRenderingContext::FRAGMENT_SHADER,
            r#"
            precision mediump float;

            uniform sampler2D u_texture;
            uniform vec4 u_color;
            varying vec2 v_tex_coord;

            void main() {
                gl_FragColor = texture2D(u_texture, v_tex_coord) * u_color;
            }
            "#,
        )?;
        let program = link_program(&gl, &vertex_shader, &fragment_shader)?;
        let vertex_buffer = gl
            .create_buffer()
            .ok_or_else(|| anyhow::anyhow!("failed to create sprite vertex buffer"))?;
        let position_location = attrib_location(&gl, &program, "a_position")?;
        let tex_coord_location = attrib_location(&gl, &program, "a_tex_coord")?;
        let resolution_uniform = uniform_location(&gl, &program, "u_resolution")?;
        let color_uniform = uniform_location(&gl, &program, "u_color")?;

        gl.use_program(Some(&program));
        gl.enable(WebGlRenderingContext::BLEND);
        gl.blend_func(
            WebGlRenderingContext::SRC_ALPHA,
            WebGlRenderingContext::ONE_MINUS_SRC_ALPHA,
        );

        Ok(Self {
            gl,
            program,
            vertex_buffer,
            position_location,
            tex_coord_location,
            resolution_uniform,
            color_uniform,
            textures: HashMap::new(),
        })
    }

    fn render(&mut self, renderer: &Renderer) -> anyhow::Result<()> {
        self.clear(renderer.clear_color());
        let sprites = renderer.render_sprites();
        if sprites.is_empty() {
            return Ok(());
        }

        self.gl.use_program(Some(&self.program));
        self.gl.bind_buffer(
            WebGlRenderingContext::ARRAY_BUFFER,
            Some(&self.vertex_buffer),
        );
        self.gl.enable_vertex_attrib_array(self.position_location);
        self.gl.enable_vertex_attrib_array(self.tex_coord_location);
        let stride = 4 * std::mem::size_of::<f32>() as i32;
        self.gl.vertex_attrib_pointer_with_i32(
            self.position_location,
            2,
            WebGlRenderingContext::FLOAT,
            false,
            stride,
            0,
        );
        self.gl.vertex_attrib_pointer_with_i32(
            self.tex_coord_location,
            2,
            WebGlRenderingContext::FLOAT,
            false,
            stride,
            2 * std::mem::size_of::<f32>() as i32,
        );
        self.gl.uniform2f(
            Some(&self.resolution_uniform),
            self.gl.drawing_buffer_width() as f32,
            self.gl.drawing_buffer_height() as f32,
        );

        for sprite in &sprites {
            self.draw_sprite(sprite)?;
        }
        Ok(())
    }

    fn clear(&self, color: engine_core::Color) {
        self.gl.viewport(
            0,
            0,
            self.gl.drawing_buffer_width(),
            self.gl.drawing_buffer_height(),
        );
        self.gl.clear_color(color.r, color.g, color.b, color.a);
        self.gl.clear(WebGlRenderingContext::COLOR_BUFFER_BIT);
    }

    fn draw_sprite(&mut self, sprite: &RenderSprite) -> anyhow::Result<()> {
        let texture = self.ensure_texture(sprite)?;
        let (width, height) = sprite.image_data.dimensions();
        let x = sprite.position.0;
        let y = sprite.position.1;
        let w = width as f32 * sprite.scale;
        let h = height as f32 * sprite.scale;
        let vertices: [f32; 24] = [
            x,
            y,
            0.0,
            0.0,
            x + w,
            y,
            1.0,
            0.0,
            x,
            y + h,
            0.0,
            1.0,
            x,
            y + h,
            0.0,
            1.0,
            x + w,
            y,
            1.0,
            0.0,
            x + w,
            y + h,
            1.0,
            1.0,
        ];

        self.gl
            .bind_texture(WebGlRenderingContext::TEXTURE_2D, Some(&texture));
        self.gl.uniform4f(
            Some(&self.color_uniform),
            sprite.color_mod.r,
            sprite.color_mod.g,
            sprite.color_mod.b,
            sprite.color_mod.a,
        );

        let vertex_array = unsafe { Float32Array::view(&vertices) };
        self.gl.buffer_data_with_array_buffer_view(
            WebGlRenderingContext::ARRAY_BUFFER,
            &vertex_array,
            WebGlRenderingContext::STREAM_DRAW,
        );
        self.gl.draw_arrays(WebGlRenderingContext::TRIANGLES, 0, 6);
        Ok(())
    }

    fn ensure_texture(&mut self, sprite: &RenderSprite) -> anyhow::Result<WebGlTexture> {
        let id = sprite.image.id();
        if !self.textures.contains_key(&id) {
            let texture = self
                .gl
                .create_texture()
                .ok_or_else(|| anyhow::anyhow!("failed to create WebGL texture"))?;
            let (width, height) = sprite.image_data.dimensions();
            self.gl
                .bind_texture(WebGlRenderingContext::TEXTURE_2D, Some(&texture));
            self.gl
                .pixel_storei(WebGlRenderingContext::UNPACK_ALIGNMENT, 1);
            self.gl.tex_parameteri(
                WebGlRenderingContext::TEXTURE_2D,
                WebGlRenderingContext::TEXTURE_WRAP_S,
                WebGlRenderingContext::CLAMP_TO_EDGE as i32,
            );
            self.gl.tex_parameteri(
                WebGlRenderingContext::TEXTURE_2D,
                WebGlRenderingContext::TEXTURE_WRAP_T,
                WebGlRenderingContext::CLAMP_TO_EDGE as i32,
            );
            self.gl.tex_parameteri(
                WebGlRenderingContext::TEXTURE_2D,
                WebGlRenderingContext::TEXTURE_MIN_FILTER,
                WebGlRenderingContext::NEAREST as i32,
            );
            self.gl.tex_parameteri(
                WebGlRenderingContext::TEXTURE_2D,
                WebGlRenderingContext::TEXTURE_MAG_FILTER,
                WebGlRenderingContext::NEAREST as i32,
            );
            self.gl
                .tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
                    WebGlRenderingContext::TEXTURE_2D,
                    0,
                    WebGlRenderingContext::RGBA as i32,
                    width as i32,
                    height as i32,
                    0,
                    WebGlRenderingContext::RGBA,
                    WebGlRenderingContext::UNSIGNED_BYTE,
                    Some(sprite.image_data.pixels()),
                )
                .map_err(|error| js_error("failed to upload sprite texture", error))?;
            self.textures.insert(id, texture);
        }

        self.textures
            .get(&id)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("texture cache insert failed"))
    }
}

fn compile_shader(
    gl: &WebGlRenderingContext,
    shader_type: u32,
    source: &str,
) -> anyhow::Result<WebGlShader> {
    let shader = gl
        .create_shader(shader_type)
        .ok_or_else(|| anyhow::anyhow!("failed to create shader"))?;
    gl.shader_source(&shader, source);
    gl.compile_shader(&shader);
    if gl
        .get_shader_parameter(&shader, WebGlRenderingContext::COMPILE_STATUS)
        .as_bool()
        .unwrap_or(false)
    {
        Ok(shader)
    } else {
        anyhow::bail!(
            "shader compile failed: {}",
            gl.get_shader_info_log(&shader)
                .unwrap_or_else(|| "unknown error".to_string())
        )
    }
}

fn link_program(
    gl: &WebGlRenderingContext,
    vertex_shader: &WebGlShader,
    fragment_shader: &WebGlShader,
) -> anyhow::Result<WebGlProgram> {
    let program = gl
        .create_program()
        .ok_or_else(|| anyhow::anyhow!("failed to create shader program"))?;
    gl.attach_shader(&program, vertex_shader);
    gl.attach_shader(&program, fragment_shader);
    gl.link_program(&program);
    if gl
        .get_program_parameter(&program, WebGlRenderingContext::LINK_STATUS)
        .as_bool()
        .unwrap_or(false)
    {
        Ok(program)
    } else {
        anyhow::bail!(
            "shader program link failed: {}",
            gl.get_program_info_log(&program)
                .unwrap_or_else(|| "unknown error".to_string())
        )
    }
}

fn attrib_location(
    gl: &WebGlRenderingContext,
    program: &WebGlProgram,
    name: &str,
) -> anyhow::Result<u32> {
    let location = gl.get_attrib_location(program, name);
    if location < 0 {
        anyhow::bail!("shader attribute {name} was not found")
    }
    Ok(location as u32)
}

fn uniform_location(
    gl: &WebGlRenderingContext,
    program: &WebGlProgram,
    name: &str,
) -> anyhow::Result<WebGlUniformLocation> {
    gl.get_uniform_location(program, name)
        .ok_or_else(|| anyhow::anyhow!("shader uniform {name} was not found"))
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
