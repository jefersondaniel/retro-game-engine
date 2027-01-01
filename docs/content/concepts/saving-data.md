+++
title = "Saving Data"
weight = 120
+++

## Save Between Sessions

Settings, high scores, unlocked levels, and save slots live in
`ctx.storage`: a small store of named values that survives after the game
closes. Each value is a list of bytes under a **key** (a name such as
`high-score` or `settings`).

**Storage is off until you name your game.** Give it a `storage_id` in
`config`; without one, saving returns an error. The ID names the folder (or
browser database) your saves go in, so pick one that will not change and will
not clash with other games, such as a reversed web address:

```rust
fn config() -> GameConfig {
    GameConfig {
        title: "Space Dodge",
        storage_id: StorageId::new("com.example.space-dodge"),
        ..GameConfig::default()
    }
}
```

## A High Score

The engine reads the saves before `new` runs, so `new` can read last
session's values right away:

```rust
struct SpaceDodge {
    score: u32,
    high_score: u32,
}

impl Game for SpaceDodge {
    // config as above

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        // Avoid overwriting a score we could not read.
        if let StorageStatus::Failed(reason) = ctx.storage.status() {
            anyhow::bail!("could not load saved scores: {reason}");
        }
        let high_score = match ctx.storage.get("high-score") {
            None => 0,
            Some(bytes) => match bytes.try_into() {
                Ok(score) => u32::from_le_bytes(score),
                Err(_) => {
                    engine::log::warn!("Unreadable high score. Starting at zero.");
                    0
                }
            },
        };
        Ok(Self { score: 0, high_score })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        // ... gameplay increases self.score ...
        if self.score > self.high_score {
            self.high_score = self.score;
            if let Err(error) = save_score(ctx.storage, self.high_score) {
                engine::log::warn!("Could not save the high score: {error}");
            }
        }
        Ok(())
    }
}

fn save_score(storage: &mut Storage, score: u32) -> Result<(), StorageError> {
    if let Some(old) = storage.get("high-score").filter(|bytes| bytes.len() != 4) {
        storage.set("backup-high-score", old.to_vec())?;
    }
    storage.set("high-score", score.to_le_bytes())
}
```

If the store failed to load, stop before writing anything. If just the
score is unreadable, let the player play. Keep its bytes under a backup
key before replacing it. If the backup is refused, the old score stays
where it was. The backup key comes first alphabetically because the
engine writes changes in key order.

Keys use letters, digits, `.`, `-`, and `_`, start with a letter or digit,
and are at most 64 characters, so they work as file names everywhere.

## Saving Whole Structs

For settings or a save slot with many fields, turn a struct into bytes with
[serde](https://serde.rs) and a format crate such as
[serde_json](https://docs.rs/serde_json) (readable) or
[postcard](https://docs.rs/postcard) (compact):

```rust
#[derive(serde::Serialize, serde::Deserialize, Default)]
#[serde(default)]
struct Settings {
    music_volume: f32,
    effects_volume: f32,
    fullscreen: bool,
}

// Loading, in new.
if let StorageStatus::Failed(reason) = ctx.storage.status() {
    anyhow::bail!("could not load settings: {reason}");
}
let settings: Settings = match ctx.storage.get("settings") {
    None => Settings::default(),
    Some(bytes) => serde_json::from_slice(bytes).unwrap_or_else(|error| {
        engine::log::warn!("Unreadable settings. Using defaults: {error}");
        Settings::default()
    }),
};

// Saving, when the player leaves the settings menu.
if let Err(error) = save_settings(ctx.storage, &settings) {
    engine::log::warn!("Could not save settings: {error}");
}

fn save_settings(storage: &mut Storage, settings: &Settings) -> anyhow::Result<()> {
    if let Some(old) = storage.get("settings") {
        if serde_json::from_slice::<Settings>(old).is_err() {
            storage.set("backup-settings", old.to_vec())?;
        }
    }
    storage.set("settings", serde_json::to_vec(settings)?)?;
    Ok(())
}
```

`#[serde(default)]` fills in fields that an older version of the game
did not save. The player's other settings survive. If the settings
cannot be decoded, use defaults and keep the unreadable bytes before
saving new settings. Renaming a field or changing its type can require
reading the old format yourself.

## Never Wait On A Disk

The host loads everything saved for the game before `Game::new`, so the
constructor already sees the previous session. After that, `get` and `set`
work on memory and return immediately. The host writes changes in the
background, with at most one write in flight; several `set` calls on the same
key before the next write only write the latest value. Calling `set` every
frame with unchanged bytes schedules nothing.

`flush` asks for pending changes to be written as soon as possible. It
returns immediately. A crash before the write finishes can still lose the
checkpoint. Keep the request if you want to tell the player when it is saved:

```rust
// The player reached a checkpoint.
ctx.storage.set("slot-1", serde_json::to_vec(&self.progress)?)?;
let request = ctx.storage.flush();
// Keep `request` in your game and check flush_status(request) on later frames.
```

On normal shutdown, desktop, Android, iOS and libretro try to finish
pending writes for up to five seconds. A write can fail or time out.
A phone can kill a background app without calling that shutdown code.
A browser tab can close while a write is pending. Save during play and
wait for `StorageFlushStatus::Saved` before confirming a checkpoint.

## Failure Is Visible, Not Fatal

`set` returns a `StorageError` and changes nothing when storage is disabled
(no `storage_id`), the key is invalid, or a size limit would be exceeded: 64
bytes per key, 1 MiB per value, 16 MiB in total.

A failed write never stops the game. The data stays in memory, the
engine retries the write, and `status()` reports `StorageStatus::Failed` with
a reason until a write succeeds. A game can show a "progress could not be
saved" warning from that status.

To report one save, such as a "Saved" message on a settings screen, keep
what `flush` returns and ask `flush_status(request)` each frame. It reads
`Saving` until a write holding everything set before the request finishes,
then `Saved` or `Failed`; an older failure doesn't count against it, and a
failed request turns `Saved` once a retry succeeds.

[Keep the best time](@/tutorials/finish-the-game.md#keep-the-best-time)
shows a complete game that keeps playing while a save finishes.
It also checks a record before using it and keeps the old bytes
when the record cannot be read as a time.

If the startup read returns an error, the game starts with empty storage
and a `Failed` status. Check that status before treating an empty store
as a new game.

If a backend keeps reporting that the startup load is pending for ten
seconds, desktop, Android, iOS and libretro fail startup. This timeout
does not interrupt a synchronous read by the default file backend.
The browser instead starts with empty storage, reports failure and
keeps changes in memory only, so it cannot overwrite data it never loaded.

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
[Storage](@/reference/storage.md) and [StorageBackend](@/reference/storage-backend.md)
for the full API.

**Next:** [Screen size and scaling](@/concepts/viewport-projection.md) fits the
game to any screen. To save the whole state of a game in progress, see
[Quick-save and rewind](@/advanced/state-snapshots.md).
