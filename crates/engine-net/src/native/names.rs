//! Looks up the names of the servers. The system's way to do that can take many
//! seconds, so each has a thread of its own.

use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::sync::mpsc::{channel, Receiver};

use engine_core::host::threads;

use super::addresses::address_towards;
use super::servers::Place;
use super::sockets::Waker;
use crate::server::Address;

/// A server's place in the list and its addresses, or none.
pub(super) type Answer = (usize, Vec<Place>);

/// Wakes the network thread with each answer.
pub(super) fn look_up<'a>(
    servers: impl Iterator<Item = (usize, &'a Address)>,
    waker: impl Fn() -> Waker,
) -> Receiver<Answer> {
    let (tell, answers) = channel();
    for (index, server) in servers {
        let (host, port) = (server.host.clone(), server.port);
        if let Ok(ip) = host.parse::<IpAddr>() {
            let _ = tell.send((index, places([(ip, port).into()])));
            continue;
        }
        let (told, waker) = (tell.clone(), waker());
        let started = threads::spawn("rge-net names", move || {
            let found = (host.as_str(), port).to_socket_addrs();
            if found.is_err() {
                log::warn!("rge-net: the name of a server was not found");
            }
            let _ = told.send((index, found.map(places).unwrap_or_default()));
            waker.wake();
        });
        if started.is_err() {
            let _ = tell.send((index, Vec::new()));
        }
    }
    answers
}

/// The first address of each kind.
fn places(all: impl IntoIterator<Item = SocketAddr>) -> Vec<Place> {
    let mut places: Vec<Place> = Vec::new();
    for at in all {
        if !places
            .iter()
            .any(|place| place.at.is_ipv4() == at.is_ipv4())
        {
            places.push(Place {
                at,
                from: address_towards(at),
            });
        }
    }
    places
}
