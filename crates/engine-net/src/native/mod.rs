//! The link on hosts with sockets: a thread that owns them, and the queues between it
//! and the game.

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::error::SendError;
use crate::link::{Event, LinkConfig, Path};

mod addresses;
mod connection;
mod driver;
mod names;
mod servers;
mod shared;
mod sockets;
#[cfg(test)]
mod tests;

pub use names::look_up_name;
use shared::Shared;

/// The game's end.
pub(crate) struct Host {
    shared: Arc<Shared>,
}

impl Host {
    pub(crate) fn new(config: LinkConfig) -> Self {
        let shared = Arc::new(Shared::default());
        driver::start(config, shared.clone());
        Self { shared }
    }

    pub(crate) fn signal(&mut self, text: &str) {
        self.shared.signal(text);
    }

    pub(crate) fn poll(&mut self) -> Option<Event> {
        self.shared.poll()
    }

    pub(crate) fn send_message(&mut self, message: &[u8]) -> Result<(), SendError> {
        self.shared.send_message(message)
    }

    pub(crate) fn send_datagram(&mut self, datagram: &[u8]) -> Result<(), SendError> {
        self.shared.send_datagram(datagram)
    }

    pub(crate) fn path(&mut self) -> Option<Path> {
        self.shared.path()
    }

    pub(crate) fn finish(&mut self, longest: Duration) {
        self.shared.finish(Instant::now() + longest);
    }

    pub(crate) fn close(&mut self) {
        self.shared.close();
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        // The thread says goodbye to the other side and ends on its own.
        self.shared.close();
    }
}
