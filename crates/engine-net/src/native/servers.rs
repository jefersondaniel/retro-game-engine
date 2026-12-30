//! Finds this side's routes and speaks with the servers for them, without sockets or
//! a clock: the address that others see (STUN) and one at a relay (TURN over UDP).
//!
//! Follows the gatherer and the relayer of `webrtc` 0.21.1 (revision d658b5a, MIT or
//! Apache-2.0, see `LICENSE-webrtc`), over the same client from `rtc-turn`.

use std::collections::{HashMap, HashSet, VecDeque};
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use bytes::BytesMut;
use rtc::crypto::RTCCryptoProvider;
use rtc::sansio::Protocol;
use rtc::shared::error::Error;
use rtc::shared::{TaggedBytesMut, TransportContext, TransportProtocol};
use rtc::stun::message::TransactionId;
use rtc::turn::client::{Client, ClientConfig, Event};

use super::connection::Outgoing;
use crate::server::{Address, Routes, Server};

/// How long a server may take to say what it is asked for. The client's own limit does not
/// count when an answer lacks something.
const LONGEST_ANSWER: Duration = Duration::from_secs(10);

/// Packets that wait until the relay lets them through to their address.
const MOST_WAITING: usize = 64;

/// The preference of each kind of route (RFC 8445): the direct one first.
const HOST: u32 = 126;
const SEEN_BY_OTHERS: u32 = 100;
const RELAYED: u32 = 0;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Found {
    /// As a candidate line.
    Route(String),
    /// There are no more.
    End,
    /// Nothing but a relay may be used, and there is none.
    NoRelay,
}

/// A packet that the other player sent through a relay.
pub(crate) struct Arrived {
    /// This side's address at the relay.
    pub at: SocketAddr,
    pub from: SocketAddr,
    pub bytes: BytesMut,
}

#[derive(Default)]
pub(crate) struct Servers {
    routes: Routes,
    /// This side's sockets, the preferred one first.
    sockets: Vec<SocketAddr>,
    /// Where each server is, once its name was looked up, and its login.
    asked: Vec<Option<Login>>,
    talks: Vec<Talk>,
    /// Each socket with an address that others see it at.
    seen: HashSet<(SocketAddr, SocketAddr)>,
    found: VecDeque<Found>,
    ended: bool,
    candidates: u32,
    arrived: VecDeque<Arrived>,
    outgoing: VecDeque<Outgoing>,
}

type Login = Option<(String, String)>;

/// Where a server is.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Place {
    pub at: SocketAddr,
    /// The address of this computer that leads there, when it is known.
    pub from: Option<IpAddr>,
}

/// What one socket and one server have to say to each other.
struct Talk {
    client: Client,
    at: SocketAddr,
    server: SocketAddr,
    /// What it still waits for: its address, and one at the relay.
    binding: Option<TransactionId>,
    allocating: Option<TransactionId>,
    /// When it stops waiting.
    until: Instant,
    relay: Option<Relay>,
    /// Nothing more is wanted of it.
    useless: bool,
}

struct Relay {
    address: SocketAddr,
    /// The relay lets packets through to an IP address, not to one of its ports.
    asked: HashMap<TransactionId, IpAddr>,
    refused: HashSet<IpAddr>,
    waiting: VecDeque<Outgoing>,
}

impl Servers {
    /// Starts with the sockets' own addresses. `addresses` belong to `servers`; what
    /// each name means comes later, with [`Self::looked_up`].
    pub(crate) fn new(
        routes: Routes,
        sockets: Vec<SocketAddr>,
        servers: &[Server],
        addresses: &[Address],
    ) -> Self {
        let mut this = Self {
            routes,
            sockets,
            ..Self::default()
        };
        if routes == Routes::All {
            for (index, at) in this.sockets.clone().into_iter().enumerate() {
                this.route(HOST, index, at, "host");
            }
        }
        let servers = servers.iter().zip(addresses);
        this.asked = servers
            .map(|(server, address)| {
                // Without a way to use it, or a reason to.
                let useless = !address.plain || (routes == Routes::RelayOnly && !address.relays);
                (!useless).then(|| server.login.clone())
            })
            .collect();
        this.end_when_done();
        this
    }

    /// Whether this server's name is worth looking up.
    pub(crate) fn wants(&self, server: usize) -> bool {
        self.asked.get(server).is_some_and(Option::is_some)
    }

    /// The addresses of a server's name, one of each kind, or none when it has none.
    pub(crate) fn looked_up(&mut self, now: Instant, server: usize, places: &[Place]) {
        let Some(login) = self.asked.get_mut(server).and_then(Option::take) else {
            return;
        };
        for place in places {
            let kind = |at: &&SocketAddr| at.is_ipv4() == place.at.is_ipv4();
            let sockets: Vec<_> = self.sockets.iter().filter(kind).copied().collect();
            let leads = sockets
                .iter()
                .position(|at| Some(at.ip()) == place.from)
                .unwrap_or(0);
            for (index, at) in sockets.into_iter().enumerate() {
                // Only one address at a relay: they are counted there, and this computer
                // may have many of its own.
                let login = login.as_ref().filter(|_| index == leads);
                if self.routes == Routes::All || login.is_some() {
                    self.talk(now, at, place.at, login);
                }
            }
        }
        self.collect();
        self.end_when_done();
    }

    fn talk(
        &mut self,
        now: Instant,
        at: SocketAddr,
        to: SocketAddr,
        login: Option<&(String, String)>,
    ) {
        let known = self
            .talks
            .iter()
            .position(|talk| (talk.at, talk.server) == (at, to));
        let known = match known {
            // Two names of one server, or its two kinds of help.
            Some(known) if login.is_none() || self.talks[known].relays() => return,
            known => known,
        };
        let (username, password) = login.cloned().unwrap_or_default();
        let config = ClientConfig {
            stun_serv_addr: to.to_string(),
            turn_serv_addr: to.to_string(),
            local_addr: at,
            transport_protocol: TransportProtocol::UDP,
            username,
            password,
            ..Default::default()
        };
        let Some(mut client) = crypto().and_then(|crypto| Client::new(config, crypto).ok()) else {
            log::warn!("rge-net: a server could not be used");
            return;
        };
        let mut binding = None;
        if self.routes == Routes::All && known.is_none() {
            binding = client.send_binding_request(now).ok();
        }
        let allocating = login.and_then(|_| client.allocate(now).ok());
        let talk = Talk {
            client,
            at,
            server: to,
            binding,
            allocating,
            until: now + LONGEST_ANSWER,
            relay: None,
            useless: false,
        };
        self.talks.push(talk);
    }

    /// Whether this packet is not for the connection.
    pub(crate) fn receive(
        &mut self,
        now: Instant,
        at: SocketAddr,
        from: SocketAddr,
        bytes: &[u8],
    ) -> bool {
        let is_from = |talk: &Talk| (talk.at, talk.server) == (at, from);
        if !self.talks.iter().any(is_from) {
            return self.routes == Routes::RelayOnly;
        }
        // An answer that comes too late does not count.
        self.give_up_late(now);
        for talk in &mut self.talks {
            if !is_from(talk) {
                continue;
            }
            let transport = TransportContext {
                local_addr: at,
                peer_addr: from,
                ecn: None,
                transport_protocol: TransportProtocol::UDP,
            };
            let packet = TaggedBytesMut {
                now,
                transport,
                message: BytesMut::from(bytes),
            };
            if talk.client.handle_read(packet).is_err() {
                log::debug!("rge-net: a packet from a server was not understood");
            }
        }
        self.settle(now);
        true
    }

    /// Gives a packet back that leaves from a socket of this side, and passes the others
    /// on to their relay.
    pub(crate) fn send(&mut self, now: Instant, packet: Outgoing) -> Option<Outgoing> {
        for talk in &mut self.talks {
            if talk
                .relay
                .as_ref()
                .is_some_and(|relay| relay.address == packet.from)
            {
                talk.pass_on(now, packet);
                self.collect();
                return None;
            }
        }
        // Whatever made it, a direct packet would show this side's address.
        (self.routes == Routes::All).then_some(packet)
    }

    pub(crate) fn next_tick(&mut self) -> Option<Instant> {
        let ticks = self.talks.iter_mut().flat_map(|talk| {
            let until = talk.busy().then_some(talk.until);
            [talk.client.poll_timeout(), until]
        });
        ticks.flatten().min()
    }

    pub(crate) fn tick(&mut self, now: Instant) {
        self.give_up_late(now);
        for talk in &mut self.talks {
            if talk.client.poll_timeout().is_some_and(|at| at <= now)
                && talk.client.handle_timeout(now).is_err()
            {
                log::debug!("rge-net: a timer of a server failed");
            }
        }
        self.settle(now);
    }

    pub(crate) fn poll_found(&mut self) -> Option<Found> {
        self.found.pop_front()
    }

    pub(crate) fn poll_arrived(&mut self) -> Option<Arrived> {
        self.arrived.pop_front()
    }

    pub(crate) fn poll_outgoing(&mut self) -> Option<Outgoing> {
        self.outgoing.pop_front()
    }

    /// Gives the addresses at the relays back. What was sent before still leaves first.
    pub(crate) fn close(&mut self, now: Instant) {
        for talk in &mut self.talks {
            if let Some(relay) = talk.relay.take() {
                let _ = talk
                    .client
                    .relay(relay.address)
                    .and_then(|mut relay| relay.close(now));
            }
        }
        self.collect();
        self.talks.clear();
        self.asked.clear();
    }

    fn give_up_late(&mut self, now: Instant) {
        for talk in &mut self.talks {
            if talk.busy() && talk.until <= now {
                (talk.binding, talk.allocating) = (None, None);
                log::warn!("rge-net: a server did not answer in time");
            }
        }
    }

    /// Takes everything the clients have to say.
    fn settle(&mut self, now: Instant) {
        for index in 0..self.talks.len() {
            while let Some(event) = self.talks[index].client.poll_event() {
                self.heard(now, index, event);
            }
        }
        self.collect();
        self.talks.retain(|talk| !talk.useless);
        self.end_when_done();
    }

    fn collect(&mut self) {
        for talk in &mut self.talks {
            while let Some(packet) = talk.client.poll_write() {
                self.outgoing.push_back(Outgoing {
                    from: packet.transport.local_addr,
                    to: packet.transport.peer_addr,
                    bytes: packet.message,
                });
            }
        }
    }

    fn heard(&mut self, now: Instant, index: usize, event: Event) {
        let talk = &mut self.talks[index];
        let at = talk.at;
        let socket = self
            .sockets
            .iter()
            .position(|socket| *socket == at)
            .unwrap_or(0);
        match event {
            Event::BindingResponse(id, seen) if talk.binding == Some(id) => {
                talk.binding = None;
                // Without a router in between it is the socket's own.
                if seen != at && self.seen.insert((at, seen)) {
                    let kind = format!("srflx raddr {} rport {}", at.ip(), at.port());
                    self.route(SEEN_BY_OTHERS, socket, seen, &kind);
                }
            }
            Event::AllocateResponse(id, address) if talk.allocating == Some(id) => {
                talk.allocating = None;
                talk.relay = Some(Relay {
                    address,
                    asked: HashMap::new(),
                    refused: HashSet::new(),
                    waiting: VecDeque::new(),
                });
                // The related address would be this side's own.
                self.route(RELAYED, socket, address, "relay raddr 0.0.0.0 rport 9");
            }
            Event::AllocateResponse(_, address) => {
                // Too late to be of use, so somebody else may have it. The client would keep
                // it when this gets lost, so it goes too.
                talk.useless = true;
                let _ = talk
                    .client
                    .relay(address)
                    .and_then(|mut relay| relay.close(now));
            }
            Event::AllocateError(id, error) if talk.allocating == Some(id) => {
                talk.allocating = None;
                match error {
                    Error::ErrTurnAllocateRejected { code, .. } => {
                        log::warn!("rge-net: a relay refused this player with error {code}");
                    }
                    _ => log::warn!("rge-net: a relay gave no address"),
                }
            }
            Event::BindingError(id, _) | Event::TransactionTimeout(id) => talk.gave_up(id),
            Event::CreatePermissionResponse(id, peer) => talk.let_through(now, id, peer.ip()),
            Event::CreatePermissionError(id, _) => talk.refuse(id),
            Event::DataIndicationOrChannelData(_, from, bytes) => {
                if let Some(relay) = &talk.relay {
                    self.arrived.push_back(Arrived {
                        at: relay.address,
                        from,
                        bytes,
                    });
                }
            }
            // The client tries again by itself, and without the relay the connection ends.
            _ => {}
        }
    }

    /// Notes a route. The system lists its preferred addresses first, and so does the priority.
    fn route(&mut self, kind: u32, socket: usize, at: SocketAddr, text: &str) {
        self.candidates += 1;
        let priority = (kind << 24) + ((u32::from(u16::MAX) - socket as u32) << 8) + 255;
        self.found.push_back(Found::Route(format!(
            "candidate:{} 1 udp {priority} {} {} typ {text}",
            self.candidates,
            at.ip(),
            at.port()
        )));
    }

    fn end_when_done(&mut self) {
        if self.ended || self.asked.iter().any(Option::is_some) || self.talks.iter().any(Talk::busy)
        {
            return;
        }
        self.ended = true;
        let relay = self.talks.iter().any(|talk| talk.relay.is_some());
        self.found.push_back(match self.routes {
            Routes::RelayOnly if !relay => Found::NoRelay,
            _ => Found::End,
        });
    }
}

impl Talk {
    fn busy(&self) -> bool {
        self.binding.is_some() || self.allocating.is_some()
    }

    fn relays(&self) -> bool {
        self.allocating.is_some() || self.relay.is_some()
    }

    fn pass_on(&mut self, now: Instant, packet: Outgoing) {
        let Some(relay) = &mut self.relay else { return };
        if relay.refused.contains(&packet.to.ip()) {
            return;
        }
        let Ok(mut client) = self.client.relay(relay.address) else {
            return;
        };
        match client.send_to(now, &packet.bytes, packet.to) {
            Err(Error::ErrNoPermission) => {
                // Nothing when it was already asked.
                if let Ok(Some(id)) = client.create_permission(now, packet.to) {
                    relay.asked.insert(id, packet.to.ip());
                }
                if relay.waiting.len() == MOST_WAITING {
                    relay.waiting.pop_front();
                }
                relay.waiting.push_back(packet);
            }
            Err(_) => log::debug!("rge-net: a packet could not go through the relay"),
            Ok(()) => {}
        }
    }

    /// The relay lets packets through to `ip` from now on: all that wait for it go,
    /// whatever their port.
    fn let_through(&mut self, now: Instant, id: TransactionId, ip: IpAddr) {
        let Some(relay) = &mut self.relay else { return };
        relay.asked.remove(&id);
        let (free, waiting) = std::mem::take(&mut relay.waiting)
            .into_iter()
            .partition(|packet| packet.to.ip() == ip);
        relay.waiting = waiting;
        let free: VecDeque<_> = free;
        for packet in free {
            self.pass_on(now, packet);
        }
    }

    /// The relay does not pass anything on to that address, so it is not asked again for
    /// every packet.
    fn refuse(&mut self, id: TransactionId) {
        let Some(relay) = &mut self.relay else { return };
        if let Some(ip) = relay.asked.remove(&id) {
            relay.refused.insert(ip);
            relay.waiting.retain(|packet| packet.to.ip() != ip);
        }
    }

    fn gave_up(&mut self, id: TransactionId) {
        if self.binding == Some(id) {
            self.binding = None;
            log::debug!("rge-net: a server did not say which address others see");
        } else if self.allocating == Some(id) {
            self.allocating = None;
            log::warn!("rge-net: a relay did not answer");
        } else if let Some(relay) = &mut self.relay {
            // The next packet asks again.
            relay.asked.remove(&id);
        }
    }
}

fn crypto() -> Option<Arc<dyn RTCCryptoProvider>> {
    rtc::crypto::default_provider().ok()
}
