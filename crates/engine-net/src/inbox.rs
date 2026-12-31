//! What waits for the game: the same on every host.

use std::collections::VecDeque;

use crate::error::CloseReason;
use crate::link::Event;
use crate::queue::Queue;

/// Messages may wait for a while: a game can load for seconds.
pub(crate) const MOST_MESSAGES: usize = 1024;
pub(crate) const MOST_MESSAGE_BYTES: usize = 1024 * 1024;
/// About two seconds of a datagram per frame. Older ones have lost their use.
pub(crate) const MOST_DATAGRAMS: usize = 128;
pub(crate) const MOST_DATAGRAM_BYTES: usize = 128 * 1024;

pub(crate) fn message_queue() -> Queue {
    Queue::new(MOST_MESSAGES, MOST_MESSAGE_BYTES)
}

pub(crate) fn datagram_queue() -> Queue {
    Queue::new(MOST_DATAGRAMS, MOST_DATAGRAM_BYTES)
}

pub(crate) struct Inbox {
    /// Signals and [`Event::Connected`], which come before every message.
    first: VecDeque<Event>,
    messages: Queue,
    datagrams: Queue,
    closed: Option<CloseReason>,
    /// The game got a datagram last, so that a message is next if there is one.
    datagram_last: bool,
}

impl Default for Inbox {
    fn default() -> Self {
        Self {
            first: VecDeque::new(),
            messages: message_queue(),
            datagrams: datagram_queue(),
            closed: None,
            datagram_last: false,
        }
    }
}

impl Inbox {
    /// Adds an event, or gives a message back that finds the queue full.
    pub(crate) fn push(&mut self, event: Event) -> Result<(), Event> {
        match event {
            Event::Message(message) => self.messages.push(message).map_err(Event::Message),
            Event::Datagram(datagram) => {
                self.datagrams.push_newest(datagram);
                Ok(())
            }
            Event::Closed(reason) => {
                self.finish(reason, std::iter::empty());
                Ok(())
            }
            event => {
                self.first.push_back(event);
                Ok(())
            }
        }
    }

    /// The link ended. `last` are the messages that came before and did not fit, which
    /// the game still gets: they are few, and no more will come.
    pub(crate) fn finish(&mut self, reason: CloseReason, last: impl Iterator<Item = Event>) {
        for event in last {
            if let Event::Message(message) = event {
                self.messages.push_beyond(message);
            }
        }
        self.closed.get_or_insert(reason);
    }

    pub(crate) fn pop(&mut self) -> Option<Event> {
        if let Some(event) = self.first.pop_front() {
            return Some(event);
        }
        // By turns: a game that takes a few events in each frame gets both kinds.
        let datagram_first = !self.datagram_last;
        self.datagram_last = false;
        if datagram_first {
            if let Some(datagram) = self.datagrams.pop() {
                self.datagram_last = true;
                return Some(Event::Datagram(datagram));
            }
        }
        let message = self.messages.pop().map(Event::Message);
        message
            .or_else(|| self.datagrams.pop().map(Event::Datagram))
            .or_else(|| self.closed.take().map(Event::Closed))
    }
}
