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
use crate::signal::SIGNAL_LIMIT;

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
    /// The game closed the link or it ended, whether or not the game heard it.
    /// Never goes back.
    ended: bool,
    /// The game got a datagram last, so that a message is next if there is one.
    datagram_last: bool,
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
            datagram_last: false,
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
        // Before anything copies it: it comes from outside and can have any size.
        let signal = (text.len() <= SIGNAL_LIMIT).then(|| text.as_bytes().to_vec());
        let mut queues = self.queues();
        if queues.ended {
            return;
        }
        if signal.is_none_or(|signal| queues.signals.push(signal).is_err()) {
            queues.end(CloseReason::BadSignal);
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
        // By turns: a game that takes a few events in each frame gets both kinds.
        if !queues.datagram_last {
            if let Some(datagram) = queues.datagrams_in.pop() {
                queues.datagram_last = true;
                return Some(Event::Datagram(datagram));
            }
        }
        queues.datagram_last = false;
        if let Some(message) = queues.messages_in.pop() {
            if std::mem::take(&mut queues.stalled) {
                self.wake(queues);
            }
            return Some(Event::Message(message));
        }
        if let Some(datagram) = queues.datagrams_in.pop() {
            return Some(Event::Datagram(datagram));
        }
        queues.closed.take().map(Event::Closed)
    }

    pub(super) fn close(&self) {
        let mut queues = self.queues();
        queues.end(CloseReason::Closed);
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
            // The thread says this with `finish`.
            Event::Closed(_) => {}
            event => {
                queues.connected |= event == Event::Connected;
                queues.first.push_back(event);
            }
        }
        Ok(())
    }

    /// The link ended. `last` are the messages that came before and did not fit, which
    /// the game still gets: they are few, and no more will come.
    pub(super) fn finish(&self, reason: CloseReason, last: impl Iterator<Item = Event>) {
        let mut queues = self.queues();
        for event in last {
            if let Event::Message(message) = event {
                queues.messages_in.push_beyond(message);
            }
        }
        queues.ended = true;
        queues.closed.get_or_insert(reason);
    }

    fn queues(&self) -> MutexGuard<'_, Queues> {
        // Nothing panics while it holds the lock.
        self.queues.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Queues {
    /// The game asks for the end. Only the first reason counts.
    fn end(&mut self, reason: CloseReason) {
        if !self.ended {
            self.ended = true;
            self.close = Some(reason);
        }
    }

    fn can_send(&self) -> Result<(), SendError> {
        if self.ended {
            Err(SendError::Closed)
        } else if !self.connected {
            Err(SendError::NotConnected)
        } else {
            Ok(())
        }
    }
}
