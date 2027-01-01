//! What a game holds of a link.

use std::marker::PhantomData;
use std::time::Duration;

use crate::error::{CloseReason, SendError};
use crate::machine::{Side, Times};
use crate::server::{Routes, Server};
use crate::wire::{DATAGRAM_LIMIT, MESSAGE_LIMIT};

#[cfg(target_arch = "wasm32")]
use crate::browser::Host;
#[cfg(not(target_arch = "wasm32"))]
use crate::native::Host;

/// The longest time a [`LinkConfig`] means, so that no sum of times overflows.
const LONGEST_TIME: Duration = Duration::from_secs(24 * 60 * 60);

/// How to make a [`Link`].
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct LinkConfig {
    /// Which side this is. One of the two offers and the other answers.
    pub side: Side,
    /// How long the two may take from here to [`Event::Connected`]. Make the link when
    /// both players are there, not while one waits for the other.
    pub connect_timeout: Duration,
    /// How long nothing may come from the other side before the link ends.
    pub silence_timeout: Duration,
    /// Servers that help players in different networks. Without any, a link only finds
    /// a player in the same network or at a public address. No more than eight, not counting
    /// those that only browsers use.
    pub servers: Vec<Server>,
    pub routes: Routes,
}

impl LinkConfig {
    pub fn new(side: Side) -> Self {
        Self {
            side,
            connect_timeout: Duration::from_secs(30),
            silence_timeout: Duration::from_secs(10),
            servers: Vec::new(),
            routes: Routes::All,
        }
    }

    pub(crate) fn times(&self) -> Times {
        Times {
            connect: self.connect_timeout.min(LONGEST_TIME),
            silence: self.silence_timeout.min(LONGEST_TIME),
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
    /// Both sides are there. From now on the game can send, until the link ends, which
    /// may already have happened when the game reads this.
    Connected,
    /// The next message. All of them come, in the order they were sent.
    Message(Vec<u8>),
    /// A datagram. Some never come, and some overtake others.
    Datagram(Vec<u8>),
    /// The link ended. Nothing comes after this.
    Closed(CloseReason),
}

/// How packets get to the other player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Path {
    Direct,
    /// Through a [`Server::turn`], this side's or the other's.
    Relayed,
}

/// A connection to one other player.
///
/// Nothing here waits: call [`Self::poll`] in each frame until it has nothing more.
/// Dropping the link closes it.
pub struct Link {
    pub(crate) host: Host,
    /// A browser's connection stays on its thread, so no link may leave it.
    stays: PhantomData<*const ()>,
}

impl Link {
    /// Starts to connect. What goes wrong comes as [`Event::Closed`].
    pub fn new(config: LinkConfig) -> Self {
        Self {
            host: Host::new(config),
            stays: PhantomData,
        }
    }

    /// Takes a text that the other player's link gave as [`Event::Signal`].
    ///
    /// Give each link only the texts of its own match. One that is left from an earlier
    /// try can make the answering side wait for a player who is gone.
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

    /// Sends a datagram of 1 to [`DATAGRAM_LIMIT`] bytes, which may get lost.
    /// When too many wait to leave, the oldest makes room.
    pub fn send_datagram(&mut self, datagram: &[u8]) -> Result<(), SendError> {
        check_size(datagram, DATAGRAM_LIMIT)?;
        // The connection does not count them, so any number could pile up in it.
        if datagram.is_empty() {
            return Err(SendError::Empty);
        }
        self.host.send_datagram(datagram)
    }

    /// How packets get to the other player, or nothing while that is not known. Each call
    /// asks anew, and the answer is there in a later frame. It can change: the other side's
    /// relay counts as one once that side has named it.
    pub fn path(&mut self) -> Option<Path> {
        self.host.path()
    }

    /// Ends the link once the other side has every message that was sent, and after `longest`
    /// at the latest. It ends sooner when the other side ends it or goes silent. The game can
    /// send nothing more, and has to keep the link and poll it until [`Event::Closed`]. That
    /// says [`CloseReason::Closed`] in each case, unless the link had already ended for
    /// another reason. So a game that has to know whether a message arrived needs an answer
    /// from the other game.
    ///
    /// The other side gets the messages and then [`CloseReason::PeerLeft`], which does not
    /// prove to it that none is missing. Its link ends at once: what it sent shortly before
    /// may be lost. Both sides keep every message only when the other had called this too
    /// before word of this end reached it. So when both have something left to say, wait for
    /// the other's last message before calling this.
    pub fn finish(&mut self, longest: Duration) {
        self.host.finish(longest.min(LONGEST_TIME));
    }

    /// Ends the link at once: messages that wait are lost, and [`Self::finish`] is for when
    /// they matter. [`Event::Closed`] follows. The other side is told, on
    /// native hosts three times in case a packet gets lost. When it hears none of that,
    /// it notices the silence.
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
