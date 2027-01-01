//! Links with real threads, sockets and time, on this computer.

use std::time::{Duration, Instant};

use super::shared::Shared;
use crate::{CloseReason, Event, Link, LinkConfig, Path, SendError, Server, Side};

struct Pair {
    links: [Link; 2],
    events: [Vec<Event>; 2],
}

impl Pair {
    fn new() -> Self {
        Self::with_silence(Duration::from_secs(10))
    }

    fn with_silence(silence: Duration) -> Self {
        Self::with_silences([silence; 2])
    }

    fn with_silences(silences: [Duration; 2]) -> Self {
        let link = |side, silence| {
            let mut config = LinkConfig::new(side);
            config.silence_timeout = silence;
            Link::new(config)
        };
        Self {
            links: [
                link(Side::Offer, silences[0]),
                link(Side::Answer, silences[1]),
            ],
            events: Default::default(),
        }
    }

    fn connected() -> Self {
        Self::new().connect()
    }

    fn connect(mut self) -> Self {
        self.until("both connect", |pair| {
            pair.events.iter().all(|e| e == &[Event::Connected])
        });
        self.events = Default::default();
        self
    }

    /// Plays both games' frames.
    fn frame(&mut self) {
        for me in 0..2 {
            while let Some(event) = self.links[me].poll() {
                match event {
                    Event::Signal(text) => self.links[1 - me].signal(&text),
                    event => self.events[me].push(event),
                }
            }
        }
        std::thread::sleep(Duration::from_millis(1));
    }

    fn until(&mut self, what: &str, done: impl Fn(&Self) -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !done(self) {
            assert!(Instant::now() < end, "never: {what}; {:?}", self.events);
            self.frame();
        }
    }
}

#[test]
fn two_links_connect_talk_and_close() {
    let mut pair = Pair::connected();
    let messages: Vec<Vec<u8>> = (0..500).map(|n| vec![n as u8; n * 31 % 16_384]).collect();
    let mut waiting = messages.iter();
    let mut next = waiting.next();
    while let Some(message) = next {
        match pair.links[0].send_message(message) {
            Ok(()) => next = waiting.next(),
            Err(error) => {
                assert_eq!(error, SendError::Full);
                pair.frame();
            }
        }
    }
    pair.links[1].send_datagram(b"hello").unwrap();
    pair.until("everything arrives", |pair| {
        pair.events[1].len() == messages.len() && pair.events[0].len() == 1
    });
    assert_eq!(pair.events[0], [Event::Datagram(b"hello".to_vec())]);
    assert!(pair.events[1]
        .iter()
        .cloned()
        .eq(messages.into_iter().map(Event::Message)));

    pair.events = Default::default();
    pair.links[0].close();
    assert_eq!(pair.links[0].send_message(b"late"), Err(SendError::Closed));
    pair.until("both end", |pair| pair.events.iter().all(|e| !e.is_empty()));
    assert_eq!(pair.events[0], [Event::Closed(CloseReason::Closed)]);
    assert_eq!(pair.events[1], [Event::Closed(CloseReason::PeerLeft)]);
}

#[test]
fn what_a_game_sends_wakes_the_thread() {
    let mut pair = Pair::connected();
    let mut times = Vec::new();
    for n in 0..100u8 {
        // Long enough for both threads to go back to waiting.
        std::thread::sleep(Duration::from_millis(3));
        let sent = Instant::now();
        pair.links[0].send_datagram(&[n]).unwrap();
        while pair.links[1].poll().is_none() {
            assert!(
                sent.elapsed() < Duration::from_secs(5),
                "datagram {n} did not come"
            );
            std::thread::yield_now();
        }
        times.push(sent.elapsed());
    }
    times.sort();
    println!(
        "from game to game: median {:?}, 95% {:?}, most {:?}",
        times[50], times[95], times[99]
    );
    // Without waking it would be half of the longest wait, 25 ms.
    assert!(times[50] < Duration::from_millis(5), "{:?}", times[50]);
}

#[test]
fn a_dropped_link_leaves_the_other_and_its_thread_ends() {
    let mut pair = Pair::connected();
    let shared = std::sync::Arc::downgrade(&pair.links[0].host.shared);
    pair.links[0] = Link::new(LinkConfig::new(Side::Offer));
    pair.until("the other hears it", |pair| !pair.events[1].is_empty());
    assert_eq!(pair.events[1], [Event::Closed(CloseReason::PeerLeft)]);
    let end = Instant::now() + Duration::from_secs(5);
    while shared.upgrade().is_some() {
        assert!(Instant::now() < end, "the thread still runs");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_link_dropped_with_messages_nobody_read_ends_too() {
    let mut pair = Pair::connected();
    let shared = std::sync::Arc::downgrade(&pair.links[1].host.shared);
    // Far more than fits in the other side's queues, which are never read.
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(700) {
        if pair.links[0].send_message(&[0; 16_384]).is_err() {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    pair.links[1] = Link::new(LinkConfig::new(Side::Answer));
    let end = Instant::now() + Duration::from_secs(5);
    while shared.upgrade().is_some() {
        assert!(Instant::now() < end, "the thread still runs");
        std::thread::sleep(Duration::from_millis(5));
    }
    pair.until("the other hears it", |pair| !pair.events[0].is_empty());
    assert_eq!(pair.events[0], [Event::Closed(CloseReason::PeerLeft)]);
}

#[test]
fn a_link_nobody_answers_ends_in_time() {
    let mut config = LinkConfig::new(Side::Offer);
    config.connect_timeout = Duration::from_millis(300);
    let start = Instant::now();
    let mut link = Link::new(config);
    loop {
        match link.poll() {
            Some(Event::Closed(reason)) => {
                assert_eq!(reason, CloseReason::Timeout(crate::Stage::Signals));
                break;
            }
            Some(event) => assert!(matches!(event, Event::Signal(_)), "{event:?}"),
            None => std::thread::sleep(Duration::from_millis(1)),
        }
        assert!(start.elapsed() < Duration::from_secs(10));
    }
    assert!(start.elapsed() >= Duration::from_millis(300));
    assert_eq!(link.poll(), None);
}

#[test]
fn a_link_that_a_loading_game_never_reads_ends_and_keeps_its_messages() {
    let mut pair = Pair::with_silence(Duration::from_millis(1500));
    pair.until("both connect", |pair| {
        pair.events.iter().all(|e| e == &[Event::Connected])
    });
    let [sender, loading] = &mut pair.links;
    let mut sent = 0u32;
    let start = Instant::now();
    // The game holds one reference and the network thread the others.
    while std::sync::Arc::strong_count(&loading.host.shared) > 1 {
        assert!(
            start.elapsed() < Duration::from_secs(15),
            "the thread still runs"
        );
        let message = [sent.to_le_bytes().as_slice(), &[0; 4000]].concat();
        match sender.send_message(&message) {
            Ok(()) => sent += 1,
            Err(_) => std::thread::sleep(Duration::from_millis(1)),
        }
        while sender.poll().is_some() {}
    }
    assert_eq!(loading.send_message(b"late"), Err(SendError::Closed));
    let mut next = 0;
    let end = loop {
        match loading.poll() {
            Some(Event::Message(message)) => {
                assert_eq!(message[..4], u32::to_le_bytes(next));
                next += 1;
            }
            event => break event,
        }
    };
    assert_eq!(end, Some(Event::Closed(CloseReason::Overload)));
    // 261 fill the queue of 1 MiB, and 64 waited behind it in the connection.
    assert!(next >= 261 + 64 && next <= sent, "{next} of {sent}");
    assert_eq!(loading.poll(), None);
}

#[test]
fn a_closed_link_takes_nothing_more() {
    for _ in 0..20 {
        let mut pair = Pair::connected();
        pair.links[0].close();
        while !matches!(pair.links[0].poll(), Some(Event::Closed(_))) {
            assert_eq!(pair.links[0].send_message(b"x"), Err(SendError::Closed));
        }
        assert_eq!(pair.links[0].send_datagram(b"x"), Err(SendError::Closed));
    }
}

#[test]
fn a_signal_of_any_size_is_refused() {
    let mut link = Link::new(LinkConfig::new(Side::Answer));
    link.signal(&"x".repeat(10_000_000));
    let end = Instant::now() + Duration::from_secs(5);
    let event = loop {
        match link.poll() {
            Some(Event::Signal(_)) => {}
            Some(event) => break event,
            None => assert!(Instant::now() < end),
        }
    };
    assert_eq!(event, Event::Closed(CloseReason::BadSignal));
}

#[test]
fn a_game_that_takes_one_event_a_frame_gets_both_kinds() {
    let mut pair = Pair::connected();
    for n in 0..20 {
        pair.links[0].send_datagram(&[n]).unwrap();
        pair.links[0].send_message(&[n]).unwrap();
    }
    std::thread::sleep(Duration::from_millis(200));
    let events: Vec<_> = (0..10).filter_map(|_| pair.links[1].poll()).collect();
    let messages = events
        .iter()
        .filter(|event| matches!(event, Event::Message(_)))
        .count();
    assert_eq!((events.len(), messages), (10, 5), "{events:?}");
    let empty = pair.links[0].send_datagram(&[]);
    assert_eq!(empty, Err(SendError::Empty));
}

#[test]
fn servers_that_do_not_help_do_not_hinder() {
    let link = |side| {
        let mut config = LinkConfig::new(side);
        config.servers = vec![
            Server::stun("stun:no-such-name.invalid"),
            // Nobody answers there (RFC 5737), and natively this kind is left out.
            Server::turn("turn:192.0.2.1", "player", "secret"),
            Server::turn("turns:192.0.2.1", "player", "secret"),
        ];
        Link::new(config)
    };
    let mut pair = Pair {
        links: [link(Side::Offer), link(Side::Answer)],
        events: Default::default(),
    };
    pair.until("both connect", |pair| {
        pair.events.iter().all(|e| e == &[Event::Connected])
    });
}

#[test]
fn a_server_with_a_wrong_address_ends_the_link_with_a_reason() {
    let mut config = LinkConfig::new(Side::Offer);
    config.servers = vec![Server::stun("https://example.org")];
    let mut link = Link::new(config);
    let end = Instant::now() + Duration::from_secs(5);
    let event = loop {
        assert!(Instant::now() < end);
        if let Some(event) = link.poll() {
            break event;
        }
    };
    assert!(
        matches!(event, Event::Closed(CloseReason::Failed(_))),
        "{event:?}"
    );
}

#[test]
fn a_finished_link_loses_no_message() {
    for count in [0u32, 1, 900] {
        let mut pair = Pair::connected();
        for number in 0..count {
            pair.links[0].send_message(&number.to_le_bytes()).unwrap();
        }
        let asked = Instant::now();
        pair.links[0].finish(Duration::from_secs(10));
        assert_eq!(pair.links[0].send_message(b"late"), Err(SendError::Closed));
        pair.until("both end", |pair| {
            pair.events
                .iter()
                .all(|e| matches!(e.last(), Some(Event::Closed(_))))
        });
        let asked_for = Duration::from_secs(5);
        assert!(asked.elapsed() < asked_for, "{:?}", asked.elapsed());
        assert_eq!(pair.events[0], [Event::Closed(CloseReason::Closed)]);
        let messages = (0..count).map(|number| Event::Message(number.to_le_bytes().to_vec()));
        let expected = messages.chain([Event::Closed(CloseReason::PeerLeft)]);
        assert!(pair.events[1].iter().cloned().eq(expected), "{count}");
    }
}

#[test]
fn a_finished_link_ends_when_nobody_answers() {
    let mut pair = Pair::connected();
    pair.links[0].send_message(b"bye").unwrap();
    pair.links[0].finish(Duration::ZERO);
    pair.until("it ends", |pair| !pair.events[0].is_empty());
    assert_eq!(pair.events[0], [Event::Closed(CloseReason::Closed)]);

    let mut alone = Link::new(LinkConfig::new(Side::Offer));
    alone.finish(Duration::from_secs(10));
    let end = Instant::now() + Duration::from_secs(5);
    while alone.poll() != Some(Event::Closed(CloseReason::Closed)) {
        assert!(Instant::now() < end, "it still waits");
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn a_link_tells_its_path() {
    let mut pair = Pair::connected();
    let end = Instant::now() + Duration::from_secs(5);
    while pair.links.iter_mut().any(|link| link.path().is_none()) {
        assert!(Instant::now() < end, "no path");
        pair.frame();
    }
    assert_eq!(pair.links[0].path(), Some(Path::Direct));
}

/// With more than the connection takes at once, so that much still waits on both sides.
#[test]
fn two_links_that_finish_at_once_lose_no_message() {
    for round in 0..5 {
        let mut pair = Pair::connected();
        let mut sent = [0u32; 2];
        for (link, sent) in pair.links.iter_mut().zip(&mut sent) {
            let message = |number: u32| number.to_le_bytes().repeat(4096);
            while link.send_message(&message(*sent)).is_ok() {
                *sent += 1;
            }
        }
        for link in &mut pair.links {
            link.finish(Duration::from_secs(10));
        }
        pair.until("both end", |pair| {
            let ended = |events: &Vec<Event>| matches!(events.last(), Some(Event::Closed(_)));
            pair.events.iter().all(ended)
        });
        for me in 0..2 {
            let (end, messages) = pair.events[me].split_last().unwrap();
            assert!(sent[1 - me] > 16, "only {} were sent", sent[1 - me]);
            let numbers = messages.iter().map(|event| match event {
                Event::Message(bytes) => u32::from_le_bytes(bytes[..4].try_into().unwrap()),
                event => panic!("{event:?}"),
            });
            assert!(numbers.eq(0..sent[1 - me]), "round {round}, side {me}");
            assert_eq!(end, &Event::Closed(CloseReason::Closed), "round {round}");
        }
    }
}

/// The other side's goodbye and this game's call meet on two threads. Whichever is first
/// decides, and a game that was first loses nothing.
#[test]
fn a_finish_that_counts_loses_no_message() {
    for round in 0..40 {
        let mut pair = Pair::connected();
        pair.links[0].finish(Duration::from_secs(10));
        std::thread::sleep(Duration::from_micros(round * 50));
        let sent = pair.links[1].send_message(b"last");
        pair.links[1].finish(Duration::from_secs(10));
        let counts = pair.links[1].host.shared.finish_at().is_some();
        pair.until("both end", |pair| {
            let ended = |events: &Vec<Event>| matches!(events.last(), Some(Event::Closed(_)));
            pair.events.iter().all(ended)
        });
        let closed = Event::Closed(CloseReason::Closed);
        if counts {
            assert_eq!(sent, Ok(()), "round {round}");
            let message = Event::Message(b"last".to_vec());
            assert_eq!(pair.events[0], [message, closed.clone()], "round {round}");
            assert_eq!(pair.events[1], [closed], "round {round}");
        } else {
            let left = Event::Closed(CloseReason::PeerLeft);
            assert_eq!(pair.events[1], [left], "round {round}");
        }
    }
}

/// The game's request and an end from outside: the first one is the reason.
#[test]
fn the_first_to_end_a_link_gives_the_reason() {
    let requests: [fn(&Shared); 2] = [Shared::close, |shared| shared.finish(Instant::now())];
    for request in requests {
        for outside in [CloseReason::PeerLeft, CloseReason::Silent] {
            for game_first in [true, false] {
                let shared = Shared::default();
                shared.tell(Event::Connected).unwrap();
                if game_first {
                    request(&shared);
                }
                let reason = shared.settle(outside.clone());
                request(&shared);
                assert_eq!(shared.send_message(b"late"), Err(SendError::Closed));
                let early = Event::Message(b"early".to_vec());
                shared.ended(reason, std::iter::once(early.clone()));
                let expected = match game_first {
                    true => CloseReason::Closed,
                    false => outside.clone(),
                };
                let events: Vec<_> = std::iter::from_fn(|| shared.poll()).collect();
                assert_eq!(events, [Event::Connected, early, Event::Closed(expected)]);
            }
        }
    }
}

/// The last packets leave before the game hears of the end. What it asks for meanwhile
/// comes too late.
#[test]
fn a_link_that_ended_takes_nothing_before_the_game_hears_of_it() {
    let usual = Duration::from_secs(10);
    // Shorter than the pause between two heartbeats.
    let short = Duration::from_millis(300);
    for (reason, silence) in [(CloseReason::PeerLeft, usual), (CloseReason::Silent, short)] {
        let mut refused_first = false;
        for _ in 0..5 {
            let mut pair = Pair::with_silences([usual, silence]).connect();
            if reason == CloseReason::PeerLeft {
                pair.links[0].close();
            }
            let link = &mut pair.links[1];
            while link.send_message(b"late") != Err(SendError::Closed) {
                std::thread::sleep(Duration::from_millis(1));
            }
            let mut event = link.poll();
            refused_first |= event.is_none();
            link.finish(usual);
            link.close();
            while event.is_none() {
                std::thread::sleep(Duration::from_millis(1));
                event = link.poll();
            }
            assert_eq!(event, Some(Event::Closed(reason.clone())));
        }
        assert!(
            refused_first,
            "{reason:?}: messages were taken until the end was told"
        );
    }
}
