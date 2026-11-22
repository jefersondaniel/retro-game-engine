//! Browser input collection for the wasm host runner.
//!
//! DOM keyboard events, pointer events, and polled browser gamepads are
//! translated into raw transitions for `engine_core::host::input::HostInput`,
//! which writes the portable snapshots and the ordered event list. DOM event
//! `timeStamp`s, `Gamepad.timestamp`, and `performance.now()` share one
//! clock. Listener closures are retained by `BrowserInput`; dropping them
//! would unregister browser callbacks.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use crate::browser::EventListener;
use engine_core::host::input::HostInput;
use engine_core::{
    project_presentation_pointer, ButtonState, ControllerSlot, InputBindings, KeyboardKey,
    PointerInputSnapshot, PointerProjectionInput, PresentationRect, Rumble, SampledInputs,
    ValidatedInputConfig, Vec2, ViewportConfig, MAX_CONTROLLERS,
};
use wasm_bindgen::JsCast;
use web_sys::{
    Event, EventTarget, GamepadEvent, HtmlCanvasElement, HtmlElement, KeyboardEvent, PointerEvent,
};

use crate::audio::WebAudioUnlock;
use crate::browser::{js_error, Activation, CanvasOutputSnapshot, CanvasOutputState, UserGestures};

mod keyboard;

#[cfg_attr(not(any(test, target_arch = "wasm32")), allow(dead_code))]
mod browser_system;
mod gamepad;
#[cfg_attr(not(any(test, target_arch = "wasm32")), allow(dead_code))]
mod gamepad_ids;
mod gamepad_polling;
#[cfg_attr(not(any(test, target_arch = "wasm32")), allow(dead_code))]
mod generic_gamepad;
#[cfg_attr(not(any(test, target_arch = "wasm32")), allow(dead_code))]
mod hat_directions;
#[cfg_attr(not(any(test, target_arch = "wasm32")), allow(dead_code))]
mod known_gamepad;
#[cfg_attr(not(any(test, target_arch = "wasm32")), allow(dead_code))]
mod known_layouts;
mod rumble;

use browser_system::BrowserSystem;
use gamepad::{poll_gamepads_for_frame, BrowserGamepadDiagnostics, GamepadLayouts};
#[cfg(test)]
use gamepad::{poll_synthetic_gamepads_for_frame, SyntheticGamepad};
use gamepad_polling::GamepadPolling;
use keyboard::{keeps_key_from_browser, keyboard_key_from_code};
use rumble::GamepadRumble;

const GAMEPAD_CONNECTED: &str = "gamepadconnected";
const GAMEPAD_DISCONNECTED: &str = "gamepaddisconnected";
const GAMEPAD_CONNECTION_EVENTS: [&str; 2] = [GAMEPAD_CONNECTED, GAMEPAD_DISCONNECTED];
/// `PointerEvent.pointerType` of a mouse. Touch and pen pointers grant
/// activation when they lift, a mouse when its button goes down.
const MOUSE_POINTER: &str = "mouse";

/// What a page may do only during an event that grants user activation:
/// starting the audio and the actions waiting in `UserGestures`. Called from
/// exactly those events (see `browser/gesture.rs`), since a browser refuses
/// both anywhere else, and an `AudioContext.resume()` it refuses stays
/// pending rather than failing.
#[derive(Clone)]
struct ActivationActions {
    gestures: UserGestures,
    audio_unlock: WebAudioUnlock,
}

impl ActivationActions {
    fn run(&self, activation: Activation) {
        // The audio first: entering fullscreen consumes the activation, and
        // a browser that checks for it at `resume()` would then refuse.
        self.audio_unlock.resume();
        self.gestures.run(activation);
    }
}

/// Milliseconds on the page clock (DOM `timeStamp`, `performance.now()`) as
/// collector time.
fn page_time(milliseconds: f64) -> Duration {
    Duration::from_secs_f64((milliseconds / 1000.0).max(0.0))
}

/// The page clock now, read every frame: event `timeStamp`s and
/// `Gamepad.timestamp` can be later than the frame's `requestAnimationFrame`
/// time, so the sample is stamped with the clock read now, after every
/// transition it replays. No event gives the time (ADR 0085).
#[cfg(target_arch = "wasm32")]
fn page_now() -> Duration {
    page_time(crate::browser::now_ms())
}

#[cfg(not(target_arch = "wasm32"))]
fn page_now() -> Duration {
    Duration::ZERO
}

fn modifier_held(event: &KeyboardEvent) -> bool {
    event.ctrl_key() || event.alt_key() || event.meta_key()
}

pub(crate) struct BrowserInput {
    state: Rc<RefCell<BrowserInputState>>,
    _audio_unlock: WebAudioUnlock,
    _listeners: Vec<EventListener>,
}

#[derive(Clone)]
pub(crate) struct BrowserInputLifecycleHandle {
    state: Rc<RefCell<BrowserInputState>>,
    canvas: HtmlCanvasElement,
}

impl BrowserInputLifecycleHandle {
    pub(crate) fn release_held_inputs(&self) {
        let active_pointer_id = self.state.borrow_mut().invalidate_held_inputs();
        if let Some(pointer_id) = active_pointer_id {
            let _ = self.canvas.release_pointer_capture(pointer_id);
        }
    }
}

impl BrowserInput {
    pub(crate) fn new(
        canvas: &HtmlCanvasElement,
        viewport: ViewportConfig,
        output_state: Rc<RefCell<CanvasOutputState>>,
        audio_unlock: WebAudioUnlock,
        gestures: UserGestures,
        input_config: &ValidatedInputConfig,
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

        let state = Rc::new(RefCell::new(BrowserInputState::with_viewport(
            input_config,
            viewport,
        )));
        let target: EventTarget = canvas.clone().unchecked_into();
        let mut listeners = Vec::new();
        let activation = ActivationActions {
            gestures,
            audio_unlock: audio_unlock.clone(),
        };

        listeners.push(add_event_listener(&target, "keydown", {
            let state = Rc::clone(&state);
            let activation = activation.clone();
            move |event| {
                let event = event.unchecked_into::<KeyboardEvent>();
                // Escape is not a user activation; it leaves fullscreen.
                if event.code() != "Escape" {
                    activation.run(Activation::KeyOrMouse);
                }
                if let Some(key) = keyboard_key_from_code(&event.code()) {
                    let kept = state.borrow_mut().handle_key(
                        key,
                        true,
                        event.repeat(),
                        modifier_held(&event),
                        page_time(event.time_stamp()),
                    );
                    if kept {
                        event.prevent_default();
                    }
                }
            }
        })?);

        listeners.push(add_event_listener(&target, "keyup", {
            let state = Rc::clone(&state);
            move |event| {
                let event = event.unchecked_into::<KeyboardEvent>();
                if let Some(key) = keyboard_key_from_code(&event.code()) {
                    let kept = state.borrow_mut().handle_key(
                        key,
                        false,
                        false,
                        modifier_held(&event),
                        page_time(event.time_stamp()),
                    );
                    if kept {
                        event.prevent_default();
                    }
                }
            }
        })?);

        listeners.push(add_event_listener(&target, "pointerdown", {
            let state = Rc::clone(&state);
            let canvas = canvas.clone();
            let output_state = Rc::clone(&output_state);
            let activation = activation.clone();
            move |event| {
                let event = event.unchecked_into::<PointerEvent>();
                if !event.is_primary() {
                    return;
                }
                // A finger or pen touching down grants no activation; it
                // runs when it lifts, in `pointerup`.
                if event.pointer_type() == MOUSE_POINTER {
                    activation.run(Activation::KeyOrMouse);
                }
                let mut state = state.borrow_mut();
                if state.active_pointer_id.is_some() {
                    return;
                }
                event.prevent_default();
                let html: &HtmlElement = canvas.unchecked_ref();
                let _ = html.focus();
                let _ = canvas.set_pointer_capture(event.pointer_id());
                state.active_pointer_id = Some(event.pointer_id());
                let context = pointer_projection_context(&event, &canvas, &output_state);
                state.set_pointer_context(context);
                state.pointer_down = state.pointer_inside;
            }
        })?);

        listeners.push(add_event_listener(&target, "pointermove", {
            let state = Rc::clone(&state);
            let canvas = canvas.clone();
            let output_state = Rc::clone(&output_state);
            move |event| {
                let event = event.unchecked_into::<PointerEvent>();
                let mut state = state.borrow_mut();
                if state.active_pointer_id != Some(event.pointer_id()) {
                    return;
                }
                event.prevent_default();
                let context = pointer_projection_context(&event, &canvas, &output_state);
                state.set_pointer_context(context);
            }
        })?);

        listeners.push(add_event_listener(&target, "pointerup", {
            let state = Rc::clone(&state);
            let canvas = canvas.clone();
            let output_state = Rc::clone(&output_state);
            let activation = activation.clone();
            move |event| {
                let event = event.unchecked_into::<PointerEvent>();
                // Any finger's lift grants activation, not only the first
                // finger's, which alone drives the pointer below.
                if event.pointer_type() != MOUSE_POINTER {
                    activation.run(Activation::Touch);
                }
                let mut state = state.borrow_mut();
                if state.active_pointer_id != Some(event.pointer_id()) {
                    return;
                }
                event.prevent_default();
                state.pointer_down = false;
                state.active_pointer_id = None;
                let context = pointer_projection_context(&event, &canvas, &output_state);
                state.set_pointer_context(context);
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
                    state.raw_pointer_position = None;
                    state.active_pointer_id = None;
                    let _ = canvas.release_pointer_capture(event.pointer_id());
                }
            })?);
        }

        if let Some(window) = web_sys::window() {
            let window_target: EventTarget = window.unchecked_into();
            for event_name in GAMEPAD_CONNECTION_EVENTS {
                listeners.push(add_event_listener(&window_target, event_name, {
                    let state = Rc::clone(&state);
                    let audio_unlock = audio_unlock.clone();
                    move |event| {
                        audio_unlock.resume();
                        let index = event
                            .unchecked_into::<GamepadEvent>()
                            .gamepad()
                            .map(|gamepad| gamepad.index() as usize);
                        state
                            .borrow_mut()
                            .gamepad_connection_event(index, event_name == GAMEPAD_CONNECTED);
                    }
                })?);
            }
        }

        // `touchend` grants activation as well. The audio starts from it too,
        // for a browser that lets touch events start it and not pointer
        // events, as iOS Safari long did; the waiting actions already ran at
        // the same lift's `pointerup`.
        listeners.push(add_event_listener(&target, "touchend", {
            let audio_unlock = audio_unlock.clone();
            move |_event| audio_unlock.resume()
        })?);

        listeners.push(add_event_listener(&target, "contextmenu", |event| {
            event.prevent_default();
        })?);

        Ok(Self {
            state,
            _audio_unlock: audio_unlock,
            _listeners: listeners,
        })
    }

    pub(crate) fn sample_into(&mut self, bindings: &InputBindings, out: &mut SampledInputs) {
        self.state.borrow_mut().sample_into(bindings, out)
    }

    /// The page may have come back (`lifecycle::PageFocus`): the next sample
    /// polls the pads (`gamepad_polling.rs`).
    pub(crate) fn note_page_event(&mut self) {
        self.state.borrow_mut().gamepad_polling.note_page_event();
    }

    pub(crate) fn set_viewport(&mut self, viewport: ViewportConfig) {
        self.state.borrow_mut().set_viewport(viewport);
    }

    /// Hand the frame's rumble requests to the pads, after the game's frame.
    pub(crate) fn apply_rumble(&mut self, rumble: &mut Rumble) {
        self.state.borrow_mut().rumble.apply(rumble);
    }

    pub(crate) fn set_output_snapshot(&mut self, snapshot: CanvasOutputSnapshot) {
        self.state.borrow_mut().set_output_snapshot(snapshot);
    }

    pub(crate) fn lifecycle_handle(
        &self,
        canvas: &HtmlCanvasElement,
    ) -> BrowserInputLifecycleHandle {
        BrowserInputLifecycleHandle {
            state: Rc::clone(&self.state),
            canvas: canvas.clone(),
        }
    }
}

struct BrowserInputState {
    #[cfg(test)]
    input_config: ValidatedInputConfig,
    /// Default bindings for test samples; the runtime passes the game's.
    #[cfg(test)]
    bindings: InputBindings,
    host: HostInput,
    gamepad_diagnostics: BrowserGamepadDiagnostics,
    /// How each slot reads its pad.
    gamepad_layouts: GamepadLayouts,
    /// Whether this frame asks the browser for its pads.
    gamepad_polling: GamepadPolling,
    rumble: GamepadRumble,
    active_pointer_id: Option<i32>,
    pointer_down: bool,
    previous_pointer_down: bool,
    pointer_inside: bool,
    viewport: ViewportConfig,
    output_snapshot: CanvasOutputSnapshot,
    raw_pointer_position: Option<Vec2>,
    pointer_position: Option<Vec2>,
    previous_pointer_position: Option<Vec2>,
}

impl BrowserInputState {
    fn new(input_config: &ValidatedInputConfig) -> Self {
        Self::with_viewport(input_config, ViewportConfig::default())
    }

    fn with_viewport(input_config: &ValidatedInputConfig, viewport: ViewportConfig) -> Self {
        Self {
            #[cfg(test)]
            input_config: *input_config,
            #[cfg(test)]
            bindings: InputBindings::for_host_config(input_config),
            host: HostInput::new(input_config),
            gamepad_diagnostics: BrowserGamepadDiagnostics::default(),
            gamepad_layouts: GamepadLayouts::new(BrowserSystem::of_this_browser()),
            gamepad_polling: GamepadPolling::default(),
            rumble: GamepadRumble::new(),
            active_pointer_id: None,
            pointer_down: false,
            previous_pointer_down: false,
            pointer_inside: false,
            viewport,
            output_snapshot: CanvasOutputSnapshot {
                presentation_rect: PresentationRect {
                    origin_presentation: Vec2::ZERO,
                    size_presentation: Vec2::ZERO,
                },
                physical_output_size: engine_core::UVec2::ZERO,
            },
            raw_pointer_position: None,
            pointer_position: None,
            previous_pointer_position: None,
        }
    }

    #[cfg(test)]
    fn sample(&mut self) -> SampledInputs {
        let mut inputs = SampledInputs::empty_for_host_config(&self.input_config);
        let bindings = self.bindings.clone();
        self.sample_into(&bindings, &mut inputs);
        inputs
    }

    fn sample_into(&mut self, bindings: &InputBindings, out: &mut SampledInputs) {
        let now = page_now();
        if self.gamepad_poll_due(now) {
            poll_gamepads_for_frame(
                &mut self.host,
                &mut self.gamepad_diagnostics,
                &mut self.gamepad_layouts,
                &self.rumble,
                now,
            );
        }
        self.finish_sample(now, bindings, out);
    }

    /// Whether this frame polls the pads (`gamepad_polling.rs`).
    fn gamepad_poll_due(&mut self, now: Duration) -> bool {
        let pad_connected = (0..MAX_CONTROLLERS).any(|index| {
            self.host
                .is_controller_connected(ControllerSlot::from_index(index))
        });
        self.gamepad_polling.poll_due(now, pad_connected)
    }

    /// Notes a `gamepadconnected` (`connected`) or `gamepaddisconnected` for
    /// the pad at `Gamepad.index` `index`: the slot's pad may have been
    /// replaced between polls, and the next frame polls.
    fn gamepad_connection_event(&mut self, index: Option<usize>, connected: bool) {
        match (index, connected) {
            (Some(index), true) => self.gamepad_layouts.pad_connected(index),
            (Some(index), false) => self.gamepad_layouts.pad_disconnected(index),
            (None, _) => {}
        }
        self.gamepad_polling.note_connection_event();
    }

    #[cfg(test)]
    fn sample_with_synthetic_gamepads(
        &mut self,
        gamepads: &[Option<SyntheticGamepad>],
    ) -> SampledInputs {
        let mut inputs = SampledInputs::empty_for_host_config(&self.input_config);
        let now = page_now();
        poll_synthetic_gamepads_for_frame(
            gamepads,
            &mut self.host,
            &mut self.gamepad_diagnostics,
            &mut self.gamepad_layouts,
            now,
        );
        let bindings = self.bindings.clone();
        self.finish_sample(now, &bindings, &mut inputs);
        inputs
    }

    fn finish_sample(&mut self, now: Duration, bindings: &InputBindings, out: &mut SampledInputs) {
        let pointer_position = if self.pointer_inside {
            self.pointer_position
        } else {
            None
        };
        let pointer_delta = match (pointer_position, self.previous_pointer_position) {
            (Some(position), Some(previous)) => position - previous,
            _ => Vec2::ZERO,
        };
        let pointer = PointerInputSnapshot::from_state_for_host(
            self.pointer_inside,
            pointer_position,
            pointer_delta,
            ButtonState::from_down_transition(self.previous_pointer_down, self.pointer_down),
        );
        self.previous_pointer_down = self.pointer_down;
        self.previous_pointer_position = pointer_position;
        self.host.sample_into(now, pointer, bindings, out);
    }

    /// Record a key change and say whether to keep the event from the
    /// browser. Auto-repeat is kept or not like the first press, but is not
    /// a new transition.
    fn handle_key(
        &mut self,
        key: KeyboardKey,
        down: bool,
        repeat: bool,
        modified: bool,
        time: Duration,
    ) -> bool {
        if !repeat {
            self.host.key(key, down, time);
        }
        keeps_key_from_browser(key, self.host.is_key_bound(key), modified)
    }

    fn invalidate_held_inputs(&mut self) -> Option<i32> {
        let active_pointer_id = self.active_pointer_id;
        self.host.release_all(page_now());
        self.pointer_down = false;
        self.pointer_inside = false;
        self.raw_pointer_position = None;
        self.pointer_position = None;
        self.active_pointer_id = None;
        active_pointer_id
    }

    fn set_viewport(&mut self, viewport: ViewportConfig) {
        self.viewport = viewport;
        self.reproject_pointer_position();
    }

    fn set_output_snapshot(&mut self, snapshot: CanvasOutputSnapshot) {
        self.output_snapshot = snapshot;
        self.reproject_pointer_position();
    }

    fn set_pointer_context(&mut self, context: PointerProjectionContext) {
        self.raw_pointer_position = Some(context.presentation_position);
        self.output_snapshot = context.output_snapshot;
        self.reproject_pointer_position();
    }

    #[cfg(test)]
    fn set_pointer_position(&mut self, position: Option<Vec2>) {
        self.raw_pointer_position = position;
        self.pointer_position = position;
        self.pointer_inside = position.is_some();
    }

    fn reproject_pointer_position(&mut self) {
        self.pointer_position = self.raw_pointer_position.and_then(|presentation_position| {
            project_pointer_position(
                PointerProjectionContext {
                    presentation_position,
                    output_snapshot: self.output_snapshot,
                },
                self.viewport,
            )
        });
        self.pointer_inside = self.pointer_position.is_some();
    }
}

impl Default for BrowserInputState {
    fn default() -> Self {
        Self::new(&engine_core::InputConfig::default().validate().unwrap())
    }
}

#[derive(Debug, Clone, Copy)]
struct PointerProjectionContext {
    presentation_position: Vec2,
    output_snapshot: CanvasOutputSnapshot,
}

fn add_event_listener<F>(
    target: &EventTarget,
    event_name: &'static str,
    handler: F,
) -> anyhow::Result<EventListener>
where
    F: 'static + FnMut(Event),
{
    EventListener::new(target, event_name, handler)
}

fn pointer_projection_context(
    event: &PointerEvent,
    canvas: &HtmlCanvasElement,
    output_state: &Rc<RefCell<CanvasOutputState>>,
) -> PointerProjectionContext {
    let mut output = output_state.borrow_mut();
    let output_snapshot = output.snapshot_for_pointer(canvas);
    PointerProjectionContext {
        presentation_position: engine_core::vec2(event.client_x() as f32, event.client_y() as f32),
        output_snapshot,
    }
}

fn project_pointer_position(
    context: PointerProjectionContext,
    viewport: ViewportConfig,
) -> Option<Vec2> {
    project_presentation_pointer(PointerProjectionInput {
        presentation_position: context.presentation_position,
        presentation_rect: context.output_snapshot.presentation_rect,
        physical_output_size: context.output_snapshot.physical_output_size,
        viewport,
    })
}

#[cfg(test)]
mod tests;
