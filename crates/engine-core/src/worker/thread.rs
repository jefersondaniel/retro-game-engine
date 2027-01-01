//! One OS thread per worker, for native desktop, Android, iOS, and libretro.
//!
//! Messages move as typed values through `mpsc` channels; nothing is encoded.
//! A thread blocks on its inbox, so idle workers cost no CPU. Stopping a
//! worker drops its inbox sender. The receiver can drain queued messages
//! before it sees the disconnect. `shutdown` waits for thread exits because
//! libretro frontends may
//! unload the core's code after `retro_unload_game`, and a thread still
//! running it would crash the frontend.

use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread::{Builder, JoinHandle};
use std::time::{Duration, Instant};

use super::executor::{LinkEvent, Payload, PayloadKind, WorkerExecutor, WorkerLink};
use super::registry::WorkerRegistry;

#[doc(hidden)]
pub struct ThreadExecutor {
    registry: Arc<WorkerRegistry>,
    threads: Vec<JoinHandle<()>>,
}

impl ThreadExecutor {
    pub fn new(registry: Arc<WorkerRegistry>) -> Self {
        Self {
            registry,
            threads: Vec::new(),
        }
    }
}

impl WorkerExecutor for ThreadExecutor {
    fn payload_kind(&self) -> PayloadKind {
        PayloadKind::Value
    }

    fn runs_in_background(&self) -> bool {
        true
    }

    fn spawn(&mut self, name: &'static str, start: Payload) -> anyhow::Result<Box<dyn WorkerLink>> {
        let (inbox, inbox_rx) = channel();
        let (events_tx, events) = channel();
        let registry = Arc::clone(&self.registry);
        let thread = Builder::new()
            .name(format!("engine-worker-{name}"))
            .spawn(move || run_worker(&registry, name, start, inbox_rx, events_tx))?;
        self.threads.push(thread);
        Ok(Box::new(ThreadLink {
            inbox: Some(inbox),
            events,
        }))
    }

    fn pump(&mut self) {
        // Finished threads have nothing left to join.
        self.threads.retain(|thread| !thread.is_finished());
    }

    fn shutdown(&mut self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        while self.threads.iter().any(|thread| !thread.is_finished()) {
            if Instant::now() >= deadline {
                // Unfinished threads stay detached; the caller reports it.
                self.threads.retain(|thread| !thread.is_finished());
                return false;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
        true
    }
}

fn run_worker(
    registry: &WorkerRegistry,
    name: &'static str,
    start: Payload,
    inbox: Receiver<Payload>,
    events: Sender<LinkEvent>,
) {
    // The game may have dropped the handle. Ignore errors sending replies
    // while the receiver finishes any queued work.
    let mut instance = match registry.start(name, start) {
        Ok((instance, outputs)) => {
            let _ = events.send(LinkEvent::Started);
            for output in outputs {
                let _ = events.send(LinkEvent::Output(output));
            }
            instance
        }
        Err(reason) => {
            let _ = events.send(LinkEvent::Failed(reason));
            return;
        }
    };
    while let Ok(message) = inbox.recv() {
        match instance.receive(message) {
            Ok(outputs) => {
                for output in outputs {
                    let _ = events.send(LinkEvent::Output(output));
                }
                let _ = events.send(LinkEvent::Handled);
            }
            Err(reason) => {
                let _ = events.send(LinkEvent::Failed(reason));
                return;
            }
        }
    }
}

struct ThreadLink {
    inbox: Option<Sender<Payload>>,
    events: Receiver<LinkEvent>,
}

impl WorkerLink for ThreadLink {
    fn send(&mut self, message: Payload) {
        if let Some(inbox) = &self.inbox {
            let _ = inbox.send(message);
        }
    }

    fn poll(&mut self, events: &mut Vec<LinkEvent>) {
        events.extend(self.events.try_iter());
    }

    fn stop(&mut self) {
        self.inbox = None;
    }
}
