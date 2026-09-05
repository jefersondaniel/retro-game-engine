//! Scoped DOM event subscriptions for browser-owned runtime components.
//!
//! Each subscription keeps its callback alive and unregisters it before dropping
//! that callback, including when later startup work fails. Resize observers and
//! audio source nodes have separate teardown in their owning modules.

use wasm_bindgen::{closure::Closure, JsCast};
use web_sys::{Event, EventTarget};

use super::js_error;

pub(crate) struct EventListener {
    target: EventTarget,
    name: &'static str,
    callback: Closure<dyn FnMut(Event)>,
}

impl EventListener {
    pub(crate) fn new(
        target: &EventTarget,
        name: &'static str,
        handler: impl FnMut(Event) + 'static,
    ) -> anyhow::Result<Self> {
        let callback = Closure::wrap(Box::new(handler) as Box<dyn FnMut(Event)>);
        target
            .add_event_listener_with_callback(name, callback.as_ref().unchecked_ref())
            .map_err(|error| js_error("failed to register browser event listener", error))?;
        Ok(Self {
            target: target.clone(),
            name,
            callback,
        })
    }
}

impl Drop for EventListener {
    fn drop(&mut self) {
        let _ = self
            .target
            .remove_event_listener_with_callback(self.name, self.callback.as_ref().unchecked_ref());
    }
}
