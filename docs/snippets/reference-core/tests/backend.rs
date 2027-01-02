//! Check delayed writes through the host driver without disk access.

// ANCHOR: delayed-backend
use engine::host::StorageDriver;
use engine::{
    MemoryStorage, StorageBackend, StorageChanges, StorageFlushStatus, StorageId, StoredEntries,
};
use std::{task::Poll, time::Duration};

#[derive(Default)]
struct Delayed {
    records: MemoryStorage,
    writing: Option<StorageChanges>,
    wait: bool,
}

impl StorageBackend for Delayed {
    fn start_load(&mut self, id: &str) -> anyhow::Result<()> {
        anyhow::ensure!(id == "org.example.practice");
        self.records.start_load(id)
    }

    fn poll_load(&mut self) -> Poll<anyhow::Result<StoredEntries>> {
        self.records.poll_load()
    }

    fn start_write(&mut self, changes: StorageChanges) -> anyhow::Result<()> {
        assert!(self.writing.is_none());
        self.writing = Some(changes);
        self.wait = true;
        Ok(())
    }

    fn poll_write(&mut self) -> Poll<anyhow::Result<()>> {
        if std::mem::take(&mut self.wait) {
            return Poll::Pending;
        }
        let changes = self.writing.take().unwrap();
        self.records.start_write(changes)?;
        self.records.poll_write()
    }
}
// ANCHOR_END: delayed-backend

// ANCHOR: delayed-test
#[test]
fn two_saves() -> anyhow::Result<()> {
    let id = StorageId::new("org.example.practice");
    let (mut driver, mut data) = StorageDriver::start(id, Box::new(Delayed::default()))?;
    assert!(driver.poll_load(&mut data));

    let dt = Duration::from_millis(20);
    data.set("level", vec![2])?;
    let first = data.flush();
    driver.pump(&mut data, dt);
    data.set("level", vec![3])?;
    let second = data.flush();
    driver.pump(&mut data, dt);
    assert_eq!(data.get("level"), Some(&[3][..]));
    assert_eq!(data.flush_status(first), StorageFlushStatus::Saving);

    driver.pump(&mut data, dt);
    assert_eq!(data.flush_status(first), StorageFlushStatus::Saved);
    assert_eq!(data.flush_status(second), StorageFlushStatus::Saving);

    driver.pump(&mut data, dt);
    driver.pump(&mut data, dt);
    assert_eq!(data.flush_status(second), StorageFlushStatus::Saved);
    Ok(())
}
// ANCHOR_END: delayed-test
