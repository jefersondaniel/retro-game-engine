//! Web Worker executor for `ctx.workers` (ADR 0022).
//!
//! Each engine worker is a module Web Worker that loads its own copy of the
//! game from the page's compiled `WebAssembly.Module` (see `worker/bridge.js`)
//! and starts the registered worker by name in `worker/remote.rs`. The two
//! sides share no memory: messages are postcard bytes in transferred
//! `ArrayBuffer`s, so each message is copied once out of one wasm memory and
//! once into the other.
//!
//! Messages sent before the worker reports that it started wait here, so a
//! worker that fails to boot (blocked by a content security policy, an
//! unexpected glue layout) can be replaced by the inline
//! executor without losing them. After one boot failure every later worker
//! runs inline, and `Workers::run_in_background` answers `false` from then on,
//! for a game that would rather stop than run its workers in its frames.
//! `#[wasm_bindgen(start)]` also runs inside each worker;
//! `crate::run` returns early there.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use engine_core::host::{
    InlineExecutor, LinkEvent, Payload, PayloadKind, WorkerExecutor, WorkerLink,
};
use engine_core::WorkerRegistry;
use js_sys::{Array, ArrayBuffer, Uint8Array};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{ErrorEvent, Event, MessageEvent, Worker};

use crate::diagnostics::Diagnostics;

pub(crate) mod remote;

#[wasm_bindgen(module = "/src/worker/bridge.js")]
extern "C" {
    /// Returns why Web Workers are unavailable, or nothing when ready.
    fn engine_worker_setup() -> Option<String>;
    #[wasm_bindgen(catch)]
    fn engine_worker_spawn(
        module: &JsValue,
        name: &str,
        start: &ArrayBuffer,
    ) -> Result<Worker, JsValue>;
    pub(crate) fn engine_in_worker() -> bool;
}

// Message kinds from the worker: `[kind, ...]`. Started and handled carry
// the replies produced by that step as `ArrayBuffer`s.
pub(crate) const STARTED: u32 = 0;
pub(crate) const HANDLED: u32 = 1;
pub(crate) const FAILED: u32 = 2;
/// Sent by the bootstrap when the glue or module could not load.
const BOOT_FAILED: u32 = 3;

pub(crate) struct WebWorkerExecutor {
    /// Set after the first boot failure, or at startup when Web Workers
    /// cannot work at all; every spawn then runs inline.
    inline_only: Rc<Cell<bool>>,
    inline: Rc<RefCell<InlineExecutor>>,
    diagnostics: Diagnostics,
}

impl WebWorkerExecutor {
    pub(crate) fn new(registry: Arc<WorkerRegistry>, diagnostics: Diagnostics) -> Self {
        let inline_only = Rc::new(Cell::new(false));
        if let Some(reason) = engine_worker_setup() {
            diagnostics.workers_run_inline(&reason);
            inline_only.set(true);
        }
        Self {
            inline_only,
            inline: Rc::new(RefCell::new(InlineExecutor::new(registry))),
            diagnostics,
        }
    }

    /// Becomes `true` once workers run inline, at startup or after a boot
    /// failure.
    pub(crate) fn inline_only(&self) -> Rc<Cell<bool>> {
        Rc::clone(&self.inline_only)
    }

    fn fall_back(&self, reason: &str) {
        if !self.inline_only.replace(true) {
            self.diagnostics.workers_run_inline(reason);
        }
    }
}

impl WorkerExecutor for WebWorkerExecutor {
    fn payload_kind(&self) -> PayloadKind {
        PayloadKind::Bytes
    }

    fn runs_in_background(&self) -> bool {
        !self.inline_only.get()
    }

    fn spawn(&mut self, name: &'static str, start: Payload) -> anyhow::Result<Box<dyn WorkerLink>> {
        if self.inline_only.get() {
            return self.inline.borrow_mut().spawn(name, start);
        }
        let Payload::Bytes(start) = start else {
            anyhow::bail!("web workers take encoded messages");
        };
        match WebWorkerLink::spawn(name, &start) {
            Ok(link) => Ok(Box::new(BootingLink {
                name,
                start: Some(start),
                link: Some(link),
                queued: Vec::new(),
                fallback: None,
                inline: Rc::clone(&self.inline),
                inline_only: Rc::clone(&self.inline_only),
                diagnostics: self.diagnostics.clone(),
            })),
            Err(reason) => {
                self.fall_back(&reason);
                self.inline.borrow_mut().spawn(name, Payload::Bytes(start))
            }
        }
    }

    fn pump(&mut self) {
        self.inline.borrow_mut().pump();
    }
}

/// What a worker reported, shared with its `onmessage` and `onerror`.
#[derive(Default)]
struct Inbox {
    events: Vec<LinkEvent>,
    started: bool,
    /// No events follow a failure.
    done: bool,
    boot_failure: Option<String>,
}

struct WebWorkerLink {
    worker: Worker,
    inbox: Rc<RefCell<Inbox>>,
    _on_message: Closure<dyn FnMut(MessageEvent)>,
    _on_error: Closure<dyn FnMut(Event)>,
}

impl WebWorkerLink {
    fn spawn(name: &str, start: &[u8]) -> Result<Self, String> {
        let worker = engine_worker_spawn(&wasm_bindgen::module(), name, &to_buffer(start))
            .map_err(|error| format!("could not create a Web Worker: {error:?}"))?;
        let inbox = Rc::new(RefCell::new(Inbox::default()));

        // Read everything from JavaScript before borrowing the inbox: a JS
        // exception thrown while a borrow is held would leave it borrowed.
        let messages = Rc::clone(&inbox);
        let on_message = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
            let report = Report::parse(&Array::from(&event.data()));
            report.apply(&mut messages.borrow_mut());
        });
        let errors = Rc::clone(&inbox);
        let on_error = Closure::<dyn FnMut(Event)>::new(move |event: Event| {
            // Script errors are `ErrorEvent`s; a blocked or missing worker
            // script fires a plain `Event` without a message.
            let reason = event
                .dyn_ref::<ErrorEvent>()
                .map(ErrorEvent::message)
                .filter(|message| !message.is_empty())
                .map(|message| format!("worker error: {message}"))
                .unwrap_or_else(|| "the browser could not load the worker script".to_owned());
            event.prevent_default();
            let mut inbox = errors.borrow_mut();
            if inbox.done {
                // The panic hook already reported this as `FAILED`.
            } else if inbox.started {
                inbox.done = true;
                inbox.events.push(LinkEvent::Failed(reason));
            } else {
                inbox.boot_failure.get_or_insert(reason);
            }
        });
        worker.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
        worker.set_onerror(Some(on_error.as_ref().unchecked_ref()));
        Ok(Self {
            worker,
            inbox,
            _on_message: on_message,
            _on_error: on_error,
        })
    }

    fn post(&self, message: &[u8]) {
        let buffer = to_buffer(message);
        // A worker that already stopped ignores messages; failures surface as
        // `FAILED` or an error event instead.
        let _ = self
            .worker
            .post_message_with_transfer(&buffer, &Array::of1(&buffer));
    }
}

impl Drop for WebWorkerLink {
    fn drop(&mut self) {
        self.worker.set_onmessage(None);
        self.worker.set_onerror(None);
        self.worker.terminate();
    }
}

/// One message from a worker, read out of JavaScript.
enum Report {
    Started(Vec<Payload>),
    Handled(Vec<Payload>),
    Failed(String),
    BootFailed(String),
}

impl Report {
    fn parse(data: &Array) -> Self {
        let kind = data.get(0).as_f64().map_or(u32::MAX, |kind| kind as u32);
        let replies = || {
            data.iter()
                .skip(1)
                .map(|buffer| Payload::Bytes(Uint8Array::new(&buffer).to_vec()))
                .collect()
        };
        let reason = || data.get(1).as_string().unwrap_or_default();
        match kind {
            STARTED => Self::Started(replies()),
            HANDLED => Self::Handled(replies()),
            FAILED => Self::Failed(reason()),
            BOOT_FAILED => Self::BootFailed(reason()),
            _ => Self::Failed(format!("unexpected worker message kind {kind}")),
        }
    }

    fn apply(self, inbox: &mut Inbox) {
        if inbox.done {
            return;
        }
        match self {
            Self::Started(replies) => {
                inbox.started = true;
                inbox.events.push(LinkEvent::Started);
                inbox
                    .events
                    .extend(replies.into_iter().map(LinkEvent::Output));
            }
            Self::Handled(replies) => {
                inbox
                    .events
                    .extend(replies.into_iter().map(LinkEvent::Output));
                inbox.events.push(LinkEvent::Handled);
            }
            Self::Failed(reason) => {
                inbox.done = true;
                inbox.events.push(LinkEvent::Failed(reason));
            }
            Self::BootFailed(reason) => {
                inbox.boot_failure.get_or_insert(reason);
            }
        }
    }
}

fn to_buffer(bytes: &[u8]) -> ArrayBuffer {
    Uint8Array::from(bytes).buffer()
}

/// A Web Worker link that holds messages until the worker has started, and
/// moves to the inline executor if it never boots.
struct BootingLink {
    name: &'static str,
    /// Kept until the worker starts, for the inline replacement.
    start: Option<Vec<u8>>,
    link: Option<WebWorkerLink>,
    queued: Vec<Vec<u8>>,
    fallback: Option<Box<dyn WorkerLink>>,
    inline: Rc<RefCell<InlineExecutor>>,
    inline_only: Rc<Cell<bool>>,
    diagnostics: Diagnostics,
}

impl BootingLink {
    fn replace_with_inline(&mut self, reason: &str) {
        self.link = None;
        if !self.inline_only.replace(true) {
            self.diagnostics.workers_run_inline(reason);
        }
        let start = self.start.take().unwrap_or_default();
        // The inline executor never fails to spawn.
        if let Ok(mut fallback) = self
            .inline
            .borrow_mut()
            .spawn(self.name, Payload::Bytes(start))
        {
            for message in self.queued.drain(..) {
                fallback.send(Payload::Bytes(message));
            }
            self.fallback = Some(fallback);
        }
    }
}

impl WorkerLink for BootingLink {
    fn send(&mut self, message: Payload) {
        if let Some(fallback) = &mut self.fallback {
            return fallback.send(message);
        }
        let (Payload::Bytes(message), Some(link)) = (message, &self.link) else {
            return;
        };
        // Queued messages go first; `poll` flushes them once it sees the
        // start, so a message sent in between must wait behind them.
        if link.inbox.borrow().started && self.queued.is_empty() {
            link.post(&message);
        } else {
            self.queued.push(message);
        }
    }

    fn poll(&mut self, events: &mut Vec<LinkEvent>) {
        if let Some(fallback) = &mut self.fallback {
            return fallback.poll(events);
        }
        let Some(link) = &self.link else {
            return;
        };
        let boot_failure = link.inbox.borrow_mut().boot_failure.take();
        if let Some(reason) = boot_failure {
            return self.replace_with_inline(&reason);
        }
        let started = {
            let mut inbox = link.inbox.borrow_mut();
            events.append(&mut inbox.events);
            inbox.started
        };
        if started {
            self.start = None;
            for message in self.queued.drain(..) {
                link.post(&message);
            }
        }
    }

    fn stop(&mut self) {
        self.link = None;
        self.queued.clear();
        if let Some(fallback) = &mut self.fallback {
            fallback.stop();
        }
    }
}
