use std::slice::from_ref;

use super::*;

const TIMES: Times = Times {
    connect: Duration::from_secs(30),
    silence: Duration::from_secs(10),
};

fn at(seconds: f32) -> Duration {
    Duration::from_secs_f32(seconds)
}

struct End {
    machine: Machine,
    effects: Vec<Effect>,
}

impl End {
    fn new(side: Side) -> Self {
        let mut effects = Vec::new();
        Self {
            machine: Machine::new(side, 7, TIMES, &mut effects),
            effects,
        }
    }

    /// The effects of one input.
    fn step(&mut self, now: f32, input: Input) -> Vec<Effect> {
        self.effects.clear();
        self.machine.step(at(now), input, &mut self.effects);
        self.effects.clone()
    }

    fn signal(&mut self, link: u64, body: Body) -> Vec<Effect> {
        self.step(0.0, Input::Signal(Signal { link, body }))
    }

    /// An answering side that has connected at second 1.
    fn connected() -> Self {
        let mut side = Self::with_lanes();
        assert_eq!(side.packet(1.0, hello(7)), [Effect::Connected]);
        side
    }

    /// An answering side whose lanes are open.
    fn with_lanes() -> Self {
        let mut side = Self::new(Side::Answer);
        side.signal(7, offer());
        side.step(0.0, Input::RemoteDescription);
        side.step(0.0, Input::LaneOpened(Lane::Datagrams));
        side.step(0.0, Input::LaneOpened(Lane::Messages));
        side
    }

    fn packet(&mut self, now: f32, packet: Packet) -> Vec<Effect> {
        self.step(now, Input::Received(Lane::Messages, packet.write()))
    }
}

fn offer() -> Body {
    Body::Offer("offer".into())
}

fn answer() -> Body {
    Body::Answer("answer".into())
}

fn route(name: &str) -> Route {
    Route {
        candidate: name.into(),
        ..Route::default()
    }
}

fn hello(link: u64) -> Packet {
    Packet::Hello {
        protocol: PROTOCOL,
        link,
    }
}

#[test]
fn two_sides_connect_and_talk() {
    let mut sides = [End::new(Side::Offer), End::new(Side::Answer)];
    let mut work: Vec<(usize, Effect)> = sides[0]
        .effects
        .drain(..)
        .map(|effect| (0, effect))
        .collect();
    let mut seen = [Vec::new(), Vec::new()];
    // Stands in for both hosts and for the games that carry the signals.
    while !work.is_empty() {
        let (me, effect) = work.remove(0);
        let other = 1 - me;
        let (to, input) = match effect {
            Effect::CreateOffer | Effect::CreateAnswer => {
                (me, Input::LocalDescription("sdp".into()))
            }
            Effect::SetRemote(_) => (me, Input::RemoteDescription),
            // As it would arrive: through text.
            Effect::Signal(signal) => {
                (other, Input::Signal(Signal::read(&signal.write()).unwrap()))
            }
            Effect::Send(packet) => (other, Input::Received(Lane::Messages, packet.write())),
            effect => {
                seen[me].push(effect);
                continue;
            }
        };
        let answered = matches!(input, Input::LocalDescription(_)) && me == 1;
        work.extend(
            sides[to]
                .step(0.5, input)
                .into_iter()
                .map(|effect| (to, effect)),
        );
        if answered {
            for (side, lane) in [
                (1, Lane::Messages),
                (0, Lane::Datagrams),
                (1, Lane::Datagrams),
                (0, Lane::Messages),
            ] {
                work.extend(
                    sides[side]
                        .step(0.6, Input::LaneOpened(lane))
                        .into_iter()
                        .map(|e| (side, e)),
                );
            }
        }
    }
    assert_eq!(seen, [[Effect::Connected], [Effect::Connected]]);
    for side in &mut sides {
        assert!(side.machine.connected());
        assert_eq!(
            side.packet(0.7, Packet::Message(vec![1, 2])),
            [Effect::Message(vec![1, 2])]
        );
        assert_eq!(
            side.step(0.7, Input::Received(Lane::Datagrams, vec![3])),
            [Effect::Datagram(vec![3])]
        );
    }
}

#[test]
fn early_routes_wait_for_the_description() {
    let mut side = End::new(Side::Answer);
    assert_eq!(side.signal(7, Body::Route(route("a"))), []);
    assert_eq!(side.signal(8, Body::Route(route("of another link"))), []);
    assert_eq!(side.signal(7, Body::RoutesEnd), []);
    assert_eq!(side.signal(7, offer()), [Effect::SetRemote(offer())]);
    assert_eq!(
        side.signal(7, Body::Route(route("b"))),
        [],
        "still being set"
    );
    assert_eq!(
        side.step(0.0, Input::RemoteDescription),
        [
            Effect::CreateAnswer,
            Effect::AddRoute(route("a")),
            Effect::RoutesEnd,
            Effect::AddRoute(route("b")),
        ]
    );
    assert_eq!(
        side.signal(7, Body::Route(route("c"))),
        [Effect::AddRoute(route("c"))]
    );
}

#[test]
fn signals_of_another_link_are_ignored() {
    let mut side = End::new(Side::Offer);
    assert_eq!(side.signal(6, answer()), []);
    assert_eq!(side.signal(6, offer()), []);
    assert_eq!(side.signal(7, answer()), [Effect::SetRemote(answer())]);
}

#[test]
fn a_repeated_description_is_ignored_and_a_different_one_ends_the_link() {
    let mut side = End::new(Side::Offer);
    side.signal(7, answer());
    assert_eq!(side.signal(7, answer()), []);
    side.step(0.0, Input::RemoteDescription);
    assert_eq!(side.signal(7, answer()), []);
    assert_eq!(
        side.signal(7, Body::Answer("other".into())),
        [Effect::Closed(CloseReason::BadSignal)]
    );
}

#[test]
fn two_sides_that_both_offer_or_both_answer_do_not_connect() {
    let mut side = End::new(Side::Offer);
    assert_eq!(
        side.signal(7, offer()),
        [Effect::Closed(CloseReason::BadSignal)]
    );
    let mut side = End::new(Side::Answer);
    assert_eq!(
        side.signal(7, answer()),
        [Effect::Closed(CloseReason::BadSignal)]
    );
}

#[test]
fn a_flood_of_routes_stops_at_the_limit() {
    for set_first in [false, true] {
        let mut side = End::new(Side::Answer);
        let mut routes = 0;
        let mut count = |effects: Vec<Effect>| {
            routes += effects
                .iter()
                .filter(|e| matches!(e, Effect::AddRoute(_)))
                .count();
        };
        if set_first {
            side.signal(7, offer());
            side.step(0.0, Input::RemoteDescription);
        }
        for n in 0..10 * MOST_ROUTES {
            count(side.signal(7, Body::Route(route(&n.to_string()))));
        }
        if !set_first {
            side.signal(7, offer());
            count(side.step(0.0, Input::RemoteDescription));
        }
        assert_eq!(routes, MOST_ROUTES);
    }
}

#[test]
fn routes_of_another_link_take_no_place() {
    let mut side = End::new(Side::Answer);
    for n in 0..3 * MOST_ROUTES {
        side.signal(6, Body::Route(route(&n.to_string())));
    }
    side.signal(7, Body::Route(route("a")));
    side.signal(7, offer());
    let effects = side.step(0.0, Input::RemoteDescription);
    assert_eq!(
        effects,
        [Effect::CreateAnswer, Effect::AddRoute(route("a"))]
    );
    assert_eq!(
        side.signal(7, Body::Route(route("b"))),
        [Effect::AddRoute(route("b"))]
    );
}

#[test]
fn a_repeated_route_counts_once() {
    let mut side = End::new(Side::Answer);
    side.signal(7, offer());
    side.step(0.0, Input::RemoteDescription);
    for _ in 0..3 * MOST_ROUTES {
        side.signal(7, Body::Route(route("a")));
        side.signal(7, Body::RoutesEnd);
    }
    assert_eq!(side.signal(7, Body::Route(route("a"))), []);
    assert_eq!(
        side.signal(7, Body::Route(route("b"))),
        [Effect::AddRoute(route("b"))]
    );
}

#[test]
fn what_comes_after_a_deadline_is_too_late() {
    let mut side = End::with_lanes();
    let late = Effect::Closed(CloseReason::Timeout(Stage::Greeting));
    assert_eq!(side.packet(30.0, hello(7)), [late]);
    let mut side = End::connected();
    assert_eq!(
        side.packet(11.5, Packet::Heartbeat),
        [Effect::Closed(CloseReason::Silent)]
    );
}

#[test]
fn hello_waits_for_both_lanes_and_is_said_once() {
    for lanes in [
        [Lane::Messages, Lane::Datagrams],
        [Lane::Datagrams, Lane::Messages],
    ] {
        let mut side = End::new(Side::Offer);
        assert_eq!(side.step(0.0, Input::LaneOpened(lanes[0])), []);
        assert_eq!(side.step(0.0, Input::LaneOpened(lanes[0])), []);
        assert_eq!(
            side.step(0.0, Input::LaneOpened(lanes[1])),
            [Effect::Send(hello(7))]
        );
        assert_eq!(side.step(0.0, Input::LaneOpened(lanes[1])), []);
    }
}

#[test]
fn a_hello_before_both_lanes_are_open_counts() {
    let mut side = End::new(Side::Offer);
    side.step(0.0, Input::LaneOpened(Lane::Messages));
    assert_eq!(side.packet(0.0, hello(7)), []);
    assert_eq!(
        side.step(0.0, Input::LaneOpened(Lane::Datagrams)),
        [Effect::Send(hello(7)), Effect::Connected]
    );
}

#[test]
fn only_the_right_hello_connects() {
    let theirs = PROTOCOL + 1;
    let cases = [
        (hello(8), CloseReason::BadPeer),
        (
            Packet::Hello {
                protocol: theirs,
                link: 7,
            },
            CloseReason::Incompatible {
                ours: PROTOCOL,
                theirs,
            },
        ),
        (Packet::Message(vec![1]), CloseReason::BadPeer),
        (Packet::Heartbeat, CloseReason::BadPeer),
    ];
    for (packet, reason) in cases {
        assert_eq!(
            End::with_lanes().packet(1.0, packet),
            [Effect::Closed(reason)]
        );
    }
    assert_eq!(
        End::connected().packet(1.0, hello(7)),
        [Effect::Closed(CloseReason::BadPeer)],
        "a second hello"
    );
}

#[test]
fn datagrams_before_the_hello_are_dropped() {
    let mut side = End::with_lanes();
    assert_eq!(
        side.step(1.0, Input::Received(Lane::Datagrams, vec![1])),
        []
    );
    assert_eq!(side.packet(1.0, hello(7)), [Effect::Connected]);
}

#[test]
fn oversized_packets_end_the_link() {
    let closed = [Effect::Closed(CloseReason::BadPeer)];
    let datagram = |size| Input::Received(Lane::Datagrams, vec![0; size]);
    let mut side = End::connected();
    assert_eq!(side.step(1.0, datagram(DATAGRAM_LIMIT)).len(), 1);
    assert_eq!(side.step(1.0, datagram(DATAGRAM_LIMIT + 1)), closed);
    let long = Input::Received(Lane::Messages, vec![0; crate::wire::PACKET_LIMIT + 1]);
    assert_eq!(End::connected().step(1.0, long), closed);
}

#[test]
fn connecting_has_one_deadline_that_names_the_stage() {
    let mut signals = End::new(Side::Answer);
    let mut routes = End::new(Side::Answer);
    routes.signal(7, offer());
    let mut greeting = End::with_lanes();
    for (side, stage) in [
        (&mut signals, Stage::Signals),
        (&mut routes, Stage::Routes),
        (&mut greeting, Stage::Greeting),
    ] {
        assert_eq!(side.machine.next_tick(), Some(TIMES.connect));
        assert_eq!(side.step(29.9, Input::Tick), []);
        assert_eq!(
            side.step(30.0, Input::Tick),
            [Effect::Closed(CloseReason::Timeout(stage))]
        );
        assert_eq!(side.machine.next_tick(), None);
    }
}

#[test]
fn a_quiet_peer_stays_and_a_silent_one_goes() {
    let mut side = End::connected();
    let mut heartbeats = 0;
    for tenth in 10..310 {
        let now = tenth as f32 / 10.0;
        if tenth % 90 == 0 {
            assert_eq!(side.packet(now, Packet::Heartbeat), [Effect::Heartbeat]);
            heartbeats += 1;
        }
        heartbeats += side.step(now, Input::Tick).len();
    }
    assert!(
        (28..=30).contains(&heartbeats),
        "one a second: {heartbeats}"
    );
    // Last heard at second 27.
    assert_eq!(side.step(36.9, Input::Tick), [Effect::Heartbeat]);
    assert_eq!(
        side.step(37.1, Input::Tick),
        [Effect::Closed(CloseReason::Silent)]
    );
}

#[test]
fn time_asked_for_is_never_in_the_past_twice() {
    let mut side = End::connected();
    let mut ticks = 0;
    while let Some(next) = side.machine.next_tick() {
        side.step(next.as_secs_f32(), Input::Tick);
        ticks += 1;
        assert!(ticks < 20, "a host would spin");
    }
    assert!(ticks >= 10);
}

#[test]
fn a_link_ends_once_and_nothing_follows() {
    for reason in [CloseReason::Closed, CloseReason::Failed("test")] {
        let mut side = End::connected();
        assert_eq!(
            side.step(1.0, Input::Failed(reason.clone())),
            [Effect::Closed(reason)]
        );
        assert!(!side.machine.connected());
        assert_eq!(side.step(1.0, Input::LaneClosed), []);
        assert_eq!(side.packet(1.0, Packet::Message(vec![1])), []);
        assert_eq!(side.step(99.0, Input::Tick), []);
        assert_eq!(side.signal(7, Body::Route(route("late"))), []);
    }
    let mut side = End::connected();
    assert_eq!(
        side.step(1.0, Input::LaneClosed),
        [Effect::Closed(CloseReason::PeerLeft)]
    );
}

#[test]
fn closing_at_any_stage_never_connects_afterwards() {
    let steps: Vec<Input> = vec![
        Input::Signal(Signal {
            link: 7,
            body: offer(),
        }),
        Input::RemoteDescription,
        Input::LocalDescription("answer".into()),
        Input::LaneOpened(Lane::Messages),
        Input::LaneOpened(Lane::Datagrams),
        Input::Received(Lane::Messages, hello(7).write()),
    ];
    for stop in 0..steps.len() {
        let mut side = End::new(Side::Answer);
        for (at, input) in steps.iter().enumerate() {
            if at == stop {
                assert_eq!(side.step(0.0, Input::Failed(CloseReason::Closed)).len(), 1);
            }
            let effects = side.step(0.0, input.clone());
            assert!(at < stop || effects.is_empty(), "{effects:?}");
        }
    }
}

#[test]
fn a_finished_link_says_goodbye_and_ends_when_the_other_has_it() {
    let latest = Duration::from_secs(5);
    let mut side = End::connected();
    let goodbye = [Effect::Send(Packet::Goodbye)];
    assert_eq!(side.step(1.5, Input::AllSent), [], "nobody wants to leave");
    assert_eq!(side.step(1.5, Input::Finish(latest)), [], "some may wait");
    assert!(side.machine.finishing());
    assert_eq!(side.step(1.5, Input::AllSent), goodbye);
    assert_eq!(side.step(1.6, Input::AllSent), [], "once");
    // What the other side sent before it knew still comes.
    assert_eq!(
        side.packet(1.7, Packet::Message(vec![1])),
        [Effect::Message(vec![1])]
    );
    // Its end is the one the game asked for.
    assert_eq!(
        side.step(1.8, Input::LaneClosed),
        [Effect::Closed(CloseReason::Closed)]
    );

    let mut other = End::connected();
    assert_eq!(
        other.packet(1.7, Packet::Goodbye),
        [Effect::Closed(CloseReason::PeerLeft)]
    );
}

#[test]
fn a_finished_link_waits_no_longer_than_it_may() {
    let mut side = End::connected();
    side.step(1.5, Input::Finish(Duration::from_secs(2)));
    assert_eq!(side.machine.next_tick(), Some(at(2.0)));
    assert_eq!(
        side.step(2.0, Input::Tick),
        [Effect::Closed(CloseReason::Closed)]
    );
    // One that never connected has nothing to wait for.
    let mut early = End::new(Side::Answer);
    assert_eq!(
        early.step(0.1, Input::Finish(Duration::from_secs(9))),
        [Effect::Closed(CloseReason::Closed)]
    );
}

/// Whatever comes first, each side stays until it has the other's messages and the other
/// has its own.
#[test]
fn two_sides_that_finish_wait_for_each_other() {
    let heard = Effect::Send(Packet::GoodbyeHeard);
    let end = Effect::Closed(CloseReason::Closed);
    let leaving = |all_sent: bool| {
        let mut side = End::connected();
        side.step(1.5, Input::Finish(Duration::from_secs(5)));
        if all_sent {
            side.step(1.5, Input::AllSent);
        }
        side
    };
    let mut side = leaving(true);
    assert_eq!(side.packet(1.6, Packet::Goodbye), from_ref(&heard));
    assert_eq!(side.packet(1.7, Packet::GoodbyeHeard), from_ref(&end));

    let mut side = leaving(true);
    assert_eq!(side.packet(1.6, Packet::GoodbyeHeard), []);
    assert_eq!(
        side.packet(1.7, Packet::Message(vec![1])),
        [Effect::Message(vec![1])]
    );
    assert_eq!(side.packet(1.8, Packet::Goodbye), [heard.clone(), end]);

    // This side's last messages still wait to be sent.
    let mut side = leaving(false);
    assert_eq!(side.packet(1.6, Packet::Goodbye), [heard]);
    assert_eq!(
        side.step(1.7, Input::AllSent),
        [Effect::Send(Packet::Goodbye)]
    );
    // Each goodbye costs an answer, so there is one.
    let end = side.packet(1.8, Packet::Goodbye);
    assert!(matches!(end[..], [Effect::Closed(_)]), "{end:?}");

    // Nobody can have heard what was not said.
    for mut side in [leaving(false), End::connected()] {
        let end = side.packet(1.6, Packet::GoodbyeHeard);
        assert!(matches!(end[..], [Effect::Closed(_)]), "{end:?}");
    }
}
