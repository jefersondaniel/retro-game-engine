//! Runs workers on the game thread, inside `Workers::pump`.
//!
//! This is the web fallback when a Web Worker cannot be created and the
//! executor behind `Workers::inline` for tests. Each pump starts new workers
//! and handles every message queued before it, so a message sent during frame
//! N is answered in frame N+1, like a fast thread. Messages are always encoded
//! to bytes, exactly as for a Web Worker, so encoding mistakes show up in
//! `cargo test`. A slow `receive` delays the frame here; nothing can preempt it.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::{Rc, Weak};
use std::sync::Arc;

use super::executor::{LinkEvent, Payload, PayloadKind, WorkerExecutor, WorkerLink};
use super::registry::{WorkerInstance, WorkerRegistry};

#[doc(hidden)]
pub struct InlineExecutor {
    registry: Arc<WorkerRegistry>,
    workers: Vec<Weak<RefCell<InlineWorker>>>,
}

impl InlineExecutor {
    pub fn new(registry: Arc<WorkerRegistry>) -> Self {
        Self {
            registry,
            workers: Vec::new(),
        }
    }
}

struct InlineWorker {
    name: &'static str,
    start: Option<Payload>,
    instance: Option<WorkerInstance>,
    inbox: VecDeque<Payload>,
    events: Vec<LinkEvent>,
    stopped: bool,
}

impl InlineWorker {
    fn run(&mut self, registry: &WorkerRegistry) {
        if self.stopped {
            return;
        }
        if let Some(start) = self.start.take() {
            match registry.start(self.name, start) {
                Ok((instance, outputs)) => {
                    self.instance = Some(instance);
                    self.events.push(LinkEvent::Started);
                    self.events
                        .extend(outputs.into_iter().map(LinkEvent::Output));
                }
                Err(reason) => return self.fail(reason),
            }
        }
        // Only messages queued before this pump; replies sent in response
        // cannot feed back into the same pump.
        for _ in 0..self.inbox.len() {
            let (Some(message), Some(instance)) = (self.inbox.pop_front(), self.instance.as_mut())
            else {
                return;
            };
            match instance.receive(message) {
                Ok(outputs) => {
                    self.events
                        .extend(outputs.into_iter().map(LinkEvent::Output));
                    self.events.push(LinkEvent::Handled);
                }
                Err(reason) => return self.fail(reason),
            }
        }
    }

    fn fail(&mut self, reason: String) {
        self.events.push(LinkEvent::Failed(reason));
        self.stop();
    }

    fn stop(&mut self) {
        self.stopped = true;
        self.start = None;
        self.instance = None;
        self.inbox.clear();
    }
}

impl WorkerExecutor for InlineExecutor {
    fn payload_kind(&self) -> PayloadKind {
        PayloadKind::Bytes
    }

    fn runs_in_background(&self) -> bool {
        false
    }

    fn spawn(&mut self, name: &'static str, start: Payload) -> anyhow::Result<Box<dyn WorkerLink>> {
        let worker = Rc::new(RefCell::new(InlineWorker {
            name,
            start: Some(start),
            instance: None,
            inbox: VecDeque::new(),
            events: Vec::new(),
            stopped: false,
        }));
        self.workers.push(Rc::downgrade(&worker));
        Ok(Box::new(InlineLink { worker }))
    }

    fn pump(&mut self) {
        let registry = &self.registry;
        self.workers.retain(|worker| {
            let Some(worker) = worker.upgrade() else {
                return false;
            };
            worker.borrow_mut().run(registry);
            true
        });
    }
}

struct InlineLink {
    worker: Rc<RefCell<InlineWorker>>,
}

impl WorkerLink for InlineLink {
    fn send(&mut self, message: Payload) {
        let mut worker = self.worker.borrow_mut();
        if !worker.stopped {
            worker.inbox.push_back(message);
        }
    }

    fn poll(&mut self, events: &mut Vec<LinkEvent>) {
        events.append(&mut self.worker.borrow_mut().events);
    }

    fn stop(&mut self) {
        self.worker.borrow_mut().stop();
    }
}
