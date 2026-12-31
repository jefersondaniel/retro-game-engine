//! Waiting with the C library's `poll`, which nothing but a socket can end.
//!
//! Vita3K 0.2.1 numbers the objects under `poll` without a lock. There, two links in one
//! program can fail or hang after some minutes. One link has one thread that waits.

use std::ffi::{c_int, c_short, c_uint};
use std::io;
use std::net::{Ipv4Addr, UdpSocket};
use std::os::fd::AsRawFd;
use std::sync::{Arc, Once, Weak};
use std::thread;
use std::time::Duration;

/// `struct pollfd` of VitaSDK's `sys/poll.h`.
#[repr(C)]
struct Watched {
    fd: c_int,
    events: c_short,
    happened: c_short,
}

const MOST_WAKES: usize = 64;

const READABLE: c_short = 0x0001;
const FAILED: c_short = 0x0008 | 0x0010;
const GONE: c_short = 0x0020;

extern "C" {
    fn poll(watched: *mut Watched, count: c_uint, milliseconds: c_int) -> c_int;
}

/// The C library starts the system's network with the first socket, and a second thread
/// that wants one meanwhile would find it half started.
pub(in crate::native) fn start_network() {
    static STARTED: Once = Once::new();
    STARTED.call_once(|| drop(UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))));
}

/// Ends the network thread's wait. Waking it early or twice does no harm. After the
/// thread's end it does nothing.
pub(in crate::native) struct Waker(Weak<UdpSocket>);

impl Waker {
    pub(in crate::native) fn wake(&self) {
        let Some(socket) = self.0.upgrade() else {
            return;
        };
        // When it takes no more there are enough waiting to wake the thread.
        match socket.send(&[1]) {
            Err(error) if error.kind() != io::ErrorKind::WouldBlock => {
                log::warn!("rge-net: the network thread could not be woken");
            }
            _ => {}
        }
    }
}

pub(super) struct Wait {
    /// What is sent on the first arrives at the second. Both only know each other.
    wake: Arc<UdpSocket>,
    woken: UdpSocket,
    watched: Vec<Watched>,
}

impl Wait {
    pub(super) fn new() -> io::Result<Self> {
        let socket = || UdpSocket::bind((Ipv4Addr::LOCALHOST, 0));
        let (wake, woken) = (socket()?, socket()?);
        wake.connect(woken.local_addr()?)?;
        woken.connect(wake.local_addr()?)?;
        wake.set_nonblocking(true)?;
        woken.set_nonblocking(true)?;
        Ok(Self {
            wake: Arc::new(wake),
            woken,
            watched: Vec::new(),
        })
    }

    pub(super) fn add(&self, _: &UdpSocket, _: usize) -> io::Result<()> {
        Ok(())
    }

    pub(super) fn remove(&self, _: &UdpSocket) {}

    pub(super) fn waker(&self) -> Waker {
        Waker(Arc::downgrade(&self.wake))
    }

    pub(super) fn wait<'a>(
        &mut self,
        sockets: impl Iterator<Item = &'a UdpSocket>,
        timeout: Duration,
    ) -> io::Result<()> {
        self.watched.clear();
        let sockets = sockets.map(UdpSocket::as_raw_fd);
        self.watched
            .extend(sockets.chain([self.woken.as_raw_fd()]).map(|fd| Watched {
                fd,
                events: READABLE,
                happened: 0,
            }));
        // Rounded up: with nothing left of a millisecond it would not wait at all.
        let milliseconds = timeout.as_micros().div_ceil(1000).min(1000) as c_int;
        // SAFETY: the pointer and the count are one vector's, which nothing else uses.
        let ready = unsafe {
            poll(
                self.watched.as_mut_ptr(),
                self.watched.len() as c_uint,
                milliseconds,
            )
        };
        if ready < 0 {
            let error = io::Error::last_os_error();
            return match error.kind() {
                io::ErrorKind::Interrupted => Ok(()),
                _ => Err(error),
            };
        }
        let one = |what: c_short| move |watched: &Watched| watched.happened & what != 0;
        if self.watched.iter().any(one(GONE)) {
            return Err(io::Error::other("a socket is gone"));
        }
        // Such a socket ends every wait at once, and there may be nothing to read from it.
        if self.watched.iter().any(one(FAILED)) && !self.watched.iter().any(one(READABLE)) {
            thread::sleep(Duration::from_millis(1));
        }
        let mut wakes = [0; 8];
        // Not all of them: a game that sends without a pause would keep the thread here.
        // What is left ends the next wait at once.
        for _ in 0..MOST_WAKES {
            if self.woken.recv(&mut wakes).is_err() {
                break;
            }
        }
        Ok(())
    }
}
