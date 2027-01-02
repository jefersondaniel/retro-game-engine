+++
title = "Write a save backend"
description = "Delay a write in a test and check which checkpoint the game can report as saved."
weight = 137
+++

A player reaches level two, then level three before the first save finishes.
When can you tell them it's safe to leave? Build a small
[StorageBackend](@/reference/storage-backend.md) that makes this overlap
repeatable. You can test it without a window or a save folder.

If you only need to choose what a checkpoint contains, start with
[Saving data](@/concepts/saving-data.md). Change the backend when you
need to control where bytes go or how the game learns that a write
finished. You can do this with a standard host.

## Make each write take two polls

In the [Quick Start project](@/quick-start/_index.md), create
`tests/backend.rs` beside the `src` folder. Keep the dependency name
`engine`. The test uses the host's internal `StorageDriver` to advance
time by hand. Keep that part in the test.

The driver starts a write once. On later calls it asks whether the
write finished. Hold the batch on the first poll. On the second,
hand it to `MemoryStorage`, which finishes immediately. This particular
backend forgets everything when dropped.

<!-- BEGIN COMPILED: delayed-backend -->

```rust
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
```
<!-- END COMPILED: delayed-backend -->

The assertion catches a second start while the first batch is still
waiting. The unwrap relies on the driver polling only an active write.
The test accepts one storage ID so that a spelling mistake fails the
load. A real backend serving several games should use the validated
ID to keep their records separate.

## Follow both saves

Append this test to the same file. Each `pump` stands for the work a
host does after a game frame. A flush gives you a receipt for changes
made so far. Keep both receipts.

<!-- BEGIN COMPILED: delayed-test -->

```rust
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
```
<!-- END COMPILED: delayed-test -->

Run it from the game folder.

```sh
cargo test --test backend
```

Look for `two_saves ... ok`. Here's what the assertions distinguish.

| Pump | Backend work | What the game knows |
| --- | --- | --- |
| 1 | Start level two | First save requested |
| 2 | Still waiting | Reading the key already gives level three |
| 3 | Finish level two and start level three | Only the first receipt says `Saved` |
| 4 | Still waiting | The second save is in progress |
| 5 | Finish level three | The second receipt says `Saved` |

Try removing the last pump. The final assertion should report
`Saving`. Restore it. If both receipts finish together, check that
you started the first write before setting level three. Changes to
one key still waiting to start can collapse into a single write.

## Connect your own destination

Use [the Game::storage example](@/reference/storage-backend.md#choose-where-data-lives)
to return your boxed backend. Set `GameConfig::storage_id` too. An
unset ID disables storage even when a backend is available.

- On load, return one `StoredEntries` containing the saved keys and
  bytes. An empty collection means a successful first visit. Report
  a read error separately. The driver lets the game start empty with
  a failed status after a load error. Check that status before writing
  defaults over records you couldn't read.
- On write, send the owned batch to a background thread or a browser
  operation. Apply `Set` by replacing the value and `Remove` by deleting
  it. Deleting an absent key succeeds. This lets you repeat a partially
  completed batch after a failure.
- Poll without waiting. Return `Pending` until you know the outcome.
  Reporting success when you merely queued the work can let the player
  quit too soon. On failure return the error. The driver retains changes
  for retry after a delay or on another flush. Keep newer edits in mind
  when checking the retry.

For a custom host, call `StorageDriver::start` once and keep both
objects it returns. Wait for `poll_load` to return true before creating
the game. Yield between polls on an event loop. If you must give up
on a pending load, `abandon_load` drops the backend to protect unread
saves. That session can't persist changes. On hosts that can block,
use `finish_storage_blocking` at shutdown and check its result.

Before shipping, save a known value, close the game and read it in a
fresh process. Repeat with a failed write. This test covers the timing
of acknowledgements. Only a restart with your actual destination checks
that the bytes survived.
