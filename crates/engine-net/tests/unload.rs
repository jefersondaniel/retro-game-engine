//! In a file of its own, because it ends every link of the process.
#![cfg(not(target_arch = "wasm32"))]

use std::time::{Duration, Instant};

use engine_core::host::threads;
use engine_net::{CloseReason, Event, Link, LinkConfig, Side};

#[test]
fn unloading_ends_links_that_the_game_still_has() {
    let mut links: Vec<_> = (0..3)
        .map(|_| Link::new(LinkConfig::new(Side::Offer)))
        .collect();
    std::thread::sleep(Duration::from_millis(50));
    let start = Instant::now();
    threads::end_all(Duration::from_secs(10), || panic!("a thread does not end"));
    assert!(start.elapsed() < Duration::from_secs(2));
    for link in &mut links {
        let last = std::iter::from_fn(|| link.poll()).last();
        assert_eq!(last, Some(Event::Closed(CloseReason::Closed)));
    }
}
