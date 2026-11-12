use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::*;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
enum Command {
    Add(i64),
    Fail,
    Panic,
}

/// Keeps a running total and replies with it after every command.
struct Counter {
    total: i64,
}

impl Worker for Counter {
    const NAME: &'static str = "counter";
    type Start = i64;
    type In = Command;
    type Out = i64;

    fn start(start: i64, out: &mut Outbox<i64>) -> anyhow::Result<Self> {
        anyhow::ensure!(start >= 0, "negative start");
        out.send(start);
        Ok(Self { total: start })
    }

    fn receive(&mut self, command: Command, out: &mut Outbox<i64>) -> anyhow::Result<()> {
        match command {
            Command::Add(amount) => self.total += amount,
            Command::Fail => anyhow::bail!("asked to fail"),
            Command::Panic => panic!("asked to panic"),
        }
        out.send(self.total);
        Ok(())
    }
}

struct Square;

impl Job for Square {
    const NAME: &'static str = "square";
    type Input = i64;
    type Output = i64;

    fn run(input: i64) -> anyhow::Result<i64> {
        match input {
            -1 => anyhow::bail!("no negatives"),
            -2 => panic!("job panicked"),
            _ => Ok(input * input),
        }
    }
}

fn registry() -> WorkerRegistry {
    let mut registry = WorkerRegistry::new();
    registry.add::<Counter>();
    registry.add_job::<Square>();
    registry
}

fn inline() -> Workers {
    Workers::inline(registry())
}

fn threads() -> Workers {
    let registry = registry().validated().unwrap();
    Workers::new(
        Arc::clone(&registry),
        Box::new(ThreadExecutor::new(registry)),
    )
}

/// Pump until `done` holds; threads answer asynchronously.
fn pump_until(workers: &mut Workers, mut done: impl FnMut(&mut Workers) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        workers.pump();
        if done(workers) {
            return;
        }
        assert!(Instant::now() < deadline, "workers did not answer in time");
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn workers_tell_whether_they_run_off_the_game_thread() {
    assert!(threads().run_in_background());
    assert!(!inline().run_in_background(), "inline workers run in pump");
    assert!(!Workers::default().run_in_background());
}

#[test]
fn inline_worker_answers_on_the_next_pump_in_order() {
    let mut workers = inline();
    let mut counter = workers.spawn::<Counter>(10).unwrap();
    assert_eq!(counter.status(), WorkerStatus::Starting);
    counter.send(Command::Add(1)).unwrap();
    counter.send(Command::Add(2)).unwrap();
    assert_eq!(counter.pending(), 2);
    assert_eq!(counter.next_message(), None, "nothing arrives mid-frame");

    workers.pump();
    assert_eq!(counter.status(), WorkerStatus::Running);
    assert_eq!(counter.messages().collect::<Vec<_>>(), vec![10, 11, 13]);
    assert_eq!(counter.pending(), 0);
}

#[test]
fn latest_keeps_only_the_newest_message() {
    let mut workers = inline();
    let mut counter = workers.spawn::<Counter>(0).unwrap();
    for amount in 1..=3 {
        counter.send(Command::Add(amount)).unwrap();
    }
    workers.pump();
    assert_eq!(counter.latest(), Some(6));
    assert_eq!(counter.next_message(), None);
}

#[test]
fn unregistered_workers_are_rejected() {
    let mut workers = Workers::default();
    assert_eq!(
        workers.spawn::<Counter>(0).unwrap_err(),
        WorkerError::NotRegistered { name: "counter" }
    );
}

#[test]
fn registration_rejects_bad_reserved_and_conflicting_names() {
    struct Named<const N: usize>;
    macro_rules! named {
        ($n:literal, $name:literal) => {
            impl Worker for Named<$n> {
                const NAME: &'static str = $name;
                type Start = ();
                type In = ();
                type Out = ();
                fn start(_: (), _: &mut Outbox<()>) -> anyhow::Result<Self> {
                    Ok(Self)
                }
                fn receive(&mut self, _: (), _: &mut Outbox<()>) -> anyhow::Result<()> {
                    Ok(())
                }
            }
        };
    }
    named!(0, "bad name");
    named!(1, "engine.mine");
    named!(2, "counter");

    for add in [
        WorkerRegistry::add::<Named<0>> as fn(&mut WorkerRegistry),
        WorkerRegistry::add::<Named<1>>,
        WorkerRegistry::add::<Named<2>>,
    ] {
        let mut registry = registry();
        add(&mut registry);
        assert!(matches!(
            registry.validated(),
            Err(WorkerError::InvalidRegistration(_))
        ));
    }

    let mut registry = registry();
    registry.add::<Counter>();
    assert!(registry.validated().is_ok(), "adding a type twice is fine");
}

#[test]
fn start_errors_fail_the_worker_and_reject_sends() {
    let mut workers = inline();
    let mut counter = workers.spawn::<Counter>(-1).unwrap();
    counter.send(Command::Add(1)).unwrap();
    workers.pump();
    let WorkerStatus::Failed(reason) = counter.status() else {
        panic!("worker should fail");
    };
    assert!(reason.contains("negative start"), "{reason}");
    assert!(!counter.can_send());
    assert!(matches!(
        counter.send(Command::Add(1)),
        Err(WorkerError::Failed { .. })
    ));
}

#[test]
fn receive_errors_and_panics_stop_the_worker_and_drop_queued_messages() {
    for (command, expected) in [
        (Command::Fail, "asked to fail"),
        (Command::Panic, "panicked: asked to panic"),
    ] {
        let mut workers = inline();
        let mut counter = workers.spawn::<Counter>(0).unwrap();
        counter.send(Command::Add(1)).unwrap();
        counter.send(command).unwrap();
        counter.send(Command::Add(1)).unwrap();
        workers.pump();
        assert_eq!(
            counter.messages().collect::<Vec<_>>(),
            vec![0, 1],
            "messages before the failure stay readable"
        );
        let WorkerStatus::Failed(reason) = counter.status() else {
            panic!("worker should fail");
        };
        assert!(reason.contains(expected), "{reason}");
        assert_eq!(counter.pending(), 0);
    }
}

#[test]
fn mailbox_is_bounded() {
    let mut workers = inline();
    let mut counter = workers.spawn::<Counter>(0).unwrap();
    for _ in 0..WORKER_MAILBOX_CAPACITY {
        counter.send(Command::Add(1)).unwrap();
    }
    assert!(!counter.can_send());
    assert_eq!(
        counter.send(Command::Add(1)),
        Err(WorkerError::MailboxFull { name: "counter" })
    );
    workers.pump();
    assert!(counter.can_send());
}

#[test]
fn worker_count_is_limited_and_dropping_frees_room() {
    let mut workers = inline();
    let mut handles: Vec<_> = (0..MAX_WORKERS)
        .map(|_| workers.spawn::<Counter>(0).unwrap())
        .collect();
    assert_eq!(workers.running(), MAX_WORKERS);
    assert_eq!(
        workers.spawn::<Counter>(0).unwrap_err(),
        WorkerError::TooManyWorkers
    );
    assert!(matches!(
        workers.pool::<Square>(1),
        Err(WorkerError::TooManyWorkers)
    ));
    handles.pop();
    assert!(workers.spawn::<Counter>(0).is_ok());
}

#[test]
fn thread_workers_move_values_and_shut_down() {
    let mut workers = threads();
    let mut counter = workers.spawn::<Counter>(5).unwrap();
    counter.send(Command::Add(2)).unwrap();
    let mut seen = Vec::new();
    pump_until(&mut workers, |_| {
        seen.extend(counter.messages());
        seen.len() == 2
    });
    assert_eq!(seen, vec![5, 7]);
    assert_eq!(counter.status(), WorkerStatus::Running);

    let mut failing = workers.spawn::<Counter>(0).unwrap();
    failing.send(Command::Panic).unwrap();
    pump_until(&mut workers, |_| {
        matches!(failing.status(), WorkerStatus::Failed(_))
    });

    assert!(workers.shutdown(Duration::from_secs(5)));
    assert!(matches!(counter.status(), WorkerStatus::Failed(_)));
}

#[test]
fn dropping_a_thread_handle_stops_its_thread() {
    let mut workers = threads();
    drop(workers.spawn::<Counter>(0).unwrap());
    assert_eq!(workers.running(), 0);
    assert!(workers.shutdown(Duration::from_secs(5)));
}

#[test]
fn job_pool_returns_tagged_results_and_reports_job_errors() {
    let mut workers = inline();
    let mut pool = workers.pool::<Square>(2).unwrap();
    assert_eq!(pool.size(), 2);
    let three = pool.submit(3).unwrap();
    let bad = pool.submit(-1).unwrap();
    let four = pool.submit(4).unwrap();
    assert_eq!(pool.pending(), 3);
    workers.pump();

    let mut results: Vec<_> = pool.finished().collect();
    results.sort_by_key(|(id, _)| *id);
    assert_eq!(results.len(), 3);
    assert_eq!(results[0], (three, Ok(9)));
    assert_eq!(results[1].0, bad);
    assert!(results[1].1.as_ref().unwrap_err().contains("no negatives"));
    assert_eq!(results[2], (four, Ok(16)));
    assert_eq!(pool.pending(), 0);
}

#[test]
fn job_pool_reports_jobs_lost_with_a_failed_worker() {
    let mut workers = inline();
    let mut pool = workers.pool::<Square>(1).unwrap();
    let crash = pool.submit(-2).unwrap();
    let after = pool.submit(5).unwrap();
    workers.pump();

    let results: Vec<_> = pool.finished().collect();
    let ids: Vec<_> = results.iter().map(|(id, _)| *id).collect();
    assert_eq!(ids, vec![crash, after]);
    assert!(results.iter().all(|(_, result)| result.is_err()));
    assert_eq!(pool.pending(), 0);
    assert!(matches!(pool.submit(1), Err(WorkerError::Failed { .. })));
}

#[test]
fn thread_job_pool_spreads_work() {
    let mut workers = threads();
    let mut pool = workers.pool::<Square>(3).unwrap();
    let ids: Vec<_> = (0..12).map(|n| pool.submit(n).unwrap()).collect();
    let mut results = Vec::new();
    pump_until(&mut workers, |_| {
        results.extend(pool.finished());
        results.len() == ids.len()
    });
    results.sort_by_key(|(id, _)| *id);
    let squares: Vec<_> = results.into_iter().map(|(_, r)| r.unwrap()).collect();
    assert_eq!(squares, (0..12).map(|n| n * n).collect::<Vec<_>>());
    assert!(workers.shutdown(Duration::from_secs(5)));
}

struct NoWorkersGame;

impl crate::Game for NoWorkersGame {
    fn new(_: &mut crate::FrameContext<'_>) -> crate::Result<Self> {
        Ok(Self)
    }

    fn frame(&mut self, _: &mut crate::FrameContext<'_>) -> crate::Result<()> {
        Ok(())
    }
}

#[test]
fn every_game_registry_can_decode_images_off_thread() {
    use crate::host::ImageDecodeJob;

    let registry = WorkerRegistry::for_game::<NoWorkersGame>().unwrap();
    let mut workers = Workers::new(
        Arc::clone(&registry),
        Box::new(InlineExecutor::new(registry)),
    );
    let mut pool = workers.pool::<ImageDecodeJob>(1).unwrap();
    assert!(pool.can_submit());

    let mut png = Vec::new();
    image::RgbaImage::from_pixel(3, 2, image::Rgba([1, 2, 3, 4]))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    pool.submit(("tile.png".to_owned(), png)).unwrap();
    pool.submit(("notes.txt".to_owned(), vec![0])).unwrap();
    workers.pump();

    let results: Vec<_> = pool.finished().map(|(_, result)| result).collect();
    let image = results[0]
        .as_ref()
        .ok()
        .map(|decoded| format!("{decoded:?}"))
        .unwrap();
    assert!(image.contains("width: 3, height: 2"), "{image}");
    assert!(results[1]
        .as_ref()
        .unwrap_err()
        .contains("unsupported image format"));
}
