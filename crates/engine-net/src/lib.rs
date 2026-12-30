//! A WebRTC link between two players (ADR 0107).

mod error;
mod machine;
#[cfg(not(target_arch = "wasm32"))]
mod native;
mod queue;
mod signal;
mod wire;

pub use error::{CloseReason, SendError, Stage};
pub use machine::Side;
pub use signal::SIGNAL_LIMIT;
pub use wire::{DATAGRAM_LIMIT, MESSAGE_LIMIT};
