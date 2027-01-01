//! The queues between the game's thread and the network thread.
//!
//! The lock is held only to move bytes in or out of a queue, never for the
//! network, so neither thread waits for the other's work.

use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Instant;

use super::sockets::Waker;
use crate::error::{CloseReason, SendError};
use crate::inbox::{datagram_queue, message_queue, Inbox};
use crate::link::{Event, Path};
use crate::queue::Queue;
use crate::signal::SIGNAL_LIMIT;

/// More than a link has: one description and the routes, a few times over.
const MOST_SIGNALS: usize = 256;
const MOST_SIGNAL_BYTES: usize = 256 * 1024;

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
    /// The end once all messages have arrived, or then. Never goes back.
    finish: Option<Instant>,
    path_wanted: bool,
    // For the game.
    inbox: Inbox,
    path: Option<Path>,

    connected: bool,
    /// The game closed the link or it ended, whether or not the game heard it. What the
    /// game wants from then on comes too late. Never goes back.
    ended: bool,
    /// The network thread has a message that does not fit in `messages_in`.
    stalled: bool,
}

impl Default for Queues {
    fn default() -> Self {
        Self {
            signals: Queue::new(MOST_SIGNALS, MOST_SIGNAL_BYTES),
            messages_out: message_queue(),
            datagrams_out: datagram_queue(),
            close: None,
            finish: None,
            path_wanted: false,
            inbox: Inbox::default(),
            path: None,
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
        let event = queues.inbox.pop();
        if matches!(event, Some(Event::Message(_))) && std::mem::take(&mut queues.stalled) {
            self.wake(queues);
        }
        event
    }

    pub(super) fn path(&self) -> Option<Path> {
        let mut queues = self.queues();
        queues.path_wanted = true;
        let path = queues.path;
        self.wake(queues);
        path
    }

    pub(super) fn finish(&self, latest: Instant) {
        let mut queues = self.queues();
        if queues.connected && !queues.ended {
            queues.finish.get_or_insert(latest);
        } else {
            queues.end(CloseReason::Closed);
        }
        self.wake(queues);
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

    /// When the link has to end, once the game wants that. It sends nothing more then.
    pub(super) fn finish_at(&self) -> Option<Instant> {
        self.queues().finish
    }

    /// The other side said goodbye: the same, and if the game has not asked for the end, the
    /// link ends now. Under one lock with what the game does, so that one of them is first.
    pub(super) fn goodbye(&self) -> Option<Instant> {
        let mut queues = self.queues();
        queues.ended |= queues.finish.is_none();
        queues.finish
    }

    /// Tells the path when the game asked for it.
    pub(super) fn tell_path(&self, path: impl FnOnce() -> Option<Path>) {
        let mut queues = self.queues();
        if std::mem::take(&mut queues.path_wanted) {
            queues.path = path();
        }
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
            // The thread says this with `ended`.
            Event::Closed(_) => return Ok(()),
            Event::Connected => queues.connected = true,
            _ => {}
        }
        let told = queues.inbox.push(event);
        queues.stalled |= told.is_err();
        told
    }

    /// The link ended, and what the game asks for from now on comes too late. Returns why it
    /// ended, for [`Self::ended`]: the game may have been first, while the thread was busy.
    pub(super) fn settle(&self, reason: CloseReason) -> CloseReason {
        let mut queues = self.queues();
        queues.ended = true;
        let finished = queues.finish.map(|_| CloseReason::Closed);
        queues.close.take().or(finished).unwrap_or(reason)
    }

    /// Tells the game of the end. `last` is what came before and it could not get yet.
    pub(super) fn ended(&self, reason: CloseReason, last: impl Iterator<Item = Event>) {
        let mut queues = self.queues();
        queues.ended = true;
        queues.inbox.finish(reason, last);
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
        if self.ended || self.finish.is_some() {
            Err(SendError::Closed)
        } else if !self.connected {
            Err(SendError::NotConnected)
        } else {
            Ok(())
        }
    }
}
