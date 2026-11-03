//! Browser `HostEffect::SetKeepScreenOn`, through the Screen Wake Lock API.
//!
//! The API exists only on secure pages (HTTPS or localhost) of browsers that
//! support it, and a browser may refuse a request, for example in an iframe
//! without `allow="screen-wake-lock"`, on low battery, or before the player
//! has interacted. All of that is logged once and the page follows the device's
//! idle timeout. A refused request is retried on the player's next key or
//! pointer press.
//!
//! The browser releases the lock whenever the page is hidden and does not
//! restore it, so this keeps what the game asked for and requests a new lock
//! each time the page becomes visible again. `navigator.wakeLock` needs
//! `web_sys_unstable_apis` in web-sys, which every game crate would have to
//! pass as a compiler flag, so the few calls are bound here instead.

use std::cell::RefCell;
use std::rc::Rc;

use js_sys::{Promise, Reflect};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{Document, EventTarget};

use super::{js_error, EventListener, UserGestures};

const RETRY_WAKE_LOCK: &str = "wake-lock";

#[wasm_bindgen]
extern "C" {
    type WakeLock;
    #[wasm_bindgen(method, catch)]
    fn request(this: &WakeLock, kind: &str) -> Result<Promise, JsValue>;

    type WakeLockSentinel;
    #[wasm_bindgen(method, getter)]
    fn released(this: &WakeLockSentinel) -> bool;
    #[wasm_bindgen(method)]
    fn release(this: &WakeLockSentinel) -> Promise;
}

#[derive(Default)]
struct State {
    /// What the game asked for; survives the page being hidden.
    wanted: bool,
    sentinel: Option<WakeLockSentinel>,
    /// A request is on its way, so another must not start.
    requesting: bool,
    warned: bool,
}

#[derive(Clone)]
struct Shared {
    state: Rc<RefCell<State>>,
    gestures: UserGestures,
}

pub(crate) struct ScreenWakeLock {
    shared: Shared,
    _visibility: Option<EventListener>,
}

impl ScreenWakeLock {
    pub(crate) fn new(gestures: UserGestures) -> anyhow::Result<Self> {
        let shared = Shared {
            state: Rc::default(),
            gestures,
        };
        let document = web_sys::window().and_then(|window| window.document());
        let visibility = document
            .map(|document| listen_for_visibility(document, shared.clone()))
            .transpose()?;
        Ok(Self {
            shared,
            _visibility: visibility,
        })
    }

    pub(crate) fn set(&self, on: bool) {
        let mut state = self.shared.state.borrow_mut();
        if state.wanted == on {
            return;
        }
        state.wanted = on;
        if !on {
            self.shared.gestures.cancel(RETRY_WAKE_LOCK);
            if let Some(sentinel) = state.sentinel.take() {
                let _ = sentinel.release();
            }
            return;
        }
        drop(state);
        self.shared.acquire();
    }
}

fn listen_for_visibility(document: Document, shared: Shared) -> anyhow::Result<EventListener> {
    let target: EventTarget = document.clone().unchecked_into();
    EventListener::new(&target, "visibilitychange", move |_event| {
        if !document.hidden() {
            shared.acquire();
        }
    })
}

impl Shared {
    /// Request a lock if the game wants one and none is held or on its way.
    fn acquire(&self) {
        {
            let mut state = self.state.borrow_mut();
            if state
                .sentinel
                .as_ref()
                .is_some_and(WakeLockSentinel::released)
            {
                state.sentinel = None;
            }
            if !state.wanted || state.sentinel.is_some() || state.requesting {
                return;
            }
        }
        let Some(wake_lock) = navigator_wake_lock() else {
            self.warn_once("this browser or an insecure (non-HTTPS) page has no wake lock");
            return;
        };
        let request = match wake_lock.request("screen") {
            Ok(promise) => promise,
            Err(error) => {
                self.refused(error);
                return;
            }
        };
        self.state.borrow_mut().requesting = true;
        let shared = self.clone();
        spawn_local(async move {
            let result = JsFuture::from(request).await;
            shared.state.borrow_mut().requesting = false;
            match result {
                Ok(sentinel) => shared.received(sentinel.unchecked_into()),
                Err(error) => shared.refused(error),
            }
        });
    }

    fn received(&self, sentinel: WakeLockSentinel) {
        let mut state = self.state.borrow_mut();
        if state.wanted {
            state.sentinel = Some(sentinel);
        } else {
            // The game changed its mind while the request was on its way.
            let _ = sentinel.release();
        }
    }

    fn refused(&self, error: JsValue) {
        if !self.state.borrow().wanted {
            return;
        }
        self.warn_once(&format!("{:#}", js_error("the browser refused", error)));
        let shared = self.clone();
        self.gestures
            .defer(RETRY_WAKE_LOCK, move || shared.acquire());
    }

    fn warn_once(&self, reason: &str) {
        let mut state = self.state.borrow_mut();
        if !state.warned {
            state.warned = true;
            engine_core::log::warn!(
                "could not keep the screen on: {reason}; it will follow the idle timeout"
            );
        }
    }
}

/// `navigator.wakeLock`, which is undefined where the API is unavailable.
fn navigator_wake_lock() -> Option<WakeLock> {
    let navigator = web_sys::window()?.navigator();
    let wake_lock = Reflect::get(&navigator, &"wakeLock".into()).ok()?;
    (!wake_lock.is_undefined()).then(|| wake_lock.unchecked_into())
}
