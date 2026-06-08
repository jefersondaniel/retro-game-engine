//! Browser input collection for the wasm host runner.
//!
//! DOM keyboard events, pointer events, and polled browser gamepads are
//! translated into the framework's portable input snapshots. Listener closures
//! are retained by `BrowserInput`; dropping them would unregister browser
//! callbacks.

use std::cell::RefCell;
use std::rc::Rc;

use engine_core::host::controller::HostControllerInput;
#[cfg(test)]
use engine_core::host::controller::{HostControllerFrame, HostControllerSlot};
use engine_core::{
    project_presentation_pointer, ButtonState, KeyboardKey, PlayerButton, PlayerId, PlayerInputSet,
    PointerInputSnapshot, PointerProjectionInput, PortableControl, PresentationRect, SampledInputs,
    SystemButton, SystemInputSnapshot, TextInputSnapshot, ValidatedInputConfig, Vec2,
    ViewportConfig,
};
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::JsCast;
use web_sys::{Event, EventTarget, HtmlCanvasElement, HtmlElement, KeyboardEvent, PointerEvent};

use crate::audio::WebAudioUnlock;
use crate::browser::{js_error, CanvasOutputSnapshot, CanvasOutputState};

mod keyboard;

mod gamepad;

use gamepad::{poll_gamepads_for_frame, BrowserGamepadDiagnostics};
#[cfg(test)]
use gamepad::{poll_synthetic_gamepads_for_frame, SyntheticGamepad};
use keyboard::{keyboard_key_from_code, KeyboardInput};

pub(super) const PLAYER_BUTTONS: [PlayerButton; 12] = [
    PlayerButton::Up,
    PlayerButton::Down,
    PlayerButton::Left,
    PlayerButton::Right,
    PlayerButton::A,
    PlayerButton::B,
    PlayerButton::C,
    PlayerButton::X,
    PlayerButton::Y,
    PlayerButton::Z,
    PlayerButton::Start,
    PlayerButton::Select,
];

const GAMEPAD_CONNECTION_EVENTS: [&str; 2] = ["gamepadconnected", "gamepaddisconnected"];

pub(super) fn player_button_index(button: PlayerButton) -> Option<usize> {
    PLAYER_BUTTONS
        .iter()
        .position(|&candidate| candidate == button)
}

pub(crate) struct BrowserInput {
    state: Rc<RefCell<BrowserInputState>>,
    _audio_unlock: WebAudioUnlock,
    _listeners: Vec<Closure<dyn FnMut(Event)>>,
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

        listeners.push(add_event_listener(&target, "keydown", {
            let state = Rc::clone(&state);
            let audio_unlock = audio_unlock.clone();
            move |event| {
                let event = event.unchecked_into::<KeyboardEvent>();
                if let Some(key) = keyboard_key_from_code(&event.code()) {
                    if state.borrow_mut().handle_key_down(key, event.repeat()) {
                        event.prevent_default();
                        audio_unlock.resume();
                    }
                }
            }
        })?);

        listeners.push(add_event_listener(&target, "keyup", {
            let state = Rc::clone(&state);
            move |event| {
                let event = event.unchecked_into::<KeyboardEvent>();
                if let Some(key) = keyboard_key_from_code(&event.code()) {
                    let consumed = state.borrow_mut().handle_key_up(key);
                    if consumed {
                        event.prevent_default();
                    }
                }
            }
        })?);

        listeners.push(add_event_listener(&target, "pointerdown", {
            let state = Rc::clone(&state);
            let canvas = canvas.clone();
            let output_state = Rc::clone(&output_state);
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
            move |event| {
                let event = event.unchecked_into::<PointerEvent>();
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
                    let audio_unlock = audio_unlock.clone();
                    move |_| audio_unlock.resume()
                })?);
            }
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

    pub(crate) fn sample_into(&mut self, out: &mut SampledInputs) {
        self.state.borrow_mut().sample_into(out)
    }

    pub(crate) fn set_viewport(&mut self, viewport: ViewportConfig) {
        self.state.borrow_mut().set_viewport(viewport);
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
    input_config: ValidatedInputConfig,
    player_count: usize,
    players: PlayerInputSet,
    keyboard: KeyboardInput,
    gamepad: HostControllerInput,
    gamepad_diagnostics: BrowserGamepadDiagnostics,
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
            input_config: *input_config,
            player_count: input_config.player_count(),
            players: PlayerInputSet::empty_for_host_config(input_config),
            keyboard: KeyboardInput::new(input_config),
            gamepad: HostControllerInput::new(input_config),
            gamepad_diagnostics: BrowserGamepadDiagnostics::default(),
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
        self.sample_into(&mut inputs);
        inputs
    }

    fn sample_into(&mut self, out: &mut SampledInputs) {
        self.gamepad.begin_frame();
        poll_gamepads_for_frame(
            self.player_count,
            &mut self.gamepad,
            &mut self.gamepad_diagnostics,
        );
        self.write_player_snapshots_from_current_inputs(out);
        self.gamepad.advance_frame();
    }

    #[cfg(test)]
    fn sample_with_synthetic_gamepads(
        &mut self,
        gamepads: &[Option<SyntheticGamepad>],
    ) -> SampledInputs {
        let mut inputs = SampledInputs::empty_for_host_config(&self.input_config);
        self.gamepad.begin_frame();
        poll_synthetic_gamepads_for_frame(
            gamepads,
            self.player_count,
            &mut self.gamepad,
            &mut self.gamepad_diagnostics,
        );
        self.write_player_snapshots_from_current_inputs(&mut inputs);
        self.gamepad.advance_frame();
        inputs
    }

    #[cfg(test)]
    fn sample_with_gamepad_frames(
        &mut self,
        frames: &[(usize, HostControllerFrame)],
    ) -> SampledInputs {
        let mut inputs = SampledInputs::empty_for_host_config(&self.input_config);
        self.gamepad.begin_frame();
        for &(slot, frame) in frames {
            self.gamepad
                .set_slot_frame(HostControllerSlot::from_index(slot), frame);
        }
        self.write_player_snapshots_from_current_inputs(&mut inputs);
        self.gamepad.advance_frame();
        inputs
    }

    fn write_player_snapshots_from_current_inputs(&mut self, out: &mut SampledInputs) {
        let system = SystemInputSnapshot::from_buttons_for_host(
            self.button(PortableControl::System(SystemButton::Back)),
            self.button(PortableControl::System(SystemButton::Menu)),
        );

        self.players.reset_to_empty_for_host(&self.input_config);
        for player_index in 0..self.player_count {
            let player_id = PlayerId::from_index(player_index);
            let player_button_states = PLAYER_BUTTONS.map(|button| {
                let keyboard_previous = self.keyboard.previous_down(PortableControl::Player {
                    player: player_id,
                    button,
                });
                let keyboard_current = self.keyboard.current_down(PortableControl::Player {
                    player: player_id,
                    button,
                });
                let gamepad_previous = self.gamepad.previous_down(player_id, button);
                let gamepad_current = self.gamepad.current_down(player_id, button);
                (
                    button,
                    ButtonState::from_down_transition(
                        keyboard_previous || gamepad_previous,
                        keyboard_current || gamepad_current,
                    ),
                )
            });
            if let Some(player) = self.players.player_mut_for_host(player_id) {
                for (button, state) in player_button_states {
                    player.set_button_for_host(button, state);
                }
            }
        }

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

        self.keyboard.advance_frame();
        self.previous_pointer_down = self.pointer_down;
        self.previous_pointer_position = pointer_position;

        out.set_raw_snapshots_for_host(
            system,
            &self.players,
            pointer,
            TextInputSnapshot::empty_for_host(),
        );
    }

    fn button(&self, control: PortableControl) -> ButtonState {
        self.keyboard.button(control)
    }

    fn handle_key_down(&mut self, key: KeyboardKey, repeat: bool) -> bool {
        self.keyboard.handle_key_down(key, repeat)
    }

    fn handle_key_up(&mut self, key: KeyboardKey) -> bool {
        self.keyboard.handle_key_up(key)
    }

    fn invalidate_held_inputs(&mut self) -> Option<i32> {
        let active_pointer_id = self.active_pointer_id;
        self.keyboard.invalidate_held_keys();
        self.gamepad.invalidate_current();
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
