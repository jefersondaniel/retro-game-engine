//! Dependency-reservation ownership, bounded-service, and teardown regressions.
//!
//! These tests isolate the worker-facing reservation broker from the broader
//! facade identity suite. They exercise both same-thread weak lookup and
//! blocking worker channels without making either path part of public API.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Barrier};
use std::thread;
use std::time::{Duration, Instant};

use super::*;

fn wait_until(mut predicate: impl FnMut() -> bool, message: &str) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !predicate() {
        assert!(Instant::now() < deadline, "{message}");
        thread::yield_now();
    }
}

#[test]
fn resource_ownership_same_thread_reservation_uses_one_weak_lookup() -> crate::Result<()> {
    let mut runtime = RuntimeBuilder::new()?;
    let assets = runtime.take_assets()?;
    let renderer = runtime.take_renderer(RendererConfig::default())?;
    let requester = assets.dependency_requester();
    reset_weak_lookup_count();

    let image =
        requester.load_image_dependency("levels/main.dep", AssetPath::relative("tile.png"))?;
    assert_eq!(weak_lookup_count(), 1);
    assert_eq!(renderer.image_status(image)?, ResourceStatus::Loading);
    Ok(())
}

#[test]
fn resource_ownership_prepare_services_at_most_64_reservations() -> crate::Result<()> {
    const REQUESTS: usize = 65;
    let mut assets = RuntimeBuilder::new()?.take_assets()?;
    let requester = assets.dependency_requester();
    let (result_tx, result_rx) = mpsc::channel();
    let mut workers = Vec::new();
    for index in 0..REQUESTS {
        let requester = Arc::clone(&requester);
        let result_tx = result_tx.clone();
        workers.push(thread::spawn(move || {
            let result = requester.load_image_dependency(
                "levels/main.dep",
                AssetPath::relative(format!("tile-{index}.png")),
            );
            result_tx.send(result).expect("result receiver");
        }));
    }
    drop(result_tx);

    wait_until(
        || assets.reservation_send_count() == 64,
        "reservation channel did not fill",
    );
    assets.prepare()?;
    for _ in 0..64 {
        result_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("serviced reservation")?;
    }
    wait_until(
        || assets.reservation_send_count() == REQUESTS,
        "final reservation did not enter the queue",
    );
    assert!(result_rx.try_recv().is_err());

    assets.prepare()?;
    result_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("later prepare services remaining reservation")?;
    for worker in workers {
        worker.join().expect("reservation worker");
    }
    Ok(())
}

#[test]
fn resource_ownership_chained_reservations_progress_across_prepares() -> crate::Result<()> {
    const REQUESTS: usize = 65;
    let mut assets = RuntimeBuilder::new()?.take_assets()?;
    let requester = assets.dependency_requester();
    let (done_tx, done_rx) = mpsc::sync_channel(1);
    let worker = thread::spawn(move || {
        let result = (0..REQUESTS).try_for_each(|index| {
            requester
                .load_image_dependency(
                    "levels/main.dep",
                    AssetPath::relative(format!("chain-{index}.png")),
                )
                .map(|_| ())
        });
        done_tx.send(result).expect("completion receiver");
    });

    let deadline = Instant::now() + Duration::from_secs(5);
    let mut prepare_calls = 0;
    let result = loop {
        if let Ok(result) = done_rx.try_recv() {
            break result;
        }
        assert!(Instant::now() < deadline, "chained reservations stalled");
        assets.prepare()?;
        prepare_calls += 1;
        thread::yield_now();
    };
    result?;
    worker.join().expect("chained reservation worker");
    assert_eq!(assets.reservation_send_count(), REQUESTS);
    assert!(prepare_calls >= 2);
    Ok(())
}

#[test]
fn resource_ownership_dropping_assets_wakes_all_reservation_waiters() -> crate::Result<()> {
    const WAITERS: usize = 80;
    let mut runtime = RuntimeBuilder::new()?;
    let assets = runtime.take_assets()?;
    let requester = assets.dependency_requester();
    let barrier = Arc::new(Barrier::new(WAITERS + 1));
    let failures = Arc::new(AtomicUsize::new(0));
    let mut workers = Vec::new();
    for index in 0..WAITERS {
        let requester = Arc::clone(&requester);
        let barrier = Arc::clone(&barrier);
        let failures = Arc::clone(&failures);
        workers.push(thread::spawn(move || {
            barrier.wait();
            if requester
                .load_audio_dependency(
                    "levels/main.dep",
                    AssetPath::relative(format!("sound-{index}.ogg")),
                )
                .is_err()
            {
                failures.fetch_add(1, Ordering::Relaxed);
            }
        }));
    }

    barrier.wait();
    drop(assets);
    for worker in workers {
        worker.join().expect("reservation waiter");
    }
    assert_eq!(failures.load(Ordering::Relaxed), WAITERS);

    let error = requester
        .load_image_dependency("levels/main.dep", AssetPath::relative("late.png"))
        .expect_err("closed assets reject same-thread reservations");
    assert!(error.to_string().contains("closed"));
    Ok(())
}
