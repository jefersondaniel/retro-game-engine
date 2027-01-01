//! A WebRTC link between two players (ADR 0107).
//!
//! [`Link`] connects two games directly. The game brings the texts that introduce them,
//! [`Event::Signal`], from one to the other. After [`Event::Connected`] it has two
//! lanes: messages, which all arrive in order, and datagrams, which are quicker and may
//! get lost.
//!
//! ```no_run
//! use engine_net::{Event, Link, LinkConfig, Side};
//! # fn send_to_other_player(_: String) {}
//! # fn from_other_player() -> Option<String> { None }
//! # struct Game { link: Link }
//! # impl Game {
//! // One player's game offers and the other's answers.
//! # fn new() -> Self {
//! let link = Link::new(LinkConfig::new(Side::Offer));
//! # Self { link } }
//!
//! // In each frame:
//! # fn frame(&mut self) {
//! while let Some(text) = from_other_player() {
//!     self.link.signal(&text);
//! }
//! while let Some(event) = self.link.poll() {
//!     match event {
//!         Event::Signal(text) => send_to_other_player(text),
//!         Event::Connected => println!("the other player is there"),
//!         Event::Message(message) => println!("{message:?}"),
//!         Event::Datagram(datagram) => println!("{datagram:?}"),
//!         Event::Closed(reason) => println!("{reason}"),
//!     }
//! }
//! # } }
//! ```
//!
//! This finds a player in the same network. For players anywhere else, name a [`Server`]
//! that tells each its public address, and one that passes packets on when they cannot
//! reach each other:
//!
//! ```
//! # use engine_net::{LinkConfig, Server, Side};
//! let mut config = LinkConfig::new(Side::Offer);
//! config.servers = vec![
//!     Server::stun("stun:stun.example.org"),
//!     Server::turn("turn:turn.example.org", "name", "password"),
//! ];
//! ```

#[cfg(target_arch = "wasm32")]
mod browser;
mod error;
mod inbox;
mod link;
mod machine;
#[cfg(not(target_arch = "wasm32"))]
mod native;
mod progress;
mod queue;
mod server;
mod signal;
mod wire;

pub use error::{CloseReason, SendError, Stage};
pub use link::{Event, Link, LinkConfig, Path};
pub use machine::Side;
#[cfg(not(target_arch = "wasm32"))]
pub use native::look_up_name;
pub use server::{Routes, Server};
pub use signal::SIGNAL_LIMIT;
pub use wire::{DATAGRAM_LIMIT, MESSAGE_LIMIT};
