//! Waiting with the system's own way to watch many sockets.

use std::io;
use std::net::UdpSocket;
use std::sync::{Arc, Weak};
use std::time::Duration;

use polling::{Event, Events, Poller};

/// The system's network is always there.
pub(in crate::native) fn start_network() {}

/// Ends the network thread's wait. Waking it early or twice does no harm. After the
/// thread's end it does nothing, and the system's part of it is gone.
pub(in crate::native) struct Waker(Weak<Poller>);

impl Waker {
    pub(in crate::native) fn wake(&self) {
        if self
            .0
            .upgrade()
            .is_some_and(|poller| poller.notify().is_err())
        {
            log::warn!("rge-net: the network thread could not be woken");
        }
    }
}

pub(super) struct Wait {
    poller: Arc<Poller>,
    ready: Events,
}

impl Wait {
    pub(super) fn new() -> io::Result<Self> {
        Ok(Self {
            poller: Arc::new(Poller::new()?),
            ready: Events::new(),
        })
    }

    /// Watches a socket, until [`Self::remove`], which has to come before it closes.
    pub(super) fn add(&self, socket: &UdpSocket, key: usize) -> io::Result<()> {
        // SAFETY: the owner of both removes each socket before it closes.
        unsafe { self.poller.add(socket, Event::readable(key)) }
    }

    pub(super) fn remove(&self, socket: &UdpSocket) {
        let _ = self.poller.delete(socket);
    }

    pub(super) fn waker(&self) -> Waker {
        Waker(Arc::downgrade(&self.poller))
    }

    /// Waits until one of the sockets that were added has something, in their order.
    pub(super) fn wait<'a>(
        &mut self,
        sockets: impl Iterator<Item = &'a UdpSocket>,
        timeout: Duration,
    ) -> io::Result<()> {
        // The poller forgets a socket once it told of it.
        for (key, socket) in sockets.enumerate() {
            self.poller.modify(socket, Event::readable(key))?;
        }
        self.ready.clear();
        self.poller.wait(&mut self.ready, Some(timeout))?;
        Ok(())
    }
}
