//! Two real connections over a network made of queues, with a clock of its own.
//! Nothing here waits, so minutes of a link take a moment.

use super::*;

mod relay;

const TIMES: Times = Times {
    connect: Duration::from_secs(30),
    silence: Duration::from_secs(10),
};

/// What the network does to packets.
#[derive(Clone, Copy, Default)]
struct Weather {
    delay: Duration,
    /// Extra delay, up to this, that puts packets out of order.
    jitter: Duration,
    /// Of a hundred packets, how many are lost and how many come twice.
    lost: u64,
    doubled: u64,
}

struct World {
    now: Instant,
    ends: [End; 2],
    weather: Weather,
    /// When, to whom, and what.
    flying: Vec<(Instant, usize, Outgoing)>,
    random: u64,
    carry_signals: bool,
    /// The first end sends as many datagrams of this size as fit, like the network
    /// thread: whenever something happened and before it sends packets.
    flood: Option<usize>,
    /// Nothing that this end sends arrives.
    muted: Option<usize>,
}

struct End {
    connection: Connection,
    address: SocketAddr,
    events: Vec<Event>,
    takes_events: bool,
    hides_address: bool,
}

impl World {
    fn new(weather: Weather, seed: u64) -> Self {
        Self::with_times(weather, seed, [TIMES; 2])
    }

    fn with_times(weather: Weather, seed: u64, times: [Times; 2]) -> Self {
        let now = Instant::now();
        let end = |side, times, last: u8| End {
            connection: Connection::new(side, Routes::All, 0x1234, times, now).unwrap(),
            address: SocketAddr::from(([192, 0, 2, last], 5000)),
            events: Vec::new(),
            takes_events: true,
            hides_address: false,
        };
        let mut world = Self {
            now,
            ends: [
                end(Side::Offer, times[0], 1),
                end(Side::Answer, times[1], 2),
            ],
            weather,
            flying: Vec::new(),
            random: seed * 2 + 1,
            carry_signals: true,
            muted: None,
            flood: None,
        };
        for end in &mut world.ends {
            let ip = end.address.ip();
            end.connection.add_route(
                now,
                format!("candidate:1 1 udp 2130706431 {ip} 5000 typ host"),
            );
            end.connection.end_routes(now);
        }
        world
    }

    fn connected(weather: Weather, seed: u64) -> Self {
        let mut world = Self::new(weather, seed);
        world.run(20.0);
        for end in &mut world.ends {
            assert_eq!(end.events, [Event::Connected], "seed {seed}");
            end.events.clear();
        }
        world
    }

    /// A number below `limit` (xorshift).
    fn roll(&mut self, limit: u64) -> u64 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 7;
        self.random ^= self.random << 17;
        (self.random >> 8) % limit.max(1)
    }

    fn collect(&mut self) {
        for me in 0..2 {
            while self.ends[me].takes_events {
                let Some(event) = self.ends[me].connection.poll_event(self.now) else {
                    break;
                };
                match event {
                    Event::Signal(text) if self.carry_signals => {
                        let ip = self.ends[me].address.ip().to_string();
                        let hide = self.ends[me].hides_address && text.contains("candidate");
                        let text = if hide {
                            text.replace(&ip, "0a1b.local")
                        } else {
                            text
                        };
                        self.ends[1 - me].connection.signal(self.now, &text);
                    }
                    event => self.ends[me].events.push(event),
                }
            }
        }
        if let Some(size) = self.flood {
            let connection = &mut self.ends[0].connection;
            for _ in 0..128 {
                if connection.takes_datagrams() {
                    connection.send_datagram(self.now, &vec![0; size]).unwrap();
                }
            }
        }
        for me in 0..2 {
            while let Some(packet) = self.ends[me].connection.poll_outgoing() {
                assert_eq!(packet.from, self.ends[me].address);
                assert!(
                    packet.bytes.len() <= 1280,
                    "{} bytes in a packet",
                    packet.bytes.len()
                );
                let copies = match self.roll(100) {
                    _ if self.muted == Some(me) => 0,
                    roll if roll < self.weather.lost => 0,
                    roll if roll < self.weather.lost + self.weather.doubled => 2,
                    _ => 1,
                };
                for _ in 0..copies {
                    let extra = self.roll(self.weather.jitter.as_micros() as u64);
                    let at = self.now + self.weather.delay + Duration::from_micros(extra);
                    let (from, to, bytes) = (packet.from, packet.to, packet.bytes.clone());
                    self.flying.push((at, 1 - me, Outgoing { from, to, bytes }));
                }
            }
        }
    }

    fn run(&mut self, seconds: f64) {
        let end = self.now + Duration::from_secs_f64(seconds);
        for _ in 0..1_000_000 {
            // Until neither end has anything to say at this moment.
            self.collect();
            self.collect();
            let ticks = [0, 1].map(|me| self.ends[me].connection.next_tick());
            let next = self
                .flying
                .iter()
                .map(|(at, ..)| *at)
                .chain(ticks.into_iter().flatten())
                .min();
            let Some(next) = next.filter(|next| *next <= end) else {
                self.now = end;
                return;
            };
            self.now = self.now.max(next);
            let now = self.now;
            let (due, later) = std::mem::take(&mut self.flying)
                .into_iter()
                .partition(|f| f.0 <= now);
            self.flying = later;
            for (_, to, packet) in due {
                self.ends[to]
                    .connection
                    .receive(now, packet.to, packet.from, &packet.bytes);
            }
            for me in [0, 1] {
                if ticks[me].is_some_and(|at| at <= now) {
                    self.ends[me].connection.tick(now);
                }
            }
        }
        panic!("the connection spins");
    }

    fn messages(&self, me: usize) -> Vec<&[u8]> {
        let mut messages = Vec::new();
        for event in &self.ends[me].events {
            if let Event::Message(message) = event {
                messages.push(message.as_slice());
            }
        }
        messages
    }

    fn datagrams(&self, me: usize) -> usize {
        self.ends[me]
            .events
            .iter()
            .filter(|event| matches!(event, Event::Datagram(_)))
            .count()
    }
}

fn weather(delay: u64, jitter: u64, lost: u64, doubled: u64) -> Weather {
    let [delay, jitter] = [delay, jitter].map(Duration::from_millis);
    Weather {
        delay,
        jitter,
        lost,
        doubled,
    }
}

#[test]
fn connects_quickly_on_a_good_network() {
    let mut world = World::new(weather(1, 0, 0, 0), 1);
    world.run(0.5);
    for end in &world.ends {
        assert_eq!(end.events, [Event::Connected]);
    }
}

/// A browser gives its local address as a name that this side does not look up.
#[test]
fn a_hidden_address_connects_quickly_too() {
    for hidden in 0..2 {
        let mut world = World::new(weather(1, 0, 0, 0), 1);
        world.ends[hidden].hides_address = true;
        world.run(0.5);
        for end in &world.ends {
            assert_eq!(
                end.events,
                [Event::Connected],
                "end {hidden} hides its address"
            );
        }
    }
}

#[test]
fn everything_arrives_in_order_over_a_bad_network() {
    for seed in 0..6 {
        let mut world = World::connected(weather(40, 30, 10, 5), seed);
        let message = |n: usize| vec![n as u8; [0, 1, 100, MESSAGE_LIMIT][n % 4]];
        let mut sent = [0; 2];
        for _ in 0..100 {
            for (me, sent) in sent.iter_mut().enumerate() {
                let now = world.now;
                match world.ends[me].connection.send_message(now, &message(*sent)) {
                    Ok(()) => *sent += 1,
                    Err(error) => assert_eq!(error, SendError::Full),
                }
            }
            world.run(0.05);
        }
        world.run(60.0);
        for me in 0..2 {
            let expected: Vec<_> = (0..sent[1 - me]).map(message).collect();
            assert!(expected.len() >= 20, "{} were sent", expected.len());
            assert!(world.messages(me) == expected, "seed {seed}, end {me}");
        }
    }
}

#[test]
fn tiny_messages_are_limited_in_number_until_they_arrive() {
    let mut world = World::connected(weather(20, 0, 0, 0), 1);
    world.run(0.5);
    let mut sent = 0;
    for round in 1..=2 {
        let now = world.now;
        while world.ends[0].connection.send_message(now, &[]).is_ok() {
            sent += 1;
        }
        // The link's own packets may take some of the places.
        let most = round * MOST_MESSAGES;
        assert!((most - 8..=most).contains(&sent), "{sent} were taken");
        world.run(2.0);
        assert_eq!(world.messages(1).len(), sent);
    }
}

#[test]
fn lost_datagrams_are_not_sent_again_and_do_not_hold_others() {
    let mut world = World::connected(weather(20, 10, 10, 0), 3);
    for n in 0..300u32 {
        let now = world.now;
        world.ends[0]
            .connection
            .send_datagram(now, &n.to_le_bytes())
            .unwrap();
        world.run(1.0 / 60.0);
    }
    world.run(1.0);
    let arrived = world.datagrams(1);
    assert!((240..=290).contains(&arrived), "{arrived} of 300");
}

#[test]
fn the_largest_datagram_fits_in_one_packet() {
    let mut world = World::connected(weather(1, 0, 0, 0), 1);
    let now = world.now;
    let connection = &mut world.ends[0].connection;
    connection.send_datagram(now, &[1; DATAGRAM_LIMIT]).unwrap();
    let mut packets = 0;
    while let Some(packet) = connection.poll_outgoing() {
        packets += 1;
        assert!(packet.bytes.len() > DATAGRAM_LIMIT);
    }
    assert_eq!(packets, 1);
    let too_large = SendError::TooLarge {
        size: DATAGRAM_LIMIT + 1,
        limit: DATAGRAM_LIMIT,
    };
    assert_eq!(
        connection.send_datagram(now, &[1; DATAGRAM_LIMIT + 1]),
        Err(too_large)
    );
}

#[test]
fn an_idle_link_stays_and_ends_when_the_network_does() {
    let mut world = World::connected(weather(20, 0, 0, 0), 1);
    world.run(300.0);
    for end in &world.ends {
        assert_eq!(end.events, []);
    }
    world.weather.lost = 100;
    world.run(12.0);
    for end in &world.ends {
        assert_eq!(end.events, [Event::Closed(CloseReason::Silent)]);
    }
}

#[test]
fn the_other_side_learns_of_a_close_at_once() {
    let mut world = World::connected(weather(20, 0, 0, 0), 1);
    let now = world.now;
    world.ends[0].connection.send_message(now, b"last").unwrap();
    world.run(0.1);
    let now = world.now;
    world.ends[0].connection.close(now, CloseReason::Closed);
    world.run(0.5);
    assert_eq!(world.ends[0].events, [Event::Closed(CloseReason::Closed)]);
    assert_eq!(
        world.ends[1].events,
        [
            Event::Message(b"last".to_vec()),
            Event::Closed(CloseReason::PeerLeft)
        ]
    );
    let now = world.now;
    for end in &mut world.ends {
        assert_eq!(
            end.connection.send_message(now, b"late"),
            Err(SendError::Closed)
        );
        assert_eq!(end.connection.next_tick(), None);
    }
}

#[test]
fn a_game_that_takes_nothing_slows_the_other_down_and_loses_nothing() {
    let mut world = World::connected(weather(5, 0, 0, 0), 1);
    world.ends[1].takes_events = false;
    let mut sent = 0u32;
    for _ in 0..200 {
        let now = world.now;
        for _ in 0..20 {
            let message = [sent.to_le_bytes().as_slice(), &[0; 1000]].concat();
            if world.ends[0]
                .connection
                .send_message(now, &message)
                .is_err()
            {
                break;
            }
            sent += 1;
        }
        world.run(0.02);
    }
    assert!(world.ends[1].connection.waiting <= MOST_WAITING);
    // What fits on both sides, and far from the 4,000 that were tried.
    assert!((200..1000).contains(&sent), "{sent} were taken");
    world.ends[1].takes_events = true;
    world.run(20.0);
    let numbers: Vec<_> = world
        .messages(1)
        .iter()
        .map(|m| u32::from_le_bytes(m[..4].try_into().unwrap()))
        .collect();
    assert_eq!(numbers, (0..sent).collect::<Vec<_>>());
}

#[test]
fn a_game_that_never_takes_anything_loses_the_link_to_overload() {
    let mut world = World::connected(weather(5, 0, 0, 0), 1);
    world.ends[1].takes_events = false;
    for _ in 0..MOST_WAITING {
        let now = world.now;
        world.ends[0].connection.send_message(now, b"x").unwrap();
    }
    world.run(15.0);
    world.ends[1].takes_events = true;
    world.collect();
    assert_eq!(
        world.ends[1].events.last(),
        Some(&Event::Closed(CloseReason::Overload))
    );
}

#[test]
fn nothing_is_sent_before_the_link_connected() {
    let mut world = World::new(weather(1, 0, 0, 0), 1);
    let now = world.now;
    let connection = &mut world.ends[0].connection;
    assert_eq!(
        connection.send_message(now, b"x"),
        Err(SendError::NotConnected)
    );
    assert_eq!(
        connection.send_datagram(now, b"x"),
        Err(SendError::NotConnected)
    );
}

#[test]
fn a_network_that_blocks_everything_ends_the_link_in_time() {
    let mut world = World::new(weather(1, 0, 100, 0), 1);
    world.run(31.0);
    for end in &world.ends {
        assert!(
            matches!(end.events[..], [Event::Closed(_)]),
            "{:?}",
            end.events
        );
    }
}

#[test]
fn strange_signals_end_the_link_and_strange_packets_do_not() {
    let sdp = "v=0\r\no=- 1 1 IN IP4 0.0.0.0\r\ns=-\r\nt=0 0\r\nm=audio 9 RTP/AVP 0\r\n";
    let offers = ["", "v=0", sdp].map(|sdp| {
        Signal {
            link: 1,
            body: Body::Offer(sdp.into()),
        }
        .write()
    });
    for text in offers.iter().map(String::as_str).chain(["", "{}", "null"]) {
        let now = Instant::now();
        let mut connection = Connection::new(Side::Answer, Routes::All, 1, TIMES, now).unwrap();
        connection.signal(now, text);
        assert_eq!(
            connection.poll_event(now),
            Some(Event::Closed(CloseReason::BadSignal))
        );
    }
    // An offer that is right but for the sound it also asks for.
    let now = Instant::now();
    let mut offering = Connection::new(Side::Offer, Routes::All, 1, TIMES, now).unwrap();
    let Some(Event::Signal(offer)) = offering.poll_event(now) else {
        panic!("no offer")
    };
    let with_sound = |sound| {
        let Some(Signal {
            link,
            body: Body::Offer(sdp),
        }) = Signal::read(&offer)
        else {
            panic!()
        };
        Signal {
            link,
            body: Body::Offer(sdp + sound),
        }
        .write()
    };
    for (sound, accepted) in [
        ("", true),
        ("m=audio 9 UDP/TLS/RTP/SAVPF 0\r\na=mid:1\r\n", false),
    ] {
        let mut connection = Connection::new(Side::Answer, Routes::All, 1, TIMES, now).unwrap();
        connection.signal(now, &with_sound(sound));
        let event = connection.poll_event(now);
        assert_eq!(
            matches!(event, Some(Event::Signal(_))),
            accepted,
            "{event:?}"
        );
    }
    let mut world = World::connected(weather(1, 0, 0, 0), 1);
    let [at, from] = [0, 1].map(|me| world.ends[me].address);
    for size in 0..200 {
        let bytes: Vec<u8> = (0..size).map(|_| world.roll(256) as u8).collect();
        let now = world.now;
        for from in [from, SocketAddr::from(([198, 51, 100, 1], 9))] {
            world.ends[0].connection.receive(now, at, from, &bytes);
        }
    }
    let now = world.now;
    world.ends[1]
        .connection
        .send_message(now, b"still here")
        .unwrap();
    world.run(1.0);
    assert_eq!(
        world.ends[0].events,
        [Event::Message(b"still here".to_vec())]
    );
}

#[test]
fn signals_carry_the_real_media_id() {
    let mut world = World::new(weather(1, 0, 0, 0), 1);
    world.carry_signals = false;
    world.run(0.0);
    let bodies: Vec<_> = world.ends[0]
        .events
        .iter()
        .map(|event| match event {
            Event::Signal(text) => Signal::read(text).unwrap().body,
            event => panic!("{event:?}"),
        })
        .collect();
    let [Body::Offer(sdp), Body::Route(route), Body::RoutesEnd] = &bodies[..] else {
        panic!("{bodies:?}");
    };
    assert!(sdp.contains(&format!("a=mid:{}\r\n", route.mid.as_ref().unwrap())));
    assert!(sdp.contains(&format!(
        "a=ice-ufrag:{}\r\n",
        route.fragment.as_ref().unwrap()
    )));
}

#[test]
fn a_peer_that_talks_and_never_confirms_loses_the_link() {
    let patient = Times {
        silence: Duration::from_secs(3600),
        ..TIMES
    };
    let mut world = World::with_times(weather(5, 0, 0, 0), 1, [TIMES, patient]);
    world.run(5.0);
    world.muted = Some(0);
    for _ in 0..13 {
        // The other side is heard all the time.
        let now = world.now;
        world.ends[1]
            .connection
            .send_datagram(now, b"here")
            .unwrap();
        let _ = world.ends[0].connection.send_message(now, b"are you?");
        world.run(1.0);
    }
    assert_eq!(
        world.ends[0].events.last(),
        Some(&Event::Closed(CloseReason::Silent))
    );
}

#[test]
fn messages_get_their_turn_when_datagrams_fill_the_connection() {
    for size in [1, 100, DATAGRAM_LIMIT] {
        let mut world = World::connected(weather(50, 0, 10, 0), 1);
        world.flood = Some(size);
        for n in 0..20u32 {
            let now = world.now;
            world.ends[0]
                .connection
                .send_message(now, &n.to_le_bytes())
                .unwrap();
            world.run(0.25);
        }
        let arrived = world.messages(1).len();
        assert!(arrived >= 12, "{arrived} of 20 among datagrams of {size}");
    }
}

#[test]
fn a_message_after_a_pause_gets_the_whole_time_to_be_confirmed() {
    let patient = Times {
        silence: Duration::from_secs(3600),
        ..TIMES
    };
    let mut world = World::with_times(weather(5, 0, 0, 0), 1, [TIMES, patient]);
    world.run(100.95);
    world.muted = Some(0);
    let now = world.now;
    world.ends[0].connection.send_message(now, b"lost").unwrap();
    for tenth in 1..=101 {
        let now = world.now;
        world.ends[1]
            .connection
            .send_datagram(now, b"here")
            .unwrap();
        world.run(0.1);
        let closed = matches!(world.ends[0].events.last(), Some(Event::Closed(_)));
        assert_eq!(closed, tenth >= 100, "after {tenth} tenths");
    }
}

#[test]
fn a_peer_that_takes_only_small_messages_is_refused() {
    let now = Instant::now();
    let mut offering = Connection::new(Side::Offer, Routes::All, 1, TIMES, now).unwrap();
    let Some(Event::Signal(offer)) = offering.poll_event(now) else {
        panic!("no offer")
    };
    for (limit, taken) in [
        ("16384", false),
        ("16385", true),
        ("0", true),
        ("many", false),
    ] {
        let Some(Signal {
            link,
            body: Body::Offer(sdp),
        }) = Signal::read(&offer)
        else {
            panic!()
        };
        assert!(sdp.contains("a=max-message-size:65536"));
        let sdp = sdp.replace("size:65536", &format!("size:{limit}"));
        let mut connection = Connection::new(Side::Answer, Routes::All, 1, TIMES, now).unwrap();
        connection.signal(
            now,
            &Signal {
                link,
                body: Body::Offer(sdp),
            }
            .write(),
        );
        let event = connection.poll_event(now);
        assert_eq!(
            matches!(event, Some(Event::Signal(_))),
            taken,
            "{limit}: {event:?}"
        );
    }
}

#[test]
fn a_confirmation_that_comes_too_late_does_not_count() {
    let patient = Times {
        silence: Duration::from_secs(3600),
        ..TIMES
    };
    let mut world = World::with_times(weather(5, 0, 0, 0), 1, [TIMES, patient]);
    world.run(5.0);
    let now = world.now;
    let [ours, theirs] = &mut world.ends;
    // Sent before the message came, so it confirms nothing, and slow on its way.
    theirs.connection.send_datagram(now, b"still here").unwrap();
    let slow = theirs.connection.poll_outgoing().unwrap();
    ours.connection
        .send_message(now, b"to be confirmed")
        .unwrap();
    while let Some(packet) = ours.connection.poll_outgoing() {
        theirs
            .connection
            .receive(now, packet.to, packet.from, &packet.bytes);
    }

    let mut kept = Vec::new();
    let later = now + Duration::from_secs(1);
    theirs.connection.tick(later);
    while let Some(packet) = theirs.connection.poll_outgoing() {
        kept.push(packet);
    }
    assert!(!kept.is_empty());
    let heard = now + Duration::from_secs(9);
    ours.connection
        .receive(heard, slow.to, slow.from, &slow.bytes);
    assert_eq!(
        ours.connection.poll_event(heard),
        Some(Event::Datagram(b"still here".to_vec()))
    );
    assert_eq!(ours.connection.ended(), None);
    // This thread wakes late and finds the confirmation.
    let late = now + TIMES.silence + Duration::from_millis(1);
    for packet in kept {
        ours.connection
            .receive(late, packet.to, packet.from, &packet.bytes);
    }
    let last = std::iter::from_fn(|| ours.connection.poll_event(late)).last();
    assert_eq!(last, Some(Event::Closed(CloseReason::Silent)));
}

#[test]
fn an_unanswered_hello_has_the_whole_time_to_connect() {
    let mut world = World::new(weather(5, 0, 0, 0), 1);
    // Until this side's lanes opened, which is before the other's hello can come, and
    // then nothing arrives any more.
    while world.ends[1]
        .connection
        .progress
        .deadline(Duration::ZERO)
        .is_none()
    {
        world.run(0.001);
    }
    world.weather.lost = 100;
    world.flying.clear();
    world.run(25.0);
    let events = &world.ends[1].events;
    let too_early = Event::Closed(CloseReason::Silent);
    assert!(!events.contains(&too_early), "{events:?}");
}

/// A side that waited for associations would keep every one that a hostile player begins.
#[test]
fn no_side_waits_for_associations() {
    use rtc::peer_connection::transport::RTCSctpSnapOutcome::Negotiated;
    let world = World::connected(weather(5, 0, 0, 0), 1);
    for end in &world.ends {
        let sctp = end.connection.connection.sctp().unwrap();
        assert_eq!(sctp.snap_outcome(), Negotiated);
    }

    // The descriptions as each side gets them, changed on the way.
    type Change = fn(&str) -> String;
    let plain: Change = |sdp| {
        let lines = sdp.lines().filter(|line| !line.starts_with("a=sctp-init"));
        lines.map(|line| format!("{line}\r\n")).collect()
    };
    let same: Change = str::to_owned;
    // What browsers send, and what one sends who wants to begin.
    let any: Change = |sdp| sdp.replace("a=setup:active", "a=setup:actpass");
    let begins: Change = |sdp| sdp.replace("a=setup:passive", "a=setup:active");
    let cases: [(&[Change], &[Change], bool, bool); 5] = [
        (&[same], &[same], true, true),
        // The answering side begins; the offering one asked for that place.
        (&[plain, any], &[same], true, false),
        (&[plain], &[same], false, false),
        (&[same], &[plain], true, true),
        (&[same], &[plain, begins], true, false),
    ];
    let now = Instant::now();
    for (index, (offer, answer, answered, accepted)) in cases.into_iter().enumerate() {
        let pass = |connection: &mut Connection, changes: &[Change]| {
            let Some(Event::Signal(text)) = connection.poll_event(now) else {
                return None;
            };
            let mut signal = Signal::read(&text).unwrap();
            if let Body::Offer(sdp) | Body::Answer(sdp) = &mut signal.body {
                *sdp = changes.iter().fold(sdp.clone(), |sdp, change| change(&sdp));
            }
            Some(signal.write())
        };
        let mut sides = [Side::Offer, Side::Answer]
            .map(|side| Connection::new(side, Routes::All, 1, TIMES, now).unwrap());
        let offer = pass(&mut sides[0], offer).unwrap();
        assert!(offer.contains("a=setup:act"), "{offer}");
        sides[1].signal(now, &offer);
        let answer = pass(&mut sides[1], answer);
        assert_eq!(answer.is_some(), answered, "case {index}");
        if let Some(answer) = answer {
            sides[0].signal(now, &answer);
            let ended = matches!(sides[0].poll_event(now), Some(Event::Closed(_)));
            assert_eq!(ended, !accepted, "case {index}");
        }
    }
}

#[test]
fn a_peer_that_vanished_is_noticed_also_by_a_link_that_waits_long() {
    let patient = Times {
        silence: Duration::from_secs(3600),
        ..TIMES
    };
    let mut world = World::with_times(weather(5, 0, 0, 0), 1, [patient; 2]);
    world.run(5.0);
    world.muted = Some(0);
    let mut seconds = 0;
    while !matches!(world.ends[1].events.last(), Some(Event::Closed(_))) {
        assert!(seconds < 60, "it still waits");
        world.run(1.0);
        seconds += 1;
    }
    println!("noticed after {seconds} seconds");
    assert!(seconds >= 20, "a short silence is no end: {seconds}");
    let gone = CloseReason::Failed("no route to the other player works");
    assert_eq!(world.ends[1].events.last(), Some(&Event::Closed(gone)));
}

/// The game asks for the end while the network thread works through what arrived.
#[test]
fn a_finish_just_before_the_others_goodbye_counts() {
    let mut world = World::connected(weather(20, 0, 0, 0), 1);
    let (now, latest) = (world.now, world.now + Duration::from_secs(60));
    let [first, second] = &mut world.ends;
    first.connection.send_message(now, b"first").unwrap();
    first.connection.finish(now, latest);
    first.connection.all_sent(now);
    second.connection.on_goodbye(move || Some(latest));
    world.run(0.03);
    assert_eq!(world.ends[1].events, [Event::Message(b"first".to_vec())]);
    // The thread comes to the rest of what the game did only now.
    let now = world.now;
    let second = &mut world.ends[1].connection;
    second.send_message(now, b"second").unwrap();
    second.all_sent(now);
    world.run(5.0);
    let closed = Event::Closed(CloseReason::Closed);
    let second = Event::Message(b"second".to_vec());
    assert_eq!(world.ends[0].events, [second, closed.clone()]);
    assert_eq!(world.ends[1].events.last(), Some(&closed));
}

/// Two games often end a match in the same frame.
#[test]
fn both_ends_can_finish_at_once_and_lose_no_message() {
    for lost in [0, 10] {
        for last in [vec![1], vec![2; MESSAGE_LIMIT]] {
            for (seed, later) in (0..40).zip([0.0, 0.01].into_iter().cycle()) {
                let mut world = World::connected(weather(20, 5, lost, 0), seed);
                for me in 0..2 {
                    let now = world.now;
                    let connection = &mut world.ends[me].connection;
                    connection.send_message(now, &last).unwrap();
                    connection.finish(now, now + Duration::from_secs(60));
                    connection.all_sent(now);
                    world.run(later);
                }
                world.run(70.0);
                for me in 0..2 {
                    let size = last.len();
                    assert_eq!(
                        world.ends[me].events,
                        [
                            Event::Message(last.clone()),
                            Event::Closed(CloseReason::Closed)
                        ],
                        "end {me}, {size} bytes, {lost}% lost, {later} s later, seed {seed}"
                    );
                }
            }
        }
    }
}
