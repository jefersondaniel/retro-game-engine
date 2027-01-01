//! Background workers: isolated actors that talk to the game by messages
//! (ADR 0022).
//!
//! A `Worker` owns private state and handles one message at a time on a
//! thread, in a Web Worker, or in the inline fallback. Messages implement
//! `WorkerMessage` so they can cross into a Web Worker's separate memory.
//! Hosts collect replies before each frame. Reading consumes them, and
//! no further replies arrive during the frame.
//!
//! - `handle.rs`: `Workers` (`ctx.workers`) and `WorkerHandle`, the game side.
//! - `pool.rs`: `Job` and `JobPool`, one-shot work spread over several workers.
//! - `registry.rs`: `WorkerRegistry` and the type-erased worker side that
//!   every executor runs.
//! - `executor.rs`: the host seam (`WorkerExecutor`, `WorkerLink`, `Payload`).
//! - `inline.rs`: runs workers on the game thread; the web fallback and the
//!   test executor. It always encodes messages, so tests catch encoding bugs.
//! - `thread.rs`: one OS thread per worker (native desktop, Android, and
//!   libretro).
//! - The Web Worker executor lives in `engine-wasm`.

use serde::de::DeserializeOwned;
use serde::Serialize;

mod executor;
mod handle;
mod inline;
mod pool;
mod registry;
#[cfg(not(target_arch = "wasm32"))]
mod thread;

#[cfg(test)]
mod tests;

pub use executor::{LinkEvent, Payload, PayloadKind, WorkerExecutor, WorkerLink};
pub use handle::{WorkerHandle, Workers};
pub use inline::InlineExecutor;
pub use pool::{Job, JobId, JobPool};
pub use registry::{WorkerInstance, WorkerRegistry};
#[cfg(not(target_arch = "wasm32"))]
pub use thread::ThreadExecutor;

/// Maximum occupied slots in one `Workers` instance. Each job pool
/// member counts, including failed workers whose handles are still held.
/// Separate browser image decoders do not use the game's slots.
pub const MAX_WORKERS: usize = 8;

/// Most messages sent to one worker whose completion has not yet been
/// collected. Further sends fail with `WorkerError::MailboxFull`.
pub const WORKER_MAILBOX_CAPACITY: usize = 64;

/// Data that can cross into or out of a worker. Any `serde` type that is
/// `Send + 'static` qualifies; derive `Serialize` and `Deserialize`.
///
/// Desktop and libretro move values without encoding them; the browser and
/// the inline executor encode them with `postcard`. Types whose serde form
/// drops data (for example skipped fields) behave differently there, so keep
/// messages plain data.
pub trait WorkerMessage: Serialize + DeserializeOwned + Send + 'static {}

impl<T: Serialize + DeserializeOwned + Send + 'static> WorkerMessage for T {}

/// Background logic with its own state, such as a physics server or a file
/// processor. Register it in `Game::workers` and start it with
/// `ctx.workers.spawn::<MyWorker>(start)`.
///
/// `start` and `receive` run on the worker, or on the game thread in the
/// inline fallback. Check `Workers::run_in_background` when this matters.
/// There is no `FrameContext`. Send the data the worker needs in messages
/// so the same code works in a browser. Keep each call bounded: hosts
/// allow only a limited time for worker shutdown.
pub trait Worker: Sized + 'static {
    /// Stable name that identifies this worker in every host, including a Web
    /// Worker that starts it from its own copy of the game. Use letters,
    /// digits, `.`, `-`, and `_`; names starting with `engine.` are reserved.
    const NAME: &'static str;
    /// The message that creates the worker.
    type Start: WorkerMessage;
    /// Messages the game sends to the worker.
    type In: WorkerMessage;
    /// Messages the worker sends back.
    type Out: WorkerMessage;

    /// Build the worker. An error stops it with `WorkerStatus::Failed`.
    fn start(start: Self::Start, out: &mut Outbox<Self::Out>) -> anyhow::Result<Self>;

    /// Handle one message, sending any number of replies. An error or panic
    /// stops the worker with `WorkerStatus::Failed`; queued messages are
    /// dropped. Spawn it again to restart.
    fn receive(&mut self, message: Self::In, out: &mut Outbox<Self::Out>) -> anyhow::Result<()>;
}

/// Where a worker puts replies. They are forwarded after `start` or
/// `receive` succeeds. A failed call loses its replies.
#[derive(Debug)]
pub struct Outbox<T> {
    messages: Vec<T>,
}

impl<T> Outbox<T> {
    pub(crate) fn new() -> Self {
        Self {
            messages: Vec::new(),
        }
    }

    /// Queue `message` for the game. Messages arrive in the order sent.
    pub fn send(&mut self, message: T) {
        self.messages.push(message);
    }

    pub(crate) fn drain(&mut self) -> std::vec::Drain<'_, T> {
        self.messages.drain(..)
    }
}

/// Whether a worker can take messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkerStatus {
    /// The worker is being created; messages sent now wait for it.
    Starting,
    /// The worker is running and handling messages.
    Running,
    /// The worker stopped after an error or panic, or could not start.
    /// Messages already received can still be read.
    Failed(String),
}

/// Why a worker call was rejected. Rejected calls change nothing.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WorkerError {
    /// The worker type was not added in `Game::workers`.
    #[error("worker {name:?} is not registered: add it in Game::workers")]
    NotRegistered { name: &'static str },
    /// `Game::workers` added an invalid or conflicting name; startup fails.
    #[error("invalid worker registration: {0}")]
    InvalidRegistration(String),
    /// Starting more workers would exceed `MAX_WORKERS`.
    #[error("cannot run more than {MAX_WORKERS} workers at once")]
    TooManyWorkers,
    /// `WORKER_MAILBOX_CAPACITY` messages are already waiting.
    #[error(
        "worker {name:?} has {WORKER_MAILBOX_CAPACITY} messages waiting; try again next frame"
    )]
    MailboxFull { name: &'static str },
    /// The worker stopped; spawn it again to restart.
    #[error("worker {name:?} failed: {reason}")]
    Failed { name: &'static str, reason: String },
    /// A message could not be encoded for the worker.
    #[error("could not encode a message for worker {name:?}: {reason}")]
    Encode { name: &'static str, reason: String },
    /// The host could not create the worker.
    #[error("could not start worker {name:?}: {reason}")]
    SpawnFailed { name: &'static str, reason: String },
}
