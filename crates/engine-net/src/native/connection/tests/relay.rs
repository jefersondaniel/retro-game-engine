//! Two players behind routers, with a real relay server between them, over the same
//! kind of network made of queues.

use std::collections::HashMap;
use std::sync::Arc;

use rtc::stun::integrity::MessageIntegrity;
use rtc::turn::server::{AllocationId, Authenticator, Event as Told, Server as Turn, ServerConfig};

use super::*;
use crate::native::servers::{Found, Place, Servers};
use crate::server::{read_all, Routes, Server};

const SERVER: ([u8; 4], u16) = ([203, 0, 113, 1], 3478);

fn server() -> SocketAddr {
    SERVER.into()
}

struct Login {
    lets_through: bool,
}

impl Authenticator for Login {
    fn credential_key(&self, username: &str, realm: &str) -> Option<Vec<u8>> {
        let crypto = rtc::crypto::default_provider().unwrap();
        let [user, realm, password] = [username, realm, "secret"].map(str::to_owned);
        (username == "player")
            .then(|| {
                MessageIntegrity::long_term_integrity_key(user, realm, password, crypto.crypto())
            })?
            .ok()
    }

    fn allow_peer(&self, _: &str, _: SocketAddr) -> bool {
        self.lets_through
    }
}

/// How a player's router treats what comes from outside.
#[derive(Clone, Copy, PartialEq)]
enum Router {
    /// Everything to the address that it gave the player arrives.
    Open,
    /// Only what a server answers.
    Strict,
}

struct Net {
    now: Instant,
    ends: [End; 2],
    router: Router,
    turn: Turn,
    relays: HashMap<SocketAddr, AllocationId>,
    next_port: u16,
    /// When, from, to, bytes. Addresses as seen outside.
    flying: Vec<(Instant, SocketAddr, SocketAddr, BytesMut)>,
    server_answers: bool,
    server_delay: Duration,
    /// The players are in one network.
    neighbours: bool,
    /// Of a hundred packets, how many are lost.
    lost: u64,
    random: u64,
    signals: Vec<String>,
    /// Signals that name a relay, and for whom. They wait here when the test wants that.
    late_relays: Option<Vec<(usize, String)>>,
    /// Where the relay passed packets on to.
    passed_on: Vec<SocketAddr>,
    /// Packets that left a player for anywhere but the server.
    direct: usize,
}

impl Net {
    fn new(router: Router, routes: Routes, password: &str, lets_through: bool) -> Self {
        Self::with_routes(router, [routes; 2], password, lets_through)
    }

    fn with_routes(
        router: Router,
        routes: [Routes; 2],
        password: &str,
        lets_through: bool,
    ) -> Self {
        let now = Instant::now();
        let servers = [
            Server::stun("stun:help.example"),
            Server::turn("turn:help.example", "player", password),
        ];
        let end = |side, routes, last: u8| {
            let addresses = read_all(&servers, routes).unwrap();
            let address = SocketAddr::from(([192, 168, last, 7], 5000));
            let mut connection = Connection::new(side, routes, 0x1234, TIMES, now).unwrap();
            connection.use_servers(
                now,
                Servers::new(routes, vec![address], &servers, &addresses),
            );
            End {
                connection,
                address,
                events: Vec::new(),
                takes_events: true,
                hides_address: false,
            }
        };
        let crypto = rtc::crypto::default_provider().unwrap();
        let login = Arc::new(Login { lets_through });
        Self {
            now,
            ends: [
                end(Side::Offer, routes[0], 1),
                end(Side::Answer, routes[1], 2),
            ],
            router,
            turn: Turn::new(ServerConfig::default(), login, crypto, now).unwrap(),
            relays: HashMap::new(),
            next_port: 40000,
            flying: Vec::new(),
            server_answers: true,
            server_delay: Duration::from_millis(20),
            neighbours: false,

            lost: 0,
            random: 7,
            signals: Vec::new(),
            late_relays: None,
            passed_on: Vec::new(),
            direct: 0,
        }
    }

    fn names_are_known(&mut self) {
        let place = Place {
            at: server(),
            from: None,
        };
        for end in &mut self.ends {
            for name in 0..2 {
                end.connection.looked_up(self.now, name, &[place]);
            }
        }
    }

    /// The address that a player's router shows to others.
    fn outside(me: usize) -> SocketAddr {
        ([198, 51, 100, me as u8 + 1], 6000).into()
    }

    fn fly(&mut self, from: SocketAddr, to: SocketAddr, bytes: BytesMut) {
        self.random = self
            .random
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        if (self.random >> 33) % 100 >= self.lost {
            let to_server = from == server() || to == server();
            let delay = [Duration::from_millis(20), self.server_delay][usize::from(to_server)];
            self.flying.push((self.now + delay, from, to, bytes));
        }
    }

    fn collect(&mut self) {
        for me in 0..2 {
            while let Some(event) = self.ends[me].connection.poll_event(self.now) {
                match event {
                    Event::Signal(text) => {
                        let names_relay = text.contains("typ relay");
                        if let Some(late) = self.late_relays.as_mut().filter(|_| names_relay) {
                            late.push((1 - me, text));
                            continue;
                        }
                        self.ends[1 - me].connection.signal(self.now, &text);
                        self.signals.push(text);
                    }
                    event => self.ends[me].events.push(event),
                }
            }
            while let Some(packet) = self.ends[me].connection.poll_outgoing() {
                assert_eq!(packet.from, self.ends[me].address, "it has no other socket");
                self.direct += usize::from(packet.to != server());
                let inside = self.neighbours && packet.to == self.ends[1 - me].address;
                let from = if inside {
                    packet.from
                } else {
                    Self::outside(me)
                };
                self.fly(from, packet.to, packet.bytes);
            }
        }
        while let Some(told) = self.turn.poll_event() {
            match told {
                Told::AllocateRelay { allocation_id, .. } => {
                    self.next_port += 1;
                    let at = SocketAddr::from((SERVER.0, self.next_port));
                    self.relays.insert(at, allocation_id);
                    self.turn
                        .complete_allocate(self.now, allocation_id, Ok(at))
                        .unwrap();
                }
                Told::ReleaseRelay { allocation_id } => {
                    self.relays.retain(|_, id| *id != allocation_id);
                }
                Told::SendToClient { transport, data } => {
                    self.fly(transport.local_addr, transport.peer_addr, data);
                }
                Told::SendToPeer {
                    allocation_id,
                    peer,
                    data,
                } => {
                    let from = self.relays.iter().find(|(_, id)| **id == allocation_id);
                    let from = *from.unwrap().0;
                    self.passed_on.push(peer);
                    self.fly(from, peer, data);
                }
                _ => {}
            }
        }
    }

    fn deliver(&mut self, from: SocketAddr, to: SocketAddr, bytes: &[u8]) {
        let now = self.now;
        if to == server() {
            if self.server_answers {
                let transport = TransportContext {
                    local_addr: to,
                    peer_addr: from,
                    ecn: None,
                    transport_protocol: TransportProtocol::UDP,
                };
                let _ = self.turn.handle_datagram(now, transport, bytes);
            }
        } else if let Some(id) = self.relays.get(&to) {
            self.turn.handle_peer_data(now, *id, from, bytes).unwrap();
        } else if let Some(me) = (0..2).find(|me| Self::outside(*me) == to) {
            if self.router == Router::Open || from == server() {
                let address = self.ends[me].address;
                self.ends[me].connection.receive(now, address, from, bytes);
            }
        }
        if let Some(me) = (0..2).find(|me| self.neighbours && self.ends[*me].address == to) {
            self.ends[me].connection.receive(now, to, from, bytes);
        }
        // Everything else went to an address in a player's own network.
    }

    fn run(&mut self, seconds: f64) {
        let end = self.now + Duration::from_secs_f64(seconds);
        for _ in 0..1_000_000 {
            self.collect();
            self.collect();
            let ticks = [0, 1].map(|me| self.ends[me].connection.next_tick());
            let times = self.flying.iter().map(|flying| flying.0);
            let next = times.chain(ticks.into_iter().flatten()).min();
            let Some(next) = next.filter(|next| *next <= end) else {
                self.now = end;
                return;
            };
            self.now = self.now.max(next);
            let now = self.now;
            let _ = self.turn.handle_timeout(now);
            let (due, later) = std::mem::take(&mut self.flying)
                .into_iter()
                .partition(|flying| flying.0 <= now);
            self.flying = later;
            for (_, from, to, bytes) in due {
                self.deliver(from, to, &bytes);
            }
            for me in [0, 1] {
                if ticks[me].is_some_and(|at| at <= now) {
                    self.ends[me].connection.tick(now);
                }
            }
        }
        panic!("the connection spins");
    }

    fn connect(&mut self) {
        self.names_are_known();
        self.run(5.0);
        for end in &mut self.ends {
            assert_eq!(end.events, [Event::Connected]);
            end.events.clear();
        }
    }

    fn paths(&self) -> [Option<Path>; 2] {
        [0, 1].map(|me| self.ends[me].connection.path())
    }

    /// Everything the players say arrives, both ways.
    fn talk(&mut self) {
        for n in 0..50u8 {
            for end in &mut self.ends {
                let size = if n % 10 == 0 { MESSAGE_LIMIT } else { 100 };
                end.connection
                    .send_message(self.now, &vec![n; size])
                    .unwrap();
                end.connection
                    .send_datagram(self.now, &[n; DATAGRAM_LIMIT])
                    .unwrap();
            }
            self.run(0.1);
        }
        self.run(10.0);
        for end in &mut self.ends {
            let events = std::mem::take(&mut end.events);
            let messages = events.iter().filter_map(|event| match event {
                Event::Message(message) => Some(message[0]),
                Event::Datagram(_) => None,
                event => panic!("{event:?}"),
            });
            assert!(messages.eq(0..50));
            let datagrams = events
                .iter()
                .filter(|event| matches!(event, Event::Datagram(_)));
            assert!(datagrams.count() >= if self.lost == 0 { 50 } else { 25 });
        }
    }
}

#[test]
fn players_behind_open_routers_meet_without_the_relay() {
    let mut net = Net::new(Router::Open, Routes::All, "secret", true);
    net.connect();
    let direct = net.direct;
    net.talk();
    assert!(net.direct > direct + 100, "it goes from router to router");
    assert!(net.paths().iter().all(|path| *path == Some(Path::Direct)));
}

#[test]
fn players_behind_strict_routers_meet_at_the_relay() {
    let mut net = Net::new(Router::Strict, Routes::All, "secret", true);
    assert_eq!(net.paths(), [None; 2]);
    net.connect();
    net.talk();
    assert_eq!(net.paths(), [Some(Path::Relayed); 2]);
    net.lost = 5;
    net.talk();
}

/// The other side's relay can be faster than whoever carries the signals.
#[test]
fn a_relay_that_is_named_late_is_still_a_relay() {
    let routes = [Routes::RelayOnly, Routes::All];
    let mut net = Net::with_routes(Router::Open, routes, "secret", true);
    net.late_relays = Some(Vec::new());
    net.connect();
    let late = net.late_relays.take().unwrap();
    assert!(!late.is_empty());
    for (to, signal) in late {
        net.ends[to].connection.signal(net.now, &signal);
    }
    assert_eq!(net.paths(), [Some(Path::Relayed); 2]);
}

#[test]
fn a_relayed_link_outlives_every_permission_and_gives_its_address_back() {
    let mut net = Net::new(Router::Strict, Routes::RelayOnly, "secret", true);
    net.connect();
    assert_eq!(net.turn.allocation_count(), 2);
    net.run(45.0 * 60.0);
    net.talk();
    net.ends[0].connection.close(net.now, CloseReason::Closed);
    net.run(1.0);
    assert_eq!(net.ends[1].events, [Event::Closed(CloseReason::PeerLeft)]);
    assert_eq!(net.turn.allocation_count(), 0);
}

#[test]
fn the_goodbye_can_be_sent_again_before_the_relay_lets_go() {
    let mut net = Net::new(Router::Strict, Routes::RelayOnly, "secret", true);
    net.connect();
    let leaving = &mut net.ends[0].connection;
    leaving.close(net.now, CloseReason::Closed);
    let goodbye: Vec<_> = std::iter::from_fn(|| leaving.poll_packet()).collect();
    assert!(!goodbye.is_empty());
    for packet in goodbye {
        net.deliver(Net::outside(0), packet.to, &packet.bytes);
    }
    assert_eq!(net.turn.allocation_count(), 2);
    net.run(1.0);
    assert_eq!(net.ends[1].events, [Event::Closed(CloseReason::PeerLeft)]);
    assert_eq!(net.turn.allocation_count(), 0);
}

#[test]
fn relay_only_shows_the_other_player_no_address() {
    // The routers would let them meet directly.
    let mut net = Net::new(Router::Open, Routes::RelayOnly, "secret", true);
    net.names_are_known();
    net.run(1.5);
    assert_eq!(
        net.ends[0].events,
        [Event::Connected],
        "it waits for no better route"
    );
    net.ends.iter_mut().for_each(|end| end.events.clear());
    net.talk();
    assert_eq!(net.direct, 0);
    for signal in &net.signals {
        for own in ["192.168.", "198.51.100."] {
            assert!(!signal.contains(own), "{signal}");
        }
    }
    // Nor does it listen to one who guesses it.
    let [ours, _] = &mut net.ends;
    let guesses = Net::outside(1);
    assert!(ours
        .connection
        .servers
        .receive(net.now, ours.address, guesses, b"hello"));
}

#[test]
fn names_that_are_known_late_are_no_problem() {
    let mut net = Net::new(Router::Strict, Routes::All, "secret", true);
    net.run(8.0);
    net.connect();
}

#[test]
fn without_a_working_relay_the_link_says_so() {
    let no_relay = [Event::Closed(crate::server::NO_RELAY)];
    let mut wrong_password = Net::new(Router::Open, Routes::RelayOnly, "wrong", true);
    wrong_password.names_are_known();
    wrong_password.run(1.0);
    assert_eq!(wrong_password.ends[0].events, no_relay);

    let mut no_such_name = Net::new(Router::Open, Routes::RelayOnly, "secret", true);
    for server in 0..2 {
        let now = no_such_name.now;
        no_such_name.ends[0].connection.looked_up(now, server, &[]);
    }
    no_such_name.run(0.1);
    assert_eq!(no_such_name.ends[0].events, no_relay);

    let mut silent = Net::new(Router::Strict, Routes::All, "secret", true);
    silent.server_answers = false;
    silent.names_are_known();
    silent.run(31.0);
    assert_eq!(
        silent.ends[0].events.len(),
        1,
        "{:?}",
        silent.ends[0].events
    );

    // It answers and lets nobody through.
    let mut closed = Net::new(Router::Strict, Routes::All, "secret", false);
    closed.names_are_known();
    closed.run(31.0);
    assert_eq!(
        closed.ends[0].events.len(),
        1,
        "{:?}",
        closed.ends[0].events
    );
}

/// The relay's leave is for an IP address, and the other player may use several ports of it.
#[test]
fn packets_that_wait_for_the_relay_go_to_each_port() {
    let mut net = Net::new(Router::Strict, Routes::RelayOnly, "secret", true);
    net.connect();
    let from = *net.relays.keys().next().unwrap();
    let to = [1111, 2222].map(|port| SocketAddr::from(([198, 51, 100, 77], port)));
    for end in &mut net.ends {
        for to in to {
            let packet = Outgoing {
                from,
                to,
                bytes: BytesMut::from(&b"hello"[..]),
            };
            assert!(end.connection.servers.send(net.now, packet).is_none());
        }
    }
    net.run(0.5);
    let mut passed_on = net.passed_on.clone();
    passed_on.retain(|at| to.contains(at));
    assert_eq!(passed_on, to);
}

#[test]
fn one_address_at_the_relay_is_enough() {
    let servers = [Server::turn("turn:192.0.2.1", "player", "secret")];
    let addresses = read_all(&servers, Routes::All).unwrap();
    let sockets = [1, 2, 3].map(|n| SocketAddr::from(([10, 0, n, 1], 5000)));
    let mut asking = Servers::new(Routes::All, sockets.to_vec(), &servers, &addresses);
    let place = Place {
        at: ([192, 0, 2, 1], 3478).into(),
        from: Some(sockets[1].ip()),
    };
    asking.looked_up(Instant::now(), 0, &[place]);
    let from: Vec<_> = std::iter::from_fn(|| asking.poll_outgoing())
        .map(|p| p.from)
        .collect();
    // Each asks for its own address, and the one that leads there also for the relay's.
    assert_eq!(from, [sockets[0], sockets[1], sockets[1], sockets[2]]);
}

/// Its client drops the request then and says nothing more about it.
#[test]
fn a_relay_that_answers_nonsense_is_given_up() {
    use rtc::stun::message::{Message, MessageType, CLASS_SUCCESS_RESPONSE, METHOD_ALLOCATE};
    let servers = [Server::turn("turn:192.0.2.1", "player", "secret")];
    let addresses = read_all(&servers, Routes::RelayOnly).unwrap();
    let at = SocketAddr::from(([10, 0, 0, 1], 5000));
    let mut asking = Servers::new(Routes::RelayOnly, vec![at], &servers, &addresses);
    let now = Instant::now();
    let place = Place {
        at: ([192, 0, 2, 1], 3478).into(),
        from: None,
    };
    asking.looked_up(now, 0, &[place]);
    let mut request = Message::new();
    request.raw = asking.poll_outgoing().unwrap().bytes.to_vec();
    request.decode().unwrap();
    let mut nonsense = Message::new();
    let kind = MessageType::new(METHOD_ALLOCATE, CLASS_SUCCESS_RESPONSE);
    nonsense
        .build(&[Box::new(request.transaction_id), Box::new(kind)])
        .unwrap();
    assert!(asking.receive(now, at, place.at, &nonsense.raw));
    assert_eq!(asking.poll_found(), None);
    let until = asking.next_tick().unwrap();
    assert!(until <= now + Duration::from_secs(10));
    // Somebody else's packet at that very moment does not make it forget.
    let stranger = SocketAddr::from(([192, 0, 2, 99], 1));
    asking.receive(until, at, stranger, b"hello");
    assert_eq!(asking.next_tick(), Some(until));
    asking.tick(until);
    assert_eq!(asking.poll_found(), Some(Found::NoRelay));
    assert_eq!(asking.next_tick(), None);
}

#[test]
fn an_address_that_a_relay_gives_too_late_is_not_kept() {
    let mut net = Net::new(Router::Strict, Routes::All, "secret", true);
    net.neighbours = true;
    net.server_delay = Duration::from_millis(3500);
    net.connect();
    // Two questions and answers of seven seconds each.
    net.run(9.5);
    assert_eq!(net.turn.allocation_count(), 2);
    // The relay never hears that nobody wants them.
    net.server_answers = false;
    net.run(60.0);
    net.server_answers = true;
    net.run(700.0);
    assert_eq!(net.turn.allocation_count(), 0, "somebody kept them alive");
    net.talk();
}

#[test]
fn an_answer_after_the_deadline_does_not_count() {
    use rtc::stun::message::{Message, BINDING_SUCCESS};
    use rtc::stun::xoraddr::XorMappedAddress;
    let servers = [Server::stun("stun:192.0.2.1")];
    let addresses = read_all(&servers, Routes::All).unwrap();
    let at = SocketAddr::from(([10, 0, 0, 1], 5000));
    let place = Place {
        at: ([192, 0, 2, 1], 3478).into(),
        from: None,
    };
    for (after, routes) in [(9_999, 2), (10_001, 1)] {
        let mut asking = Servers::new(Routes::All, vec![at], &servers, &addresses);
        let now = Instant::now();
        asking.looked_up(now, 0, &[place]);
        let mut request = Message::new();
        request.raw = asking.poll_outgoing().unwrap().bytes.to_vec();
        request.decode().unwrap();
        let mut answer = Message::new();
        let seen = XorMappedAddress {
            ip: [198, 51, 100, 1].into(),
            port: 6000,
        };
        let parts: [Box<dyn rtc::stun::message::Setter>; 3] = [
            Box::new(request.transaction_id),
            Box::new(BINDING_SUCCESS),
            Box::new(seen),
        ];
        answer.build(&parts).unwrap();
        asking.receive(
            now + Duration::from_millis(after),
            at,
            place.at,
            &answer.raw,
        );
        let found: Vec<_> = std::iter::from_fn(|| asking.poll_found()).collect();
        assert_eq!(found.len(), routes + 1, "{found:?}");
        assert_eq!(found.last(), Some(&Found::End));
    }
}
