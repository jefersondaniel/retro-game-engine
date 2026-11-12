//! The host seam for running workers, and the payloads that cross it.
//!
//! A host gives `Workers` one `WorkerExecutor`. The executor creates a
//! `WorkerLink` per worker and moves `Payload`s between the game thread and
//! wherever the worker runs. Executors that share memory with the game
//! (threads) move typed values; executors that do not (Web Workers) and the
//! inline test executor move encoded bytes. Typed packing lives here so the
//! game side and the worker side always agree.

use std::any::Any;
use std::time::Duration;

use super::WorkerMessage;

/// Creates workers and moves their messages. Implemented by host crates; game
/// code never sees it.
#[doc(hidden)]
pub trait WorkerExecutor {
    /// The payload form this executor moves.
    fn payload_kind(&self) -> PayloadKind;

    /// Whether workers run off the game thread. `false` once any of them runs
    /// on it instead, inside `pump`; it never turns back to `true`.
    fn runs_in_background(&self) -> bool;

    /// Begin creating the registered worker `name` from `start`. Must not
    /// block; the link reports `LinkEvent::Started` once it runs.
    fn spawn(&mut self, name: &'static str, start: Payload) -> anyhow::Result<Box<dyn WorkerLink>>;

    /// Called once per frame before links are polled. Executors that run work
    /// on the game thread do it here.
    fn pump(&mut self) {}

    /// Wait up to `timeout` for every stopped worker to finish its current
    /// message. Returns whether all finished.
    fn shutdown(&mut self, _timeout: Duration) -> bool {
        true
    }
}

/// The game-thread end of one worker.
#[doc(hidden)]
pub trait WorkerLink {
    /// Queue a message. Links accept messages before the worker has started.
    fn send(&mut self, message: Payload);

    /// Append events received since the last poll, in order.
    fn poll(&mut self, events: &mut Vec<LinkEvent>);

    /// Stop the worker after its current message; queued messages are
    /// dropped. Further sends are ignored. Called again on drop.
    fn stop(&mut self);
}

/// What a worker reported, in the order it happened.
#[doc(hidden)]
#[derive(Debug)]
pub enum LinkEvent {
    /// `Worker::start` succeeded.
    Started,
    /// One message from `Outbox::send`.
    Output(Payload),
    /// One message sent to the worker was handled (its outputs came first).
    Handled,
    /// The worker stopped; no events follow.
    Failed(String),
}

/// Which form a `Payload` takes.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PayloadKind {
    /// A typed value moved between threads of one process.
    Value,
    /// A `postcard` encoding, for workers in another memory.
    Bytes,
}

/// One message in transit.
#[doc(hidden)]
pub enum Payload {
    Value(Box<dyn Any + Send>),
    Bytes(Vec<u8>),
}

impl std::fmt::Debug for Payload {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Value(_) => f.write_str("Payload::Value(..)"),
            Self::Bytes(bytes) => write!(f, "Payload::Bytes({} bytes)", bytes.len()),
        }
    }
}

impl Payload {
    pub fn kind(&self) -> PayloadKind {
        match self {
            Self::Value(_) => PayloadKind::Value,
            Self::Bytes(_) => PayloadKind::Bytes,
        }
    }

    pub(crate) fn pack<T: WorkerMessage>(value: T, kind: PayloadKind) -> Result<Self, String> {
        match kind {
            PayloadKind::Value => Ok(Self::Value(Box::new(value))),
            PayloadKind::Bytes => postcard::to_allocvec(&value)
                .map(Self::Bytes)
                .map_err(|error| error.to_string()),
        }
    }

    pub(crate) fn unpack<T: WorkerMessage>(self) -> Result<T, String> {
        match self {
            Self::Value(value) => value.downcast::<T>().map(|value| *value).map_err(|_| {
                format!(
                    "expected a {} message; the worker and game disagree on message types",
                    std::any::type_name::<T>()
                )
            }),
            Self::Bytes(bytes) => postcard::from_bytes(&bytes).map_err(|error| {
                format!(
                    "could not decode a {} message: {error}",
                    std::any::type_name::<T>()
                )
            }),
        }
    }
}
