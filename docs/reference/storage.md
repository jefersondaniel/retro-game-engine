+++
title = "Storage"
+++

`Storage` is the game's saved data, available as `ctx.storage` in every callback. It maps short string keys to byte values. The host loads everything saved for the game before `Game::new` runs, so reads in the constructor already see the previous session's data.

Reads and writes work on memory and return immediately; they never wait for a disk or the browser. The host writes changes in the background, coalescing repeated `set` calls on the same key, and tries to finish pending writes on normal shutdown where the host allows it. A failed write, timeout or abrupt exit can still lose pending changes. Storage is disabled until [`GameConfig::storage_id`](@/reference/storage-id.md) is set.

## Load And Save

Set a storage id in the configuration and read saved values in `Game::new`. The example stores a high score as four little-endian bytes. An unreadable score starts at zero. Before replacing it, the save helper keeps its bytes under a backup key that sorts first. If either `set` fails, report the error and let the player carry on.

<!-- BEGIN COMPILED: storage-config -->

```rust
pub struct SavingGame {
    pub high_score: u32,
}

impl Game for SavingGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "Space Dodge",
            // Choose once and never change it: a new id starts with empty storage.
            storage_id: StorageId::new("com.example.space-dodge"),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        if let StorageStatus::Failed(reason) = ctx.storage.status() {
            anyhow::bail!("could not load saved scores: {reason}");
        }
        let high_score = match ctx.storage.get("high_score") {
            None => 0,
            Some(bytes) => match bytes.try_into() {
                Ok(score) => u32::from_le_bytes(score),
                Err(_) => {
                    engine::log::warn!("Unreadable high score. Starting at zero.");
                    0
                }
            },
        };
        Ok(Self { high_score })
    }

    fn frame(&mut self, _ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        Ok(())
    }
}
```
<!-- END COMPILED: storage-config -->

`set` returns an error and changes nothing when storage is disabled, the key breaks the naming rules, or a [size limit](@/reference/storage-limits.md) would be exceeded. `flush` asks the host to write pending changes as soon as possible and returns a request immediately. Check `flush_status(request)` on later frames before reporting that a checkpoint was saved.

<!-- BEGIN COMPILED: storage-save -->

```rust
pub fn save_high_score(storage: &mut Storage, score: u32) -> Result<StorageFlush, StorageError> {
    if let Some(old) = storage.get("high_score").filter(|bytes| bytes.len() != 4) {
        storage.set("backup-high_score", old.to_vec())?;
    }
    storage.set("high_score", score.to_le_bytes())?;
    // Keep the returned request and check flush_status on later frames.
    Ok(storage.flush())
}
```
<!-- END COMPILED: storage-save -->

## Report Save Problems

A failed write never loses data in memory; the engine keeps the change and retries. `status` tells the game whether it should show a saving indicator or warn the player.

<!-- BEGIN COMPILED: storage-status -->

```rust
pub fn save_indicator(storage: &Storage) -> &'static str {
    match storage.status() {
        StorageStatus::Saved => "",
        StorageStatus::Saving => "Saving...",
        StorageStatus::Failed(_) => "Progress could not be saved",
    }
}
```
<!-- END COMPILED: storage-status -->

`status` covers the whole store, so an older failure keeps it `Failed` until some write succeeds. To tell the player how one save went, keep the request `flush` returns and ask `flush_status`, which allocates nothing and can be asked every frame: it is `Saving` until a write holding everything set before the request succeeds (`Saved`) or fails (`Failed`, until a retry succeeds).

<!-- BEGIN COMPILED: storage-flush-status -->

```rust
/// A settings screen's Save: the message follows this save alone, so an
/// older failure that a later write fixes doesn't show here.
pub struct SaveMessage {
    pub flush: Option<StorageFlush>,
}

impl SaveMessage {
    pub fn save(&mut self, storage: &mut Storage, settings: &[u8]) {
        self.flush = match storage.set("settings", settings) {
            Ok(()) => Some(storage.flush()),
            // Nothing was kept: no request to wait for.
            Err(_) => None,
        };
    }

    pub fn text(&self, storage: &Storage) -> &'static str {
        let Some(flush) = self.flush else {
            return "Settings not saved";
        };
        match storage.flush_status(flush) {
            StorageFlushStatus::Saving => "Saving...",
            StorageFlushStatus::Saved => "Settings saved",
            StorageFlushStatus::Failed => "Settings not saved",
        }
    }
}
```
<!-- END COMPILED: storage-flush-status -->

<!-- API: engine::Storage -->

<!-- API: engine::StorageFlush -->

<!-- API: engine::StorageFlushStatus -->

<!-- API: engine::StorageStatus -->

<!-- API: engine::StorageError -->

## Continue

[StorageId](@/reference/storage-id.md) names the saved data, [Storage limits](@/reference/storage-limits.md) lists the size limits, and [StorageBackend](@/reference/storage-backend.md) replaces where data is kept. [Saving data](@/concepts/saving-data.md) explains where each host stores it.

For a complete example, [keep a game's best time](@/tutorials/finish-the-game.md#keep-the-best-time).
The game checks each save request, shows a failure and can show a later confirmation after a retry.
