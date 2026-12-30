//! Links with real threads, sockets and time, on this computer.

use std::time::{Duration, Instant};

use crate::{CloseReason, Event, Link, LinkConfig, SendError, Side};

struct Pair {
    links: [Link; 2],
    events: [Vec<Event>; 2],
}

impl Pair {
    fn new() -> Self {
        let link = |side| Link::new(LinkConfig::new(side));
        Self {
            links: [link(Side::Offer), link(Side::Answer)],
            events: Default::default(),
        }
    }

    fn connected() -> Self {
        let mut pair = Self::new();
        pair.until("both connect", |pair| {
            pair.events.iter().all(|e| e == &[Event::Connected])
        });
        pair.events = Default::default();
        pair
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
    let mut link = Link::new(LinkConfig {
        connect_timeout: Duration::from_millis(300),
        ..LinkConfig::new(Side::Offer)
    });
    let start = Instant::now();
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
