//! Worker registration by name, and the type-erased worker side.
//!
//! A Web Worker cannot receive a closure or a type, only a name and bytes, so
//! every host creates workers from the `WorkerRegistry` that `Game::workers`
//! fills. The same lookup runs on every host, so an unregistered worker fails
//! on desktop too. `WorkerInstance` is what executors drive: it unpacks a
//! message, calls the typed worker, and packs its outputs, catching panics
//! where the target can unwind.

use std::any::TypeId;
use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;

use super::executor::{Payload, PayloadKind};
use super::{Outbox, Worker, WorkerError};
use crate::Game;

const MAX_WORKER_NAME_LEN: usize = 64;
const RESERVED_PREFIX: &str = "engine.";

type StartFn = fn(Payload) -> Result<(WorkerInstance, Vec<Payload>), String>;

#[derive(Clone, Copy)]
struct Entry {
    type_id: TypeId,
    start: StartFn,
}

/// The workers a game can start, filled in `Game::workers`.
#[derive(Default)]
pub struct WorkerRegistry {
    entries: BTreeMap<&'static str, Entry>,
    /// First registration problem; reported when the host validates.
    problem: Option<String>,
}

impl std::fmt::Debug for WorkerRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WorkerRegistry")
            .field("names", &self.entries.keys().collect::<Vec<_>>())
            .finish()
    }
}

impl WorkerRegistry {
    /// An empty registry, for tests that drive workers through
    /// `Workers::inline`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Allow `ctx.workers.spawn::<W>()`. Adding the same type twice is fine;
    /// two types with one name fail startup.
    pub fn add<W: Worker>(&mut self) {
        if W::NAME.starts_with(RESERVED_PREFIX) {
            self.report(format!(
                "worker name {:?} starts with the reserved prefix {RESERVED_PREFIX:?}",
                W::NAME
            ));
            return;
        }
        self.insert::<W>();
    }

    /// Allow `ctx.workers.pool::<J>(size)`.
    pub fn add_job<J: super::Job>(&mut self) {
        self.add::<super::pool::JobWorker<J>>();
    }

    /// Engine-internal workers may use the reserved prefix.
    fn add_engine<W: Worker>(&mut self) {
        debug_assert!(W::NAME.starts_with(RESERVED_PREFIX));
        self.insert::<W>();
    }

    fn insert<W: Worker>(&mut self) {
        if !is_worker_name(W::NAME) {
            self.report(format!(
                "invalid worker name {:?}: use 1-{MAX_WORKER_NAME_LEN} letters, digits, '.', '-', or '_', starting with a letter or digit",
                W::NAME
            ));
            return;
        }
        let entry = Entry {
            type_id: TypeId::of::<W>(),
            start: start_typed::<W>,
        };
        if let Some(existing) = self.entries.insert(W::NAME, entry) {
            if existing.type_id != entry.type_id {
                self.report(format!(
                    "two different worker types use the name {:?}",
                    W::NAME
                ));
            }
        }
    }

    fn report(&mut self, problem: String) {
        self.problem.get_or_insert(problem);
    }

    /// Build and validate the registry for `G`, as every host does at startup.
    #[doc(hidden)]
    pub fn for_game<G: Game>() -> Result<Arc<Self>, WorkerError> {
        let mut registry = Self::new();
        registry.add_engine::<super::pool::JobWorker<crate::host::ImageDecodeJob>>();
        G::workers(&mut registry);
        registry.validated()
    }

    /// Fail on the first registration problem.
    #[doc(hidden)]
    pub fn validated(self) -> Result<Arc<Self>, WorkerError> {
        match self.problem {
            Some(problem) => Err(WorkerError::InvalidRegistration(problem)),
            None => Ok(Arc::new(self)),
        }
    }

    pub(crate) fn contains<W: Worker>(&self) -> bool {
        self.entries
            .get(W::NAME)
            .is_some_and(|entry| entry.type_id == TypeId::of::<W>())
    }

    /// Create the worker `name` from `start`, returning it and the messages
    /// its `start` sent. Errors and panics become the failure reason.
    #[doc(hidden)]
    pub fn start(
        &self,
        name: &str,
        start: Payload,
    ) -> Result<(WorkerInstance, Vec<Payload>), String> {
        let entry = self
            .entries
            .get(name)
            .ok_or_else(|| format!("worker {name:?} is not registered in this copy of the game"))?;
        catch_unwind(AssertUnwindSafe(|| (entry.start)(start)))
            .unwrap_or_else(|panic| Err(panic_reason(&*panic)))
    }
}

/// A running worker behind its type. Executors call `receive` once per
/// message on whatever thread owns the worker.
#[doc(hidden)]
pub struct WorkerInstance {
    inner: Box<dyn ErasedWorker>,
}

impl WorkerInstance {
    /// Handle one message, returning the messages the worker sent. An error
    /// or panic is the reason the worker stops; do not call it again then.
    pub fn receive(&mut self, message: Payload) -> Result<Vec<Payload>, String> {
        catch_unwind(AssertUnwindSafe(|| self.inner.receive(message)))
            .unwrap_or_else(|panic| Err(panic_reason(&*panic)))
    }
}

trait ErasedWorker {
    fn receive(&mut self, message: Payload) -> Result<Vec<Payload>, String>;
}

struct Typed<W: Worker> {
    worker: W,
    outbox: Outbox<W::Out>,
}

impl<W: Worker> ErasedWorker for Typed<W> {
    fn receive(&mut self, message: Payload) -> Result<Vec<Payload>, String> {
        // Replies use the form the message arrived in, so one executor never
        // mixes values and bytes.
        let kind = message.kind();
        let message = message.unpack::<W::In>()?;
        self.worker
            .receive(message, &mut self.outbox)
            .map_err(|error| format!("{error:#}"))?;
        pack_outputs(&mut self.outbox, kind)
    }
}

fn start_typed<W: Worker>(start: Payload) -> Result<(WorkerInstance, Vec<Payload>), String> {
    let kind = start.kind();
    let start = start.unpack::<W::Start>()?;
    let mut outbox = Outbox::new();
    let worker = W::start(start, &mut outbox).map_err(|error| format!("{error:#}"))?;
    let outputs = pack_outputs(&mut outbox, kind)?;
    let instance = WorkerInstance {
        inner: Box::new(Typed::<W> { worker, outbox }),
    };
    Ok((instance, outputs))
}

fn pack_outputs<T: super::WorkerMessage>(
    outbox: &mut Outbox<T>,
    kind: PayloadKind,
) -> Result<Vec<Payload>, String> {
    outbox
        .drain()
        .map(|message| {
            Payload::pack(message, kind)
                .map_err(|error| format!("could not encode a reply: {error}"))
        })
        .collect()
}

fn panic_reason(panic: &(dyn std::any::Any + Send)) -> String {
    let message = panic
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| panic.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("non-string panic payload");
    format!("panicked: {message}")
}

fn is_worker_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    name.len() <= MAX_WORKER_NAME_LEN
        && bytes
            .next()
            .is_some_and(|first| first.is_ascii_alphanumeric())
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
}
