//! Reaper queue ownership, saturation, barrier, and shutdown regressions.
//!
//! These tests isolate the worker-join service from playback mixing so queue
//! behavior and ownership return remain deterministic under saturation.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use super::super::worker::{StreamWorkerReaper, STREAM_REAPER_CAPACITY};
use super::test_retirement;

#[test]
fn stream_worker_reaper_saturation_retries_and_barrier_waits_for_retirements() {
    assert_eq!(STREAM_REAPER_CAPACITY, 64);
    let mut reaper = StreamWorkerReaper::start_for_test(1).expect("test reaper should start");
    let release = Arc::new(AtomicBool::new(false));
    let joined = Arc::new(AtomicUsize::new(0));
    let spawn_retiree = || {
        let release = Arc::clone(&release);
        let joined = Arc::clone(&joined);
        thread::spawn(move || {
            while !release.load(Ordering::Acquire) {
                thread::park_timeout(Duration::from_millis(1));
            }
            joined.fetch_add(1, Ordering::AcqRel);
        })
    };

    reaper
        .try_retire(test_retirement(0, spawn_retiree()))
        .unwrap_or_else(|_| panic!("first retirement should submit"));
    let mut queued = test_retirement(1, spawn_retiree());
    loop {
        match reaper.try_retire(queued) {
            Ok(()) => break,
            Err(returned) => {
                queued = returned;
                thread::yield_now();
            }
        }
    }
    let retained = reaper
        .try_retire(test_retirement(2, spawn_retiree()))
        .expect_err("saturated reaper must return worker ownership");

    release.store(true, Ordering::Release);
    assert!(reaper.retire_blocking(retained).is_ok());
    reaper.shutdown();
    assert_eq!(joined.load(Ordering::Acquire), 3);
}

#[test]
fn stream_worker_reaper_returns_ownership_after_shutdown_for_both_send_apis() {
    let mut closed = StreamWorkerReaper::start().expect("stream reaper should start");
    closed.shutdown();
    let try_owned = closed
        .try_retire(test_retirement(0, thread::spawn(|| {})))
        .expect_err("try retirement after shutdown must return ownership");
    let blocking_owned = closed
        .retire_blocking(test_retirement(1, thread::spawn(|| {})))
        .expect_err("blocking retirement after shutdown must return ownership");

    let mut recovery = StreamWorkerReaper::start().expect("recovery reaper should start");
    assert!(recovery.retire_blocking(try_owned).is_ok());
    assert!(recovery.retire_blocking(blocking_owned).is_ok());
    recovery.shutdown();
    assert_eq!(recovery.try_recv_joined_slot(), Some(0));
    assert_eq!(recovery.try_recv_joined_slot(), Some(1));
}
