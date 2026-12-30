//! Why a send was refused, and why a link ended.

use thiserror::Error;

/// Why the link did not take what the game wanted to send.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum SendError {
    #[error("the link is not connected yet")]
    NotConnected,
    #[error("{size} bytes are more than the {limit} that fit")]
    TooLarge { size: usize, limit: usize },
    #[error("a datagram needs at least one byte")]
    Empty,
    /// Messages are sent faster than they leave. Try again in a later frame.
    #[error("too much is waiting to be sent")]
    Full,
    #[error("the link has ended")]
    Closed,
}

/// How far a link had come when its time to connect ran out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Stage {
    /// No description came from the other player.
    Signals,
    /// The two sides know of each other and found no route that works.
    Routes,
    /// The connection is there, and the other side did not say hello.
    Greeting,
}

/// Why a link ended. Each link ends once, with one reason.
#[derive(Clone, Debug, Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum CloseReason {
    #[error("this game closed the link")]
    Closed,
    #[error("the other player left")]
    PeerLeft,
    #[error("no connection in time ({0:?})")]
    Timeout(Stage),
    #[error("the other player went silent")]
    Silent,
    #[error("the other player speaks version {theirs} of the link's protocol, this one {ours}")]
    Incompatible { ours: u8, theirs: u8 },
    #[error("a signal could not be used")]
    BadSignal,
    #[error("the other side broke the link's protocol")]
    BadPeer,
    /// The game did not take what arrived.
    #[error("too much arrived without being read")]
    Overload,
    /// The system could not make or keep the connection. The text names the
    /// step and never an address.
    #[error("{0}")]
    Failed(&'static str),
}
