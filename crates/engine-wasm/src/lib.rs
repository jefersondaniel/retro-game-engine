use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::mpsc::TryRecvError;
use std::time::Duration;

use engine_core::host::{GameAdapter, HostAdapter};
use engine_core::{
    decode_load_request, Assets, Audio, AudioBackend, BackendInstall, BackendPlay,
    BackendPlaybackId, BackendSoundId, ButtonState, CompletedLoad, CompletedLoadTx, FrameContext,
    Game, HostEffect, InputResolver, LoadRequest, LoadRequestRx, PlayParams, PlayerButton,
    PlayerInputSet, PlayerInputSnapshot, PointerInputSnapshot, PortableControl, RenderSprite,
    Renderer, RendererConfig, SampledInputs, SoundPayload, SystemButton, SystemInputSnapshot,
    TextInputSnapshot, ViewportConfig, PLAYER_SLOTS,
};
use js_sys::{Float32Array, Uint8Array};
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{
    AudioBuffer, AudioBufferSourceNode, AudioContext, Event, EventTarget, GainNode,
    HtmlCanvasElement, HtmlElement, KeyboardEvent, PointerEvent, Response, WebGlBuffer,
    WebGlProgram, WebGlRenderingContext, WebGlShader, WebGlTexture, WebGlUniformLocation,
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
    let web_audio = WebAudioBackend::new()?;
    let audio_unlock = web_audio.unlock_handle();
    let mut audio = Audio::with_backend(config.audio, Box::new(web_audio))?;
    let input_collector = BrowserInput::new(&canvas, size, audio_unlock)?;
    let input_resolver = InputResolver::new(config.input);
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
        input_collector,
        input_resolver,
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
    input_collector: BrowserInput,
    input_resolver: InputResolver,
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
        self.input = self
            .input_resolver
            .resolve(self.input_collector.sample_inputs());

        self.drain_load_requests();
        self.assets.prepare()?;
        self.assets.prepare_audio(&mut self.audio)?;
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

struct WebAudioBackend {
    context: AudioContext,
    unlocked: Rc<Cell<bool>>,
    decode_completions: Rc<RefCell<Vec<WebAudioDecodeCompletion>>>,
    buffers: HashMap<u64, AudioBuffer>,
    playbacks: HashMap<u64, WebAudioPlayback>,
    next_playback_id: u64,
}

impl WebAudioBackend {
    fn new() -> anyhow::Result<Self> {
        let context = AudioContext::new()
            .map_err(|error| js_error("failed to create Web Audio context", error))?;
        Ok(Self {
            context,
            unlocked: Rc::new(Cell::new(false)),
            decode_completions: Rc::new(RefCell::new(Vec::new())),
            buffers: HashMap::new(),
            playbacks: HashMap::new(),
            next_playback_id: 1,
        })
    }

    fn unlock_handle(&self) -> WebAudioUnlock {
        WebAudioUnlock {
            context: self.context.clone(),
            unlocked: Rc::clone(&self.unlocked),
        }
    }
}

impl AudioBackend for WebAudioBackend {
    fn install_sound(
        &mut self,
        sound_id: u64,
        payload: &SoundPayload,
    ) -> anyhow::Result<BackendInstall> {
        match payload {
            SoundPayload::Encoded { bytes, .. } => {
                let bytes = bytes.clone();
                let context = self.context.clone();
                let completions = Rc::clone(&self.decode_completions);
                spawn_local(async move {
                    let result = decode_web_audio_buffer(&context, &bytes).await;
                    completions
                        .borrow_mut()
                        .push(WebAudioDecodeCompletion { sound_id, result });
                });
                Ok(BackendInstall::Pending)
            }
            SoundPayload::Pcm(pcm) => {
                let buffer = create_audio_buffer(&self.context, pcm).map_err(|error| {
                    anyhow::anyhow!("failed to create Web Audio buffer: {error:?}")
                })?;
                self.buffers.insert(sound_id, buffer);
                Ok(BackendInstall::Ready(BackendSoundId::new(sound_id)))
            }
        }
    }

    fn poll_installs(&mut self) -> Vec<(u64, std::result::Result<BackendSoundId, String>)> {
        self.decode_completions
            .borrow_mut()
            .drain(..)
            .map(|completion| match completion.result {
                Ok(buffer) => {
                    self.buffers.insert(completion.sound_id, buffer);
                    (
                        completion.sound_id,
                        Ok(BackendSoundId::new(completion.sound_id)),
                    )
                }
                Err(error) => (completion.sound_id, Err(error)),
            })
            .collect()
    }

    fn play(&mut self, sound: BackendSoundId, params: &PlayParams) -> anyhow::Result<BackendPlay> {
        if !self.unlocked.get() {
            return Ok(BackendPlay::Suppressed);
        }

        let buffer = self
            .buffers
            .get(&sound.raw())
            .ok_or_else(|| anyhow::anyhow!("Web Audio buffer {} is not installed", sound.raw()))?;
        let source = self
            .context
            .create_buffer_source()
            .map_err(|error| js_error("failed to create Web Audio source", error))?;
        source.set_buffer(Some(buffer));
        source.set_loop(params.looping);
        source.playback_rate().set_value(params.pitch.max(0.01));

        let gain = self
            .context
            .create_gain()
            .map_err(|error| js_error("failed to create Web Audio gain", error))?;
        gain.gain().set_value(params.volume.max(0.0));
        source
            .connect_with_audio_node(&gain)
            .map_err(|error| js_error("failed to connect Web Audio source", error))?;
        gain.connect_with_audio_node(&self.context.destination())
            .map_err(|error| js_error("failed to connect Web Audio gain", error))?;
        source
            .start()
            .map_err(|error| js_error("failed to start Web Audio source", error))?;

        let id = self.next_playback_id;
        self.next_playback_id += 1;
        self.playbacks.insert(id, WebAudioPlayback { source, gain });
        Ok(BackendPlay::Started(BackendPlaybackId::new(id)))
    }

    fn stop(&mut self, playback: BackendPlaybackId) {
        if let Some(playback) = self.playbacks.remove(&playback.raw()) {
            #[allow(deprecated)]
            let _ = playback.source.stop_with_when(0.0);
        }
    }

    fn set_params(
        &mut self,
        playback: BackendPlaybackId,
        params: &PlayParams,
    ) -> anyhow::Result<()> {
        if let Some(playback) = self.playbacks.get(&playback.raw()) {
            playback.gain.gain().set_value(params.volume.max(0.0));
            playback.source.set_loop(params.looping);
            playback
                .source
                .playback_rate()
                .set_value(params.pitch.max(0.01));
        }
        Ok(())
    }
}

struct WebAudioPlayback {
    source: AudioBufferSourceNode,
    gain: GainNode,
}

struct WebAudioDecodeCompletion {
    sound_id: u64,
    result: std::result::Result<AudioBuffer, String>,
}

#[derive(Clone)]
struct WebAudioUnlock {
    context: AudioContext,
    unlocked: Rc<Cell<bool>>,
}

impl WebAudioUnlock {
    fn resume(&self) {
        if self.unlocked.get() {
            return;
        }
        let context = self.context.clone();
        let unlocked = Rc::clone(&self.unlocked);
        spawn_local(async move {
            match context.resume() {
                Ok(promise) => match JsFuture::from(promise).await {
                    Ok(_) => unlocked.set(true),
                    Err(error) => log_error(&format!("failed to resume Web Audio: {error:?}")),
                },
                Err(error) => log_error(&format!("failed to request Web Audio resume: {error:?}")),
            }
        });
    }
}

async fn decode_web_audio_buffer(
    context: &AudioContext,
    bytes: &[u8],
) -> std::result::Result<AudioBuffer, String> {
    let array = Uint8Array::new_with_length(bytes.len() as u32);
    array.copy_from(bytes);
    let promise = context
        .decode_audio_data(&array.buffer())
        .map_err(|error| format!("decodeAudioData failed to start: {error:?}"))?;
    let decoded = JsFuture::from(promise)
        .await
        .map_err(|error| format!("decodeAudioData failed: {error:?}"))?;
    decoded
        .dyn_into::<AudioBuffer>()
        .map_err(|_| "decodeAudioData returned a non-AudioBuffer value".to_string())
}

fn create_audio_buffer(
    context: &AudioContext,
    pcm: &engine_core::DecodedPcm,
) -> std::result::Result<AudioBuffer, wasm_bindgen::JsValue> {
    let frames = pcm.samples.len() / pcm.channels as usize;
    let buffer =
        context.create_buffer(pcm.channels as u32, frames as u32, pcm.sample_rate as f32)?;
    for channel in 0..pcm.channels as usize {
        let mut samples = Vec::with_capacity(frames);
        for frame in 0..frames {
            let sample =
                pcm.samples[frame * pcm.channels as usize + channel] as f32 / i16::MAX as f32;
            samples.push(sample);
        }
        buffer.copy_to_channel(&mut samples, channel as i32)?;
    }
    Ok(buffer)
}

struct BrowserInput {
    state: Rc<RefCell<BrowserInputState>>,
    _audio_unlock: WebAudioUnlock,
    _listeners: Vec<Closure<dyn FnMut(Event)>>,
}

impl BrowserInput {
    fn new(
        canvas: &HtmlCanvasElement,
        size: (u32, u32),
        audio_unlock: WebAudioUnlock,
    ) -> anyhow::Result<Self> {
        let html: &HtmlElement = canvas.unchecked_ref();
        html.set_tab_index(0);
        html.style()
            .set_property("touch-action", "none")
            .map_err(|error| js_error("failed to configure canvas touch-action", error))?;
        html.style()
            .set_property("user-select", "none")
            .map_err(|error| js_error("failed to configure canvas user-select", error))?;
        let _ = html.focus();

        let state = Rc::new(RefCell::new(BrowserInputState::default()));
        let target: EventTarget = canvas.clone().unchecked_into();
        let mut listeners = Vec::new();

        listeners.push(add_event_listener(&target, "keydown", {
            let state = Rc::clone(&state);
            let audio_unlock = audio_unlock.clone();
            move |event| {
                let event = event.unchecked_into::<KeyboardEvent>();
                if let Some(control) = key_control(&event.code()) {
                    event.prevent_default();
                    audio_unlock.resume();
                    if !event.repeat() {
                        state.borrow_mut().controls_down.insert(control);
                    }
                }
            }
        })?);

        listeners.push(add_event_listener(&target, "keyup", {
            let state = Rc::clone(&state);
            move |event| {
                let event = event.unchecked_into::<KeyboardEvent>();
                if let Some(control) = key_control(&event.code()) {
                    event.prevent_default();
                    state.borrow_mut().controls_down.remove(&control);
                }
            }
        })?);

        listeners.push(add_event_listener(&target, "pointerdown", {
            let state = Rc::clone(&state);
            let canvas = canvas.clone();
            let audio_unlock = audio_unlock.clone();
            move |event| {
                let event = event.unchecked_into::<PointerEvent>();
                if !event.is_primary() {
                    return;
                }
                let mut state = state.borrow_mut();
                if state.active_pointer_id.is_some() {
                    return;
                }
                event.prevent_default();
                audio_unlock.resume();
                let html: &HtmlElement = canvas.unchecked_ref();
                let _ = html.focus();
                let _ = canvas.set_pointer_capture(event.pointer_id());
                state.active_pointer_id = Some(event.pointer_id());
                state.pointer_down = true;
                state.pointer_position = logical_pointer_position(&event, &canvas, size);
                state.pointer_inside = state.pointer_position.is_some();
            }
        })?);

        listeners.push(add_event_listener(&target, "pointermove", {
            let state = Rc::clone(&state);
            let canvas = canvas.clone();
            move |event| {
                let event = event.unchecked_into::<PointerEvent>();
                let mut state = state.borrow_mut();
                if state.active_pointer_id != Some(event.pointer_id()) {
                    return;
                }
                event.prevent_default();
                state.pointer_position = logical_pointer_position(&event, &canvas, size);
                state.pointer_inside = state.pointer_position.is_some();
            }
        })?);

        listeners.push(add_event_listener(&target, "pointerup", {
            let state = Rc::clone(&state);
            let canvas = canvas.clone();
            move |event| {
                let event = event.unchecked_into::<PointerEvent>();
                let mut state = state.borrow_mut();
                if state.active_pointer_id != Some(event.pointer_id()) {
                    return;
                }
                event.prevent_default();
                state.pointer_down = false;
                state.active_pointer_id = None;
                state.pointer_position = logical_pointer_position(&event, &canvas, size);
                state.pointer_inside = state.pointer_position.is_some();
                let _ = canvas.release_pointer_capture(event.pointer_id());
            }
        })?);

        for event_name in ["pointercancel", "pointerleave"] {
            listeners.push(add_event_listener(&target, event_name, {
                let state = Rc::clone(&state);
                let canvas = canvas.clone();
                move |event| {
                    let event = event.unchecked_into::<PointerEvent>();
                    let mut state = state.borrow_mut();
                    if state.active_pointer_id != Some(event.pointer_id()) {
                        return;
                    }
                    event.prevent_default();
                    state.pointer_down = false;
                    state.pointer_inside = false;
                    state.pointer_position = None;
                    state.active_pointer_id = None;
                    let _ = canvas.release_pointer_capture(event.pointer_id());
                }
            })?);
        }

        listeners.push(add_event_listener(&target, "contextmenu", |event| {
            event.prevent_default();
        })?);

        Ok(Self {
            state,
            _audio_unlock: audio_unlock,
            _listeners: listeners,
        })
    }

    fn sample_inputs(&mut self) -> SampledInputs {
        self.state.borrow_mut().sample()
    }
}

#[derive(Default)]
struct BrowserInputState {
    controls_down: HashSet<PortableControl>,
    previous_controls_down: HashSet<PortableControl>,
    active_pointer_id: Option<i32>,
    pointer_down: bool,
    previous_pointer_down: bool,
    pointer_inside: bool,
    pointer_position: Option<(f32, f32)>,
    previous_pointer_position: Option<(f32, f32)>,
}

impl BrowserInputState {
    fn sample(&mut self) -> SampledInputs {
        let system = SystemInputSnapshot::new(
            self.button(PortableControl::System(SystemButton::Start)),
            self.button(PortableControl::System(SystemButton::Back)),
            self.button(PortableControl::System(SystemButton::Menu)),
        );

        let mut players = [PlayerInputSnapshot::default(); PLAYER_SLOTS];
        for (index, player) in players.iter_mut().enumerate() {
            for button in [
                PlayerButton::Up,
                PlayerButton::Down,
                PlayerButton::Left,
                PlayerButton::Right,
                PlayerButton::ActionSouth,
                PlayerButton::ActionEast,
                PlayerButton::ActionWest,
                PlayerButton::ActionNorth,
            ] {
                player.set_button(
                    button,
                    self.button(PortableControl::Player {
                        player: index,
                        button,
                    }),
                );
            }
        }

        let pointer_position = if self.pointer_inside {
            self.pointer_position
        } else {
            None
        };
        let pointer_delta = match (pointer_position, self.previous_pointer_position) {
            (Some((x, y)), Some((previous_x, previous_y))) => (x - previous_x, y - previous_y),
            _ => (0.0, 0.0),
        };
        let pointer = PointerInputSnapshot::new(
            self.pointer_inside,
            pointer_position,
            pointer_delta,
            ButtonState::from_down_transition(self.previous_pointer_down, self.pointer_down),
        );

        self.previous_controls_down = self.controls_down.clone();
        self.previous_pointer_down = self.pointer_down;
        self.previous_pointer_position = pointer_position;

        SampledInputs::from_snapshots(
            system,
            PlayerInputSet::new(players),
            pointer,
            TextInputSnapshot,
        )
    }

    fn button(&self, control: PortableControl) -> ButtonState {
        ButtonState::from_down_transition(
            self.previous_controls_down.contains(&control),
            self.controls_down.contains(&control),
        )
    }
}

fn add_event_listener<F>(
    target: &EventTarget,
    event_name: &'static str,
    handler: F,
) -> anyhow::Result<Closure<dyn FnMut(Event)>>
where
    F: 'static + FnMut(Event),
{
    let closure = Closure::wrap(Box::new(handler) as Box<dyn FnMut(Event)>);
    target
        .add_event_listener_with_callback(event_name, closure.as_ref().unchecked_ref())
        .map_err(|error| js_error("failed to register browser input listener", error))?;
    Ok(closure)
}

fn key_control(code: &str) -> Option<PortableControl> {
    let player = |button| PortableControl::Player { player: 0, button };
    Some(match code {
        "ArrowUp" | "KeyW" => player(PlayerButton::Up),
        "ArrowDown" | "KeyS" => player(PlayerButton::Down),
        "ArrowLeft" | "KeyA" => player(PlayerButton::Left),
        "ArrowRight" | "KeyD" => player(PlayerButton::Right),
        "Space" | "KeyZ" => player(PlayerButton::ActionSouth),
        "KeyX" => player(PlayerButton::ActionEast),
        "KeyC" => player(PlayerButton::ActionWest),
        "KeyV" => player(PlayerButton::ActionNorth),
        "Enter" => PortableControl::System(SystemButton::Start),
        "Escape" => PortableControl::System(SystemButton::Back),
        _ => return None,
    })
}

fn logical_pointer_position(
    event: &PointerEvent,
    canvas: &HtmlCanvasElement,
    size: (u32, u32),
) -> Option<(f32, f32)> {
    let rect = canvas.get_bounding_client_rect();
    let width = rect.width();
    let height = rect.height();
    if width <= 0.0 || height <= 0.0 {
        return None;
    }

    let x = event.client_x() as f64 - rect.left();
    let y = event.client_y() as f64 - rect.top();
    if x < 0.0 || y < 0.0 || x > width || y > height {
        return None;
    }

    Some((
        (x / width * size.0 as f64) as f32,
        (y / height * size.1 as f64) as f32,
    ))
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
        let w = sprite.size.0;
        let h = sprite.size.1;
        let u0 = sprite.source_rect.x as f32 / width as f32;
        let v0 = sprite.source_rect.y as f32 / height as f32;
        let u1 = (sprite.source_rect.x + sprite.source_rect.width) as f32 / width as f32;
        let v1 = (sprite.source_rect.y + sprite.source_rect.height) as f32 / height as f32;
        let vertices: [f32; 24] = [
            x,
            y,
            u0,
            v0,
            x + w,
            y,
            u1,
            v0,
            x,
            y + h,
            u0,
            v1,
            x,
            y + h,
            u0,
            v1,
            x + w,
            y,
            u1,
            v0,
            x + w,
            y + h,
            u1,
            v1,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_control_edges_fire_once_for_held_key() {
        let mut state = BrowserInputState::default();
        let control = key_control("Space").expect("space mapping");
        state.controls_down.insert(control);

        let first = state.sample();
        assert!(first.players().player0().action_south().is_down());
        assert!(first.players().player0().action_south().pressed());

        let held = state.sample();
        assert!(held.players().player0().action_south().is_down());
        assert!(!held.players().player0().action_south().pressed());

        state.controls_down.remove(&control);
        let released = state.sample();
        assert!(!released.players().player0().action_south().is_down());
        assert!(released.players().player0().action_south().released());
    }

    #[test]
    fn primary_pointer_sample_clears_on_cancelled_state() {
        let mut state = BrowserInputState {
            active_pointer_id: Some(7),
            pointer_down: true,
            pointer_inside: true,
            pointer_position: Some((32.0, 48.0)),
            ..BrowserInputState::default()
        };

        let pressed = state.sample();
        assert_eq!(pressed.pointer().position(), Some((32.0, 48.0)));
        assert!(pressed.pointer().primary().pressed());

        state.active_pointer_id = None;
        state.pointer_down = false;
        state.pointer_inside = false;
        state.pointer_position = None;
        let cancelled = state.sample();
        assert_eq!(cancelled.pointer().position(), None);
        assert!(cancelled.pointer().primary().released());
    }

    #[test]
    fn key_mapping_targets_portable_controls() {
        assert_eq!(
            key_control("ArrowLeft"),
            Some(PortableControl::Player {
                player: 0,
                button: PlayerButton::Left,
            })
        );
        assert_eq!(
            key_control("Enter"),
            Some(PortableControl::System(SystemButton::Start))
        );
        assert_eq!(key_control("KeyQ"), None);
    }
}
