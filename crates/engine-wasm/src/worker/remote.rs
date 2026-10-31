//! The inside of an engine Web Worker: start the registered worker by name
//! and answer each message the page posts.
//!
//! This runs in the worker's own copy of the game, so it builds the registry
//! from `Game::workers` again. Panics abort the wasm instance; the panic hook
//! reports them as `FAILED` first so the game sees the panic message.

use std::cell::RefCell;

use engine_core::host::{Payload, WorkerInstance};
use engine_core::{Game, WorkerRegistry};
use js_sys::{Array, ArrayBuffer, Uint8Array};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{DedicatedWorkerGlobalScope, MessageEvent};

use super::{FAILED, HANDLED, STARTED};

thread_local! {
    static INSTANCE: RefCell<Option<WorkerInstance>> = const { RefCell::new(None) };
}

/// Called by the bootstrap in `bridge.js` once the module is instantiated.
pub fn worker_main<G: Game>(name: String, start: JsValue) {
    let scope: DedicatedWorkerGlobalScope = js_sys::global().unchecked_into();
    crate::logging::install();
    std::panic::set_hook(Box::new(|info| {
        post_failure(&info.to_string());
    }));

    let started = WorkerRegistry::for_game::<G>()
        .map_err(|error| error.to_string())
        .and_then(|registry| registry.start(&name, Payload::Bytes(bytes(&start))));
    match started {
        Ok((instance, outputs)) => {
            post(STARTED, outputs);
            INSTANCE.with(|slot| *slot.borrow_mut() = Some(instance));
        }
        Err(reason) => return post_failure(&reason),
    }

    // The worker lives until the page terminates it, so the handler is
    // deliberately leaked.
    let on_message = Closure::<dyn FnMut(MessageEvent)>::new(|event: MessageEvent| {
        let message = Payload::Bytes(bytes(&event.data()));
        let result = INSTANCE.with(|slot| slot.borrow_mut().as_mut().map(|i| i.receive(message)));
        match result {
            Some(Ok(outputs)) => post(HANDLED, outputs),
            Some(Err(reason)) => {
                INSTANCE.with(|slot| slot.borrow_mut().take());
                post_failure(&reason);
            }
            None => {}
        }
    });
    scope.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
    on_message.forget();
}

fn bytes(buffer: &JsValue) -> Vec<u8> {
    Uint8Array::new(buffer).to_vec()
}

fn post(kind: u32, outputs: Vec<Payload>) {
    let message = Array::of1(&kind.into());
    let transfer = Array::new();
    for output in outputs {
        let Payload::Bytes(output) = output else {
            continue;
        };
        let buffer: ArrayBuffer = Uint8Array::from(&output[..]).buffer();
        message.push(&buffer);
        transfer.push(&buffer);
    }
    let scope: DedicatedWorkerGlobalScope = js_sys::global().unchecked_into();
    let _ = scope.post_message_with_transfer(&message, &transfer);
}

fn post_failure(reason: &str) {
    let message = Array::of2(&FAILED.into(), &reason.into());
    let scope: DedicatedWorkerGlobalScope = js_sys::global().unchecked_into();
    let _ = scope.post_message(&message);
}
