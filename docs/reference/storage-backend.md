+++
title = "StorageBackend"
+++

A `StorageBackend` decides where a game's saved data lives. Each host has a default: `FileStorage` in the user data directory on desktop, `FileStorage` in the frontend save directory on libretro, and IndexedDB on the web. Return a backend from `Game::storage()` to replace it, for example to keep data only in memory or to sync it to a service.

Backends only move bytes. Key validation, size limits, change coalescing, and retries are done by the engine, so every backend behaves the same for game code. A backend lives on the game thread and must never block a frame: `start_load` and `start_write` begin work and return, and the host polls `poll_load` and `poll_write` once per frame until they are ready. Slow work belongs on a background thread or an asynchronous browser API.

## Choose Where Data Lives

`MemoryStorage` keeps data only while the game runs, which suits kiosk builds, demos, and tests.

<!-- BEGIN COMPILED: storage-backend -->

```rust
pub struct DemoGame;

impl Game for DemoGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "Kiosk Demo",
            storage_id: StorageId::new("com.example.kiosk-demo"),
            ..GameConfig::default()
        }
    }

    // A kiosk build keeps progress only until the game closes.
    fn storage() -> Option<Box<dyn StorageBackend>> {
        Some(Box::new(engine::MemoryStorage::new()))
    }

    fn new(_ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        Ok(Self)
    }

    fn frame(&mut self, _ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        Ok(())
    }
}
```
<!-- END COMPILED: storage-backend -->

`FileStorage::new(root)` stores each key as `<root>/<storage id>/<key>.bin`, replacing files atomically. It is not available on the web host.

<!-- API: engine::StorageBackend -->

<!-- API: engine::StoredEntries -->

<!-- API: engine::StorageChanges -->

<!-- API: engine::StorageChange -->

<!-- API: engine::MemoryStorage -->

<!-- API: engine::FileStorage -->

## Continue

[Storage](@/reference/storage.md) is the game-facing side of every backend. [Saving data](@/concepts/saving-data.md) describes the host defaults.
