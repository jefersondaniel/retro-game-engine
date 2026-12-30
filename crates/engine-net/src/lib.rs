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
//!         Event::Connected => self.link.send_message(b"ready").unwrap(),
//!         Event::Message(message) => println!("{message:?}"),
//!         Event::Datagram(datagram) => println!("{datagram:?}"),
//!         Event::Closed(reason) => println!("{reason}"),
//!     }
//! }
//! # } }
//! ```
//!
//! So far it finds the other player only in the same network, and the browser's half
//! is missing.

// Until the browser's half uses them.
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

mod error;
#[cfg(not(target_arch = "wasm32"))]
mod link;
mod machine;
#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(not(target_arch = "wasm32"))]
mod queue;
mod signal;
mod wire;

pub use error::{CloseReason, SendError, Stage};
#[cfg(not(target_arch = "wasm32"))]
pub use link::{Event, Link, LinkConfig};
pub use machine::Side;
pub use signal::SIGNAL_LIMIT;
pub use wire::{DATAGRAM_LIMIT, MESSAGE_LIMIT};
