//! Browser rumble through the Gamepad haptics API.
//!
//! `gamepad.vibrationActuator.playEffect("dual-rumble", params)` drives both
//! motors with their own magnitude in `0.0..=1.0` for a duration in
//! milliseconds, replacing any effect playing; `reset()` stops it. Chromium
//! browsers have it; Firefox has no `vibrationActuator`, so its pads report
//! no rumble and requests do nothing. Chromium refuses effects longer than
//! 5000 ms, which is where `MAX_RUMBLE_DURATION` comes from, and gives no
//! actuator for a pad it cannot rumble.
//!
//! `web-sys` binds the actuator only under `web_sys_unstable_apis`, which every
//! game crate would have to pass as a compiler flag, so the two calls are
//! bound here, and the actuator is read by name. The effect's parameter object
//! and the property names are made once and reused; `playEffect` reads the
//! parameters when called. Each call returns a promise that rejects if the
//! pad fails; one closure, also made once, keeps those failures off the
//! console.

use engine_core::host::rumble::take_requests;
#[cfg(target_arch = "wasm32")]
use engine_core::host::rumble::whole_millis;
#[cfg(target_arch = "wasm32")]
use engine_core::host::rumble::RumbleRequest;
use engine_core::Rumble;
#[cfg(target_arch = "wasm32")]
use js_sys::{Object, Promise, Reflect};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::{prelude::*, JsCast};
#[cfg(target_arch = "wasm32")]
use web_sys::Gamepad;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
extern "C" {
    type VibrationActuator;
    #[wasm_bindgen(method, catch, js_name = playEffect)]
    fn play_effect(
        this: &VibrationActuator,
        kind: &str,
        params: &Object,
    ) -> Result<Promise, JsValue>;
    #[wasm_bindgen(method, catch)]
    fn reset(this: &VibrationActuator) -> Result<Promise, JsValue>;
}

/// The effect type every actuator with two motors plays.
#[cfg(target_arch = "wasm32")]
const DUAL_RUMBLE: &str = "dual-rumble";

#[cfg(target_arch = "wasm32")]
pub(super) struct GamepadRumble {
    actuator_key: JsValue,
    duration_key: JsValue,
    strong_key: JsValue,
    weak_key: JsValue,
    params: Object,
    ignore_failure: Closure<dyn FnMut(JsValue)>,
}

#[cfg(target_arch = "wasm32")]
impl GamepadRumble {
    pub(super) fn new() -> Self {
        let params = Object::new();
        let _ = Reflect::set(&params, &"startDelay".into(), &0.0.into());
        Self {
            actuator_key: "vibrationActuator".into(),
            duration_key: "duration".into(),
            strong_key: "strongMagnitude".into(),
            weak_key: "weakMagnitude".into(),
            params,
            ignore_failure: Closure::new(|_| {}),
        }
    }

    /// True when the pad can rumble.
    pub(super) fn supports(&self, gamepad: &Gamepad) -> bool {
        self.actuator(gamepad).is_some()
    }

    fn actuator(&self, gamepad: &Gamepad) -> Option<VibrationActuator> {
        Reflect::get(gamepad, &self.actuator_key)
            .ok()
            .filter(|actuator| actuator.is_object())
            .map(JsCast::unchecked_into)
    }

    /// Apply the frame's requests. Slot N is `getGamepads()[N]`, as for input.
    pub(super) fn apply(&mut self, rumble: &mut Rumble) {
        let mut requests = take_requests(rumble).peekable();
        if requests.peek().is_none() {
            return;
        }
        let Some(gamepads) =
            crate::browser::with_navigator(|navigator| navigator.get_gamepads().ok()).flatten()
        else {
            requests.for_each(drop);
            return;
        };
        for (slot, request) in requests {
            let actuator = gamepads
                .get(slot.index() as u32)
                .dyn_into::<Gamepad>()
                .ok()
                .and_then(|gamepad| self.actuator(&gamepad));
            let Some(actuator) = actuator else {
                continue;
            };
            let sent = match request {
                RumbleRequest::Stop => actuator.reset(),
                RumbleRequest::Play(effect) => {
                    let millis = f64::from(whole_millis(effect.duration()));
                    let _ = Reflect::set(&self.params, &self.duration_key, &millis.into());
                    let _ = Reflect::set(
                        &self.params,
                        &self.strong_key,
                        &f64::from(effect.strong()).into(),
                    );
                    let _ = Reflect::set(
                        &self.params,
                        &self.weak_key,
                        &f64::from(effect.weak()).into(),
                    );
                    actuator.play_effect(DUAL_RUMBLE, &self.params)
                }
            };
            if let Ok(promise) = sent {
                let _ = promise.catch(&self.ignore_failure);
            }
        }
    }
}

/// Outside a browser (the crate's native tests) there are no pads.
#[cfg(not(target_arch = "wasm32"))]
pub(super) struct GamepadRumble;

#[cfg(not(target_arch = "wasm32"))]
impl GamepadRumble {
    pub(super) fn new() -> Self {
        Self
    }

    pub(super) fn apply(&mut self, rumble: &mut Rumble) {
        take_requests(rumble).for_each(drop);
    }
}
