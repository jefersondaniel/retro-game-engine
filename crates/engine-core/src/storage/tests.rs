//! Storage API, limits, driver scheduling, and file backend tests.

use std::cell::RefCell;
use std::rc::Rc;
use std::task::Poll;
use std::time::Duration;

use super::*;

const ID: StorageId = StorageId::new("com.example.test");

fn started(backend: impl StorageBackend + 'static) -> (StorageDriver, Storage) {
    let (mut driver, mut storage) = StorageDriver::start(ID, Box::new(backend)).expect("start");
    assert!(driver.poll_load(&mut storage));
    (driver, storage)
}

#[test]
fn set_get_remove_round_trip() {
    let (_, mut storage) = started(MemoryStorage::new());
    storage.set("high_score", 4200u32.to_le_bytes()).unwrap();
    assert_eq!(storage.get("high_score"), Some(&4200u32.to_le_bytes()[..]));
    assert_eq!(storage.keys().collect::<Vec<_>>(), vec!["high_score"]);
    storage.remove("high_score").unwrap();
    assert_eq!(storage.get("high_score"), None);
    storage.remove("never-set").unwrap();
}

#[test]
fn unset_id_disables_storage_with_a_clear_error() {
    let (_, mut storage) =
        StorageDriver::start(StorageId::unset(), Box::new(MemoryStorage::new())).unwrap();
    assert!(!storage.is_enabled());
    assert_eq!(storage.set("a", [1]), Err(StorageError::Disabled));
    assert!(storage.get("a").is_none());
}

#[test]
fn invalid_ids_are_rejected_at_start() {
    for id in ["", ".hidden", "has space", "a/b", "con", "COM1.game"] {
        let result = StorageDriver::start(StorageId::new(id), Box::new(MemoryStorage::new()));
        assert!(result.is_err(), "{id:?} should be rejected");
    }
}

#[test]
fn key_rules_keep_names_portable() {
    let (_, mut storage) = started(MemoryStorage::new());
    for key in ["settings", "slot-1", "level_3.progress", "A9"] {
        storage
            .set(key, [1])
            .unwrap_or_else(|error| panic!("{key}: {error}"));
    }
    let too_long = "k".repeat(MAX_STORAGE_KEY_LEN + 1);
    for key in [
        "",
        ".x",
        "-x",
        "a/b",
        "a b",
        "nul",
        "lpt3.save",
        too_long.as_str(),
    ] {
        assert!(
            matches!(storage.set(key, [1]), Err(StorageError::InvalidKey { .. })),
            "{key:?} should be rejected"
        );
    }
}

#[test]
fn value_and_total_limits_leave_storage_unchanged() {
    let (_, mut storage) = started(MemoryStorage::new());
    let too_big = vec![0; MAX_STORAGE_VALUE_BYTES + 1];
    assert!(matches!(
        storage.set("big", too_big),
        Err(StorageError::ValueTooLarge { .. })
    ));

    let chunk = vec![0; MAX_STORAGE_VALUE_BYTES];
    for index in 0..MAX_STORAGE_TOTAL_BYTES / MAX_STORAGE_VALUE_BYTES {
        storage
            .set(&format!("chunk{index}"), chunk.clone())
            .unwrap();
    }
    assert!(matches!(
        storage.set("one-more", [1]),
        Err(StorageError::StorageFull { .. })
    ));
    assert!(storage.get("one-more").is_none());
    // Replacing a value counts only the difference.
    storage
        .set("chunk0", vec![1; MAX_STORAGE_VALUE_BYTES])
        .unwrap();
}

#[test]
fn loaded_entries_are_visible_before_the_game_starts() {
    let backend = MemoryStorage::with_entries([("settings".to_owned(), b"volume=3".to_vec())]);
    let (_, storage) = started(backend);
    assert_eq!(storage.get("settings"), Some(&b"volume=3"[..]));
    assert_eq!(storage.status(), StorageStatus::Saved);
}

#[test]
fn invalid_loaded_entries_are_skipped_and_reported() {
    let backend = MemoryStorage::with_entries([
        ("good".to_owned(), vec![1]),
        ("bad key".to_owned(), vec![2]),
    ]);
    let (_, storage) = started(backend);
    assert!(storage.get("good").is_some());
    assert!(matches!(storage.status(), StorageStatus::Failed(_)));
}

/// Records writes and lets tests decide when they complete.
#[derive(Clone, Default)]
struct ScriptedBackend {
    state: Rc<RefCell<Scripted>>,
}

#[derive(Default)]
struct Scripted {
    writes: Vec<Vec<(String, Option<Vec<u8>>)>>,
    pending: bool,
    next_result: Option<anyhow::Result<()>>,
    fail_start: bool,
    load_pending: bool,
}

impl ScriptedBackend {
    fn complete(&self, result: anyhow::Result<()>) {
        self.state.borrow_mut().next_result = Some(result);
    }

    fn writes(&self) -> Vec<Vec<(String, Option<Vec<u8>>)>> {
        self.state.borrow().writes.clone()
    }
}

impl StorageBackend for ScriptedBackend {
    fn start_load(&mut self, _id: &str) -> anyhow::Result<()> {
        Ok(())
    }

    fn poll_load(&mut self) -> Poll<anyhow::Result<StoredEntries>> {
        if self.state.borrow().load_pending {
            return Poll::Pending;
        }
        Poll::Ready(Ok(StoredEntries::new()))
    }

    fn start_write(&mut self, changes: StorageChanges) -> anyhow::Result<()> {
        let mut state = self.state.borrow_mut();
        if state.fail_start {
            anyhow::bail!("disk unavailable");
        }
        state.writes.push(
            changes
                .iter()
                .map(|change| match change {
                    StorageChange::Set { key, value } => (key.clone(), Some(value.to_vec())),
                    StorageChange::Remove { key } => (key.clone(), None),
                })
                .collect(),
        );
        state.pending = true;
        Ok(())
    }

    fn poll_write(&mut self) -> Poll<anyhow::Result<()>> {
        let mut state = self.state.borrow_mut();
        match state.next_result.take() {
            Some(result) => {
                state.pending = false;
                Poll::Ready(result)
            }
            None => Poll::Pending,
        }
    }
}

#[test]
fn writes_one_batch_at_a_time_and_coalesces_while_in_flight() {
    let backend = ScriptedBackend::default();
    let (mut driver, mut storage) = started(backend.clone());

    storage.set("a", [1]).unwrap();
    driver.pump(&mut storage, Duration::ZERO);
    assert_eq!(backend.writes().len(), 1);
    assert_eq!(storage.status(), StorageStatus::Saving);

    // While the first write is in flight, later sets coalesce per key.
    storage.set("a", [2]).unwrap();
    storage.set("a", [3]).unwrap();
    storage.remove("b").unwrap();
    driver.pump(&mut storage, Duration::ZERO);
    assert_eq!(backend.writes().len(), 1);

    backend.complete(Ok(()));
    driver.pump(&mut storage, Duration::ZERO);
    assert_eq!(backend.writes()[1], vec![("a".to_owned(), Some(vec![3]))]);

    backend.complete(Ok(()));
    driver.pump(&mut storage, Duration::ZERO);
    assert_eq!(storage.status(), StorageStatus::Saved);
}

#[test]
fn setting_the_same_value_schedules_no_write() {
    let backend = ScriptedBackend::default();
    let (mut driver, mut storage) = started(backend.clone());
    storage.set("a", [1]).unwrap();
    driver.pump(&mut storage, Duration::ZERO);
    backend.complete(Ok(()));
    driver.pump(&mut storage, Duration::ZERO);

    storage.set("a", [1]).unwrap();
    driver.pump(&mut storage, Duration::ZERO);
    assert_eq!(backend.writes().len(), 1);
    assert_eq!(storage.status(), StorageStatus::Saved);
}

#[test]
fn failed_write_keeps_data_reports_failure_and_retries() {
    let backend = ScriptedBackend::default();
    let (mut driver, mut storage) = started(backend.clone());
    storage.set("a", [1]).unwrap();
    driver.pump(&mut storage, Duration::ZERO);
    backend.complete(Err(anyhow::anyhow!("quota exceeded")));
    driver.pump(&mut storage, Duration::ZERO);

    let StorageStatus::Failed(message) = storage.status() else {
        panic!("expected failure");
    };
    assert!(message.contains("quota exceeded"));
    assert_eq!(storage.get("a"), Some(&[1][..]));

    // Waits for the retry delay...
    driver.pump(&mut storage, Duration::from_millis(500));
    assert_eq!(backend.writes().len(), 1);
    // ...unless the game asks for a flush.
    storage.flush();
    driver.pump(&mut storage, Duration::ZERO);
    assert_eq!(backend.writes().len(), 2);
    assert_eq!(backend.writes()[1], vec![("a".to_owned(), Some(vec![1]))]);

    backend.complete(Ok(()));
    driver.pump(&mut storage, Duration::ZERO);
    assert_eq!(storage.status(), StorageStatus::Saved);
}

#[test]
fn retry_does_not_overwrite_a_newer_value() {
    let backend = ScriptedBackend::default();
    let (mut driver, mut storage) = started(backend.clone());
    storage.set("a", [1]).unwrap();
    driver.pump(&mut storage, Duration::ZERO);
    storage.set("a", [2]).unwrap();
    backend.complete(Err(anyhow::anyhow!("io")));
    driver.pump(&mut storage, Duration::ZERO);

    storage.flush();
    driver.pump(&mut storage, Duration::ZERO);
    assert_eq!(backend.writes()[1], vec![("a".to_owned(), Some(vec![2]))]);
}

#[test]
fn start_write_errors_are_retried_too() {
    let backend = ScriptedBackend::default();
    backend.state.borrow_mut().fail_start = true;
    let (mut driver, mut storage) = started(backend.clone());
    storage.set("a", [1]).unwrap();
    driver.pump(&mut storage, Duration::ZERO);
    assert!(matches!(storage.status(), StorageStatus::Failed(_)));

    backend.state.borrow_mut().fail_start = false;
    driver.pump(&mut storage, RETRY_DELAY_FOR_TESTS);
    driver.pump(&mut storage, Duration::ZERO);
    assert_eq!(backend.writes().len(), 1);
}

#[test]
fn abandoned_load_runs_without_saving() {
    let backend = ScriptedBackend::default();
    backend.state.borrow_mut().load_pending = true;
    let (mut driver, mut storage) = StorageDriver::start(ID, Box::new(backend.clone())).unwrap();
    assert!(!driver.poll_load(&mut storage));

    driver.abandon_load(&mut storage, "timed out");
    assert!(driver.poll_load(&mut storage));
    assert!(matches!(storage.status(), StorageStatus::Failed(_)));
    storage.set("a", [1]).unwrap();
    driver.pump(&mut storage, Duration::ZERO);
    assert!(backend.writes().is_empty());
    assert_eq!(storage.get("a"), Some(&[1][..]));
}

const RETRY_DELAY_FOR_TESTS: Duration = Duration::from_secs(3);

#[test]
fn file_storage_round_trips_through_the_driver() {
    let root = std::env::temp_dir().join(format!(
        "engine-storage-test-{}-{}",
        std::process::id(),
        line!()
    ));
    let _ = std::fs::remove_dir_all(&root);

    let (mut driver, mut storage) = started(FileStorage::new(&root));
    storage.set("settings", b"volume=3".to_vec()).unwrap();
    storage.set("temp", [9]).unwrap();
    assert!(driver::finish_storage_blocking(
        &mut driver,
        &mut storage,
        Duration::from_secs(5)
    ));
    storage.remove("temp").unwrap();
    assert!(driver::finish_storage_blocking(
        &mut driver,
        &mut storage,
        Duration::from_secs(5)
    ));

    let dir = root.join("com.example.test");
    assert_eq!(
        std::fs::read(dir.join("settings.bin")).unwrap(),
        b"volume=3"
    );
    assert!(!dir.join("temp.bin").exists());

    // A fresh start sees what the previous session saved.
    let (_, reloaded) = started(FileStorage::new(&root));
    assert_eq!(reloaded.get("settings"), Some(&b"volume=3"[..]));
    assert!(reloaded.get("temp").is_none());
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_flush_is_saving_until_its_write_succeeds() {
    let backend = ScriptedBackend::default();
    let (mut driver, mut storage) = started(backend.clone());
    storage.set("settings", [1]).unwrap();
    let flush = storage.flush();
    assert_eq!(storage.flush_status(flush), StorageFlushStatus::Saving);
    driver.pump(&mut storage, Duration::ZERO);
    assert_eq!(
        storage.flush_status(flush),
        StorageFlushStatus::Saving,
        "in flight"
    );

    backend.complete(Ok(()));
    driver.pump(&mut storage, Duration::ZERO);
    assert_eq!(storage.flush_status(flush), StorageFlushStatus::Saved);
}

#[test]
fn a_flush_whose_write_fails_is_failed_until_a_retry_succeeds() {
    let backend = ScriptedBackend::default();
    let (mut driver, mut storage) = started(backend.clone());
    storage.set("settings", [1]).unwrap();
    let flush = storage.flush();
    driver.pump(&mut storage, Duration::ZERO);
    backend.complete(Err(anyhow::anyhow!("quota exceeded")));
    driver.pump(&mut storage, Duration::ZERO);
    assert_eq!(storage.flush_status(flush), StorageFlushStatus::Failed);
    let StorageStatus::Failed(reason) = storage.status() else {
        panic!("expected the request to fail");
    };
    assert!(reason.contains("quota exceeded"));

    // The retry is in flight: still failed, as nothing is written yet.
    driver.pump(&mut storage, RETRY_DELAY_FOR_TESTS);
    assert_eq!(backend.writes().len(), 2);
    assert_eq!(storage.flush_status(flush), StorageFlushStatus::Failed);
    backend.complete(Ok(()));
    driver.pump(&mut storage, Duration::ZERO);
    assert_eq!(storage.flush_status(flush), StorageFlushStatus::Saved);
}

#[test]
fn a_failure_from_before_a_flush_does_not_fail_it() {
    // Loading skipped an entry, so the store as a whole reads failed.
    let backend = MemoryStorage::with_entries([("bad key".to_owned(), vec![2])]);
    let (mut driver, mut storage) = started(backend);
    assert!(matches!(storage.status(), StorageStatus::Failed(_)));

    storage.set("settings", [1]).unwrap();
    let flush = storage.flush();
    assert_eq!(storage.flush_status(flush), StorageFlushStatus::Saving);
    driver.pump(&mut storage, Duration::ZERO);
    driver.pump(&mut storage, Duration::ZERO);
    assert_eq!(storage.flush_status(flush), StorageFlushStatus::Saved);
}

#[test]
fn a_flush_waits_for_the_write_that_holds_its_changes() {
    let backend = ScriptedBackend::default();
    let (mut driver, mut storage) = started(backend.clone());
    storage.set("a", [1]).unwrap();
    let first = storage.flush();
    driver.pump(&mut storage, Duration::ZERO);

    // Set while the first write is in flight: the second write holds it.
    storage.set("a", [2]).unwrap();
    let second = storage.flush();
    backend.complete(Ok(()));
    driver.pump(&mut storage, Duration::ZERO);
    assert_eq!(storage.flush_status(first), StorageFlushStatus::Saved);
    assert_eq!(storage.flush_status(second), StorageFlushStatus::Saving);

    backend.complete(Err(anyhow::anyhow!("io")));
    driver.pump(&mut storage, Duration::ZERO);
    assert_eq!(
        storage.flush_status(first),
        StorageFlushStatus::Saved,
        "stays saved"
    );
    assert_eq!(storage.flush_status(second), StorageFlushStatus::Failed);
}

#[test]
fn a_flush_with_nothing_new_during_a_write_is_decided_by_that_write_alone() {
    for later_write_fails in [false, true] {
        let backend = ScriptedBackend::default();
        let (mut driver, mut storage) = started(backend.clone());
        storage.set("settings", [1]).unwrap();
        let first = storage.flush();
        driver.pump(&mut storage, Duration::ZERO);

        // Asked while the write is in flight, with nothing changed since.
        let second = storage.flush();
        // A later, unrelated change waits for a write of its own.
        storage.set("progress", [2]).unwrap();
        backend.complete(Ok(()));
        driver.pump(&mut storage, Duration::ZERO);
        assert_eq!(storage.flush_status(first), StorageFlushStatus::Saved);
        assert_eq!(storage.flush_status(second), StorageFlushStatus::Saved);

        let result = if later_write_fails {
            Err(anyhow::anyhow!("io"))
        } else {
            Ok(())
        };
        backend.complete(result);
        driver.pump(&mut storage, Duration::ZERO);
        assert_eq!(
            storage.flush_status(second),
            StorageFlushStatus::Saved,
            "the later write can't take it back"
        );
    }

    // Asked while nothing waits and nothing is in flight, then a change set
    // before the next pump: its changes were already written, so the change's
    // write, failing, can't fail it.
    let backend = ScriptedBackend::default();
    let (mut driver, mut storage) = started(backend.clone());
    storage.set("settings", [1]).unwrap();
    driver.pump(&mut storage, Duration::ZERO);
    backend.complete(Ok(()));
    driver.pump(&mut storage, Duration::ZERO);
    let idle = storage.flush();
    storage.set("progress", [2]).unwrap();
    driver.pump(&mut storage, Duration::ZERO);
    backend.complete(Err(anyhow::anyhow!("io")));
    driver.pump(&mut storage, Duration::ZERO);
    assert_eq!(storage.flush_status(idle), StorageFlushStatus::Saved);

    // And when the write it waited for fails, so does it.
    let backend = ScriptedBackend::default();
    let (mut driver, mut storage) = started(backend.clone());
    storage.set("settings", [1]).unwrap();
    driver.pump(&mut storage, Duration::ZERO);
    let waiting = storage.flush();
    backend.complete(Err(anyhow::anyhow!("io")));
    driver.pump(&mut storage, Duration::ZERO);
    assert_eq!(storage.flush_status(waiting), StorageFlushStatus::Failed);
}

#[test]
fn a_flush_with_nothing_to_write_is_saved_by_the_next_pump() {
    let backend = ScriptedBackend::default();
    let (mut driver, mut storage) = started(backend.clone());
    storage.set("a", [1]).unwrap();
    driver.pump(&mut storage, Duration::ZERO);
    backend.complete(Ok(()));
    driver.pump(&mut storage, Duration::ZERO);

    storage.set("a", [1]).unwrap();
    let flush = storage.flush();
    assert_eq!(storage.flush_status(flush), StorageFlushStatus::Saving);
    driver.pump(&mut storage, Duration::ZERO);
    assert_eq!(storage.flush_status(flush), StorageFlushStatus::Saved);
    assert_eq!(backend.writes().len(), 1, "nothing new written");
}

#[test]
fn a_flush_fails_when_nothing_can_be_written() {
    let (_, mut disabled) =
        StorageDriver::start(StorageId::unset(), Box::new(MemoryStorage::new())).unwrap();
    let flush = disabled.flush();
    assert_eq!(disabled.flush_status(flush), StorageFlushStatus::Failed);

    let backend = ScriptedBackend::default();
    backend.state.borrow_mut().load_pending = true;
    let (mut driver, mut storage) = StorageDriver::start(ID, Box::new(backend)).unwrap();
    driver.abandon_load(&mut storage, "timed out");
    storage.set("a", [1]).unwrap();
    let flush = storage.flush();
    driver.pump(&mut storage, Duration::ZERO);
    assert_eq!(storage.flush_status(flush), StorageFlushStatus::Failed);
    let StorageStatus::Failed(reason) = storage.status() else {
        panic!("expected the request to fail");
    };
    assert!(reason.contains("timed out"));
}

#[test]
fn a_saved_flush_survives_a_restart_through_file_storage() {
    let root = std::env::temp_dir().join(format!(
        "engine-storage-test-{}-{}",
        std::process::id(),
        line!()
    ));
    let _ = std::fs::remove_dir_all(&root);

    let (mut driver, mut storage) = started(FileStorage::new(&root));
    storage.set("settings", b"volume=3".to_vec()).unwrap();
    let flush = storage.flush();
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while storage.flush_status(flush) == StorageFlushStatus::Saving {
        assert!(
            std::time::Instant::now() < deadline,
            "the write never finished"
        );
        driver.pump(&mut storage, Duration::ZERO);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(storage.flush_status(flush), StorageFlushStatus::Saved);
    drop(driver);
    drop(storage);

    let (_, reloaded) = started(FileStorage::new(&root));
    assert_eq!(reloaded.get("settings"), Some(&b"volume=3"[..]));
    std::fs::remove_dir_all(&root).unwrap();
}
