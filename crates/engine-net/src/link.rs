//! What a game holds of a link.

use std::time::Duration;

use crate::error::{CloseReason, SendError};
use crate::machine::{Side, Times};
use crate::wire::{DATAGRAM_LIMIT, MESSAGE_LIMIT};

#[cfg(not(target_arch = "wasm32"))]
use crate::native::Host;

/// How to make a [`Link`].
#[derive(Clone, Debug)]
pub struct LinkConfig {
    /// Which side this is. One of the two offers and the other answers.
    pub side: Side,
    /// How long the two may take from here to [`Event::Connected`]. Make the link when
    /// both players are there, not while one waits for the other.
    pub connect_timeout: Duration,
    /// How long nothing may come from the other side before the link ends.
    pub silence_timeout: Duration,
}

impl LinkConfig {
    pub fn new(side: Side) -> Self {
        Self {
            side,
            connect_timeout: Duration::from_secs(30),
            silence_timeout: Duration::from_secs(10),
        }
    }

    pub(crate) fn times(&self) -> Times {
        Times {
            connect: self.connect_timeout,
            silence: self.silence_timeout,
        }
    }
}

/// Something that happened to a link.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// Bring this text to the other player's game, which gives it to its
    /// [`Link::signal`]. How is up to the game; a server that both know is usual.
    /// Whoever carries it can take the other player's place, so use a way you trust.
    Signal(String),
    /// Both sides are there. From now on the game can send.
    Connected,
    /// The next message. All of them come, in the order they were sent.
    Message(Vec<u8>),
    /// A datagram. Some never come, and some overtake others.
    Datagram(Vec<u8>),
    /// The link ended. Nothing comes after this.
    Closed(CloseReason),
}

/// A connection to one other player.
///
/// Nothing here waits: call [`Self::poll`] in each frame until it has nothing more.
/// Dropping the link closes it.
pub struct Link {
    pub(crate) host: Host,
}

impl Link {
    /// Starts to connect. What goes wrong comes as [`Event::Closed`].
    pub fn new(config: LinkConfig) -> Self {
        Self {
            host: Host::new(config),
        }
    }

    /// Takes a text that the other player's link gave as [`Event::Signal`].
    pub fn signal(&mut self, text: &str) {
        self.host.signal(text);
    }

    /// The next thing that happened, in order, or nothing for now.
    pub fn poll(&mut self) -> Option<Event> {
        self.host.poll()
    }

    /// Sends a message of at most [`MESSAGE_LIMIT`] bytes, which arrives unless
    /// the link ends first.
    pub fn send_message(&mut self, message: &[u8]) -> Result<(), SendError> {
        check_size(message, MESSAGE_LIMIT)?;
        self.host.send_message(message)
    }

    /// Sends a datagram of at most [`DATAGRAM_LIMIT`] bytes, which may get lost.
    /// When too many wait to leave, the oldest makes room.
    pub fn send_datagram(&mut self, datagram: &[u8]) -> Result<(), SendError> {
        check_size(datagram, DATAGRAM_LIMIT)?;
        self.host.send_datagram(datagram)
    }

    /// Ends the link and tells the other side. [`Event::Closed`] follows.
    pub fn close(&mut self) {
        self.host.close();
    }
}

fn check_size(bytes: &[u8], limit: usize) -> Result<(), SendError> {
    if bytes.len() > limit {
        return Err(SendError::TooLarge {
            size: bytes.len(),
            limit,
        });
    }
    Ok(())
}
