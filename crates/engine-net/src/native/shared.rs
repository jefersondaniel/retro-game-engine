//! The queues between the game's thread and the network thread.
//!
//! The lock is held only to move bytes in or out of a queue, never for the
//! network, so neither thread waits for the other's work.

use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use super::sockets::Waker;
use crate::error::{CloseReason, SendError};
use crate::link::Event;
use crate::queue::Queue;

/// More than a link has: one description and the routes, a few times over.
const MOST_SIGNALS: usize = 256;
const MOST_SIGNAL_BYTES: usize = 256 * 1024;

/// Messages may wait for a while: a game can load for seconds.
const MOST_MESSAGES: usize = 1024;
const MOST_MESSAGE_BYTES: usize = 1024 * 1024;
/// About two seconds of a datagram per frame. Older ones have lost their use.
const MOST_DATAGRAMS: usize = 128;
const MOST_DATAGRAM_BYTES: usize = 128 * 1024;

#[derive(Default)]
pub(super) struct Shared {
    queues: Mutex<Queues>,
    waker: OnceLock<Waker>,
}

struct Queues {
    // For the network.
    signals: Queue,
    messages_out: Queue,
    datagrams_out: Queue,
    close: Option<CloseReason>,
    // For the game.
    /// Signals and [`Event::Connected`], which come before every message.
    first: VecDeque<Event>,
    messages_in: Queue,
    datagrams_in: Queue,
    closed: Option<CloseReason>,

    connected: bool,
    /// The link ended, whether or not the game heard it.
    ended: bool,
    /// The network thread has a message that does not fit in `messages_in`.
    stalled: bool,
}

impl Default for Queues {
    fn default() -> Self {
        let messages = || Queue::new(MOST_MESSAGES, MOST_MESSAGE_BYTES);
        let datagrams = || Queue::new(MOST_DATAGRAMS, MOST_DATAGRAM_BYTES);
        Self {
            signals: Queue::new(MOST_SIGNALS, MOST_SIGNAL_BYTES),
            messages_out: messages(),
            datagrams_out: datagrams(),
            close: None,
            first: VecDeque::new(),
            messages_in: messages(),
            datagrams_in: datagrams(),
            closed: None,
            connected: false,
            ended: false,
            stalled: false,
        }
    }
}

/// What the network thread has to do for the game.
pub(super) enum Command {
    Signal(Vec<u8>),
    Close(CloseReason),
}

/// The game's side.
impl Shared {
    pub(super) fn signal(&self, text: &str) {
        let mut queues = self.queues();
        if queues.signals.push(text.as_bytes().to_vec()).is_err() {
            queues.close.get_or_insert(CloseReason::BadSignal);
        }
        self.wake(queues);
    }

    pub(super) fn send_message(&self, message: &[u8]) -> Result<(), SendError> {
        let mut queues = self.queues();
        queues.can_send()?;
        queues
            .messages_out
            .push(message.to_vec())
            .map_err(|_| SendError::Full)?;
        self.wake(queues);
        Ok(())
    }

    pub(super) fn send_datagram(&self, datagram: &[u8]) -> Result<(), SendError> {
        let mut queues = self.queues();
        queues.can_send()?;
        queues.datagrams_out.push_newest(datagram.to_vec());
        self.wake(queues);
        Ok(())
    }

    pub(super) fn poll(&self) -> Option<Event> {
        let mut queues = self.queues();
        if let Some(event) = queues.first.pop_front() {
            return Some(event);
        }
        // Before the messages: they are only useful now, and there are few.
        if let Some(datagram) = queues.datagrams_in.pop() {
            return Some(Event::Datagram(datagram));
        }
        if let Some(message) = queues.messages_in.pop() {
            if std::mem::take(&mut queues.stalled) {
                self.wake(queues);
            }
            return Some(Event::Message(message));
        }
        queues.closed.take().map(Event::Closed)
    }

    pub(super) fn close(&self) {
        let mut queues = self.queues();
        queues.close.get_or_insert(CloseReason::Closed);
        self.wake(queues);
    }

    fn wake(&self, queues: MutexGuard<Queues>) {
        // Not under the lock, which the network thread takes first when it wakes.
        drop(queues);
        if let Some(waker) = self.waker.get() {
            waker.wake();
        }
    }
}

/// The network thread's side.
impl Shared {
    /// Commands given before this are there when the thread first looks.
    pub(super) fn set_waker(&self, waker: Waker) {
        let _ = self.waker.set(waker);
    }

    pub(super) fn next_command(&self) -> Option<Command> {
        let mut queues = self.queues();
        if let Some(reason) = queues.close.take() {
            return Some(Command::Close(reason));
        }
        queues.signals.pop().map(Command::Signal)
    }

    pub(super) fn next_message(&self) -> Option<Vec<u8>> {
        self.queues().messages_out.pop()
    }

    pub(super) fn next_datagram(&self) -> Option<Vec<u8>> {
        self.queues().datagrams_out.pop()
    }

    /// Hands an event to the game, or gives it back when the game has to take
    /// something first. The thread is woken when it did.
    pub(super) fn tell(&self, event: Event) -> Result<(), Event> {
        let mut queues = self.queues();
        match event {
            Event::Message(message) => {
                if let Err(message) = queues.messages_in.push(message) {
                    queues.stalled = true;
                    return Err(Event::Message(message));
                }
            }
            Event::Datagram(datagram) => {
                queues.datagrams_in.push_newest(datagram);
            }
            Event::Closed(reason) => {
                queues.connected = false;
                queues.ended = true;
                queues.closed = Some(reason);
            }
            event => {
                queues.connected |= event == Event::Connected;
                queues.first.push_back(event);
            }
        }
        Ok(())
    }

    fn queues(&self) -> MutexGuard<'_, Queues> {
        // Nothing panics while it holds the lock.
        self.queues.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Queues {
    fn can_send(&self) -> Result<(), SendError> {
        if self.ended || self.close.is_some() {
            Err(SendError::Closed)
        } else if !self.connected {
            Err(SendError::NotConnected)
        } else {
            Ok(())
        }
    }
}
