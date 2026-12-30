//! The link's sockets, and waiting for all of them at once.

use std::io;
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::sync::{Arc, Weak};
use std::time::Duration;

use polling::{Event, Events, Poller};

/// Packets read from one socket before the others and everything else get
/// their turn, so that a flood cannot keep the thread.
const MOST_PACKETS: usize = 64;
/// Larger ones are cut and then refused: a link's packets fit in an Ethernet frame.
const LARGEST_PACKET: usize = 2048;

/// Ends the network thread's wait. Waking it early or twice does no harm. After the
/// thread's end it does nothing, and the system's part of it is gone.
pub(super) struct Waker(Weak<Poller>);

impl Waker {
    pub(super) fn wake(&self) {
        if self
            .0
            .upgrade()
            .is_some_and(|poller| poller.notify().is_err())
        {
            log::warn!("rge-net: the network thread could not be woken");
        }
    }
}

pub(super) struct Sockets {
    poller: Arc<Poller>,
    ready: Events,
    /// Each with the address it is bound to.
    sockets: Vec<(UdpSocket, SocketAddr)>,
}

impl Sockets {
    /// One for each address that lets itself be bound.
    pub(super) fn bind(addresses: &[IpAddr]) -> io::Result<Self> {
        let mut this = Self {
            poller: Arc::new(Poller::new()?),
            ready: Events::new(),
            sockets: Vec::new(),
        };
        for ip in addresses {
            if let Err(error) = this.add(*ip) {
                log::debug!("rge-net: an address could not be used: {}", error.kind());
            }
        }
        Ok(this)
    }

    fn add(&mut self, ip: IpAddr) -> io::Result<()> {
        let socket = UdpSocket::bind((ip, 0))?;
        socket.set_nonblocking(true)?;
        let at = socket.local_addr()?;
        // SAFETY: `drop` takes each socket out of the poller before it closes.
        unsafe {
            self.poller
                .add(&socket, Event::readable(self.sockets.len()))?
        };
        self.sockets.push((socket, at));
        Ok(())
    }

    pub(super) fn waker(&self) -> Waker {
        Waker(Arc::downgrade(&self.poller))
    }

    pub(super) fn is_empty(&self) -> bool {
        self.sockets.is_empty()
    }

    pub(super) fn addresses(&self) -> impl Iterator<Item = SocketAddr> + '_ {
        self.sockets.iter().map(|(_, at)| *at)
    }

    /// Waits until a packet is there, the waker is used, or `timeout` is over.
    pub(super) fn wait(&mut self, timeout: Duration) -> io::Result<()> {
        // The poller forgets a socket once it told of it.
        for (key, (socket, _)) in self.sockets.iter().enumerate() {
            self.poller.modify(socket, Event::readable(key))?;
        }
        self.ready.clear();
        self.poller.wait(&mut self.ready, Some(timeout))?;
        Ok(())
    }

    /// Gives `take` the packets that arrived: the socket's address, the sender's, and
    /// the bytes. Some may be left, and the next wait then ends at once.
    pub(super) fn receive(&mut self, mut take: impl FnMut(SocketAddr, SocketAddr, &[u8])) {
        let mut buffer = [0; LARGEST_PACKET];
        for (socket, at) in &self.sockets {
            for _ in 0..MOST_PACKETS {
                match socket.recv_from(&mut buffer) {
                    Ok((size, from)) => take(*at, from, &buffer[..size]),
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                    // Not the socket's end: Windows says so when something this side sent
                    // was not wanted, and when a packet was too large.
                    Err(_) => {}
                }
            }
        }
    }

    /// Sends a packet from the socket bound to `from`. One that the system does not take is
    /// lost, as on the way, and the protocols above send again what matters.
    pub(super) fn send(&self, from: SocketAddr, to: SocketAddr, bytes: &[u8]) {
        let Some((socket, _)) = self.sockets.iter().find(|(_, at)| *at == from) else {
            log::debug!("rge-net: a packet had no socket");
            return;
        };
        if let Err(error) = socket.send_to(bytes, to) {
            log::trace!("rge-net: a packet was not sent: {}", error.kind());
        }
    }
}

impl Drop for Sockets {
    fn drop(&mut self) {
        for (socket, _) in &self.sockets {
            let _ = self.poller.delete(socket);
        }
    }
}
