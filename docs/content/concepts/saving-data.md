+++
title = "Saving Data"
weight = 120
+++

## Save Between Sessions

Settings, high scores, unlocked levels, and save slots live in `ctx.storage`, a
small key-value store that survives after the game closes. Give the game a
stable identity in its configuration, read saved values when it starts, and
write them back whenever they change:

```rust
fn config() -> GameConfig {
    GameConfig {
        title: "Space Dodge",
        storage_id: StorageId::new("com.example.space-dodge"),
        ..GameConfig::default()
    }
}

fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
    let high_score = ctx
        .storage
        .get("high_score")
        .and_then(|bytes| bytes.try_into().ok())
        .map(u32::from_le_bytes)
        .unwrap_or(0);
    Ok(Self { high_score })
}

fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
    if self.score > self.high_score {
        self.high_score = self.score;
        ctx.storage.set("high_score", self.high_score.to_le_bytes())?;
    }
    Ok(())
}
```

Values are bytes. Small numbers and text can be encoded directly; larger state
usually uses the game's own format. Keys are short portable names such as
`settings` or `slot-1`.

## Never Wait On A Disk

The host loads everything saved for the game before `Game::new`, so the
constructor already sees the previous session. After that, `get` and `set`
work on memory and return immediately. The host writes changes in the
background, with at most one write in flight; several `set` calls on the same
key before the next write only write the latest value. Calling `set` every
frame with unchanged bytes schedules nothing.

`flush` asks for pending changes to be written now, which is useful at a
checkpoint. It does not wait. Before the game exits, the desktop, Android,
iOS, and libretro hosts write everything pending, waiting a few seconds at
most.

## Failure Is Visible, Not Fatal

`set` returns a `StorageError` and changes nothing when storage is disabled
(no `storage_id`), the key is invalid, or a size limit would be exceeded: 64
bytes per key, 1 MiB per value, 16 MiB in total.

A failed write never stops the game. The data stays in memory, the
engine retries the write, and `status()` reports `StorageStatus::Failed` with
a reason until a write succeeds. A game can show a "progress could not be
saved" warning from that status.

A failed startup load also leaves the game running, with empty storage and a
`Failed` status. On the web this includes a browser that does not answer
within 10 seconds; the game then keeps its changes in memory only, so it
cannot overwrite data it never loaded.

## Where Each Host Keeps It

| Host | Default location |
|---|---|
| Desktop (Linux) | `$XDG_DATA_HOME/<storage id>/`, or `~/.local/share/<storage id>/` |
| Desktop (macOS) | `~/Library/Application Support/<storage id>/` |
| Desktop (Windows) | `%APPDATA%\<storage id>\` |
| Android | The app's private internal data directory, `<files dir>/<storage id>/` |
| iOS | `Library/Application Support/<storage id>/` inside the app's sandbox |
| libretro | The frontend save directory, or the content directory when the frontend has none |
| Web | An IndexedDB database named `retro-game-engine/<storage id>` in the page's origin |

File backends store each key as `<key>.bin` and replace files atomically, so
a crash leaves either the old value or the new one. Browsers may clear
IndexedDB under storage pressure; the web host asks the browser to keep it,
but the browser decides.

To keep data somewhere else, return a backend from `Game::storage()`:
`MemoryStorage` for builds that must not write anything, `FileStorage` with a
custom root, or a custom `StorageBackend`. See
[Storage](/reference/storage/) and [StorageBackend](/reference/storage-backend/)
for the full API.
