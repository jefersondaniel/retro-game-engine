//! Browser input collection for the wasm host runner.
//!
//! DOM keyboard and pointer events are translated into the framework's portable
//! input snapshots. Listener closures are retained by `BrowserInput`; dropping
//! them would unregister browser callbacks.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use engine_core::{
    ButtonState, PlayerButton, PlayerInputSet, PlayerInputSnapshot, PointerInputSnapshot,
    PortableControl, SampledInputs, SystemButton, SystemInputSnapshot, TextInputSnapshot,
    PLAYER_SLOTS,
};
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::JsCast;
use web_sys::{Event, EventTarget, HtmlCanvasElement, HtmlElement, KeyboardEvent, PointerEvent};

use crate::audio::WebAudioUnlock;
use crate::browser::js_error;

pub(crate) struct BrowserInput {
    state: Rc<RefCell<BrowserInputState>>,
    _audio_unlock: WebAudioUnlock,
    _listeners: Vec<Closure<dyn FnMut(Event)>>,
}

impl BrowserInput {
    pub(crate) fn new(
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

        listeners.push(add_event_listener(&target, "blur", {
            let state = Rc::clone(&state);
            move |_| state.borrow_mut().invalidate_held_inputs()
        })?);

        if let Some(document) = web_sys::window().and_then(|window| window.document()) {
            let document_target: EventTarget = document.clone().unchecked_into();
            listeners.push(add_event_listener(&document_target, "visibilitychange", {
                let state = Rc::clone(&state);
                move |_| {
                    if document.hidden() {
                        state.borrow_mut().invalidate_held_inputs();
                    }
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

    pub(crate) fn sample_inputs(&mut self) -> SampledInputs {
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

    fn invalidate_held_inputs(&mut self) {
        self.controls_down.clear();
        self.pointer_down = false;
        self.pointer_inside = false;
        self.pointer_position = None;
        self.active_pointer_id = None;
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

    #[test]
    fn invalidated_held_inputs_emit_one_release_edge() {
        let mut state = BrowserInputState::default();
        let control = key_control("Space").expect("space mapping");
        state.controls_down.insert(control);
        state.pointer_down = true;
        state.pointer_inside = true;
        state.pointer_position = Some((10.0, 20.0));
        let pressed = state.sample();
        assert!(pressed.players().player0().action_south().pressed());
        assert!(pressed.pointer().primary().pressed());

        state.invalidate_held_inputs();
        let released = state.sample();
        assert!(released.players().player0().action_south().released());
        assert!(released.pointer().primary().released());

        let idle = state.sample();
        assert!(!idle.players().player0().action_south().released());
        assert!(!idle.pointer().primary().released());
    }
}
