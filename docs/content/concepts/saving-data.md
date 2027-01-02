+++
title = "Save a high score"
weight = 120
+++

A player beats the record and starts another round immediately. Keep
the new score on screen while the host writes it. Show **Saved** only
when the host confirms the request for that score.

Start with a game that already ends a round and displays points.
For a complete game that measures time instead, follow
[Keep the best time](@/tutorials/finish-the-game.md#keep-the-best-time).

## Save Between Sessions

In `Game::config`, set the `storage_id` field of `GameConfig` to
`StorageId::new("org.example.points")`. Choose your own
[stable ID](@/reference/storage-id.md) before shipping. Changing the ID
opens a different store. Leaving it unset disables saving.

## A High Score

Put both blocks in `src/lib.rs` after your engine prelude import.
Each name in `ctx.storage` holds bytes. Here the key `score` holds
a format number followed by four bytes of points, least significant
byte first. Choose a maximum your rules allow.

<!-- BEGIN COMPILED: score-format -->

```rust
const SCORE: &str = "score";
const MAX_SCORE: u32 = 1_000_000;

fn encode(score: u32) -> [u8; 5] {
    let [a, b, c, d] = score.to_le_bytes();
    [2, a, b, c, d]
}

fn decode(bytes: &[u8]) -> Option<u32> {
    let &[2, a, b, c, d] = bytes else {
        return None;
    };
    let score = u32::from_le_bytes([a, b, c, d]);
    (score <= MAX_SCORE).then_some(score)
}

fn starting_score(storage: &Storage) -> Option<u32> {
    match storage.get(SCORE) {
        Some(bytes) => decode(bytes),
        None => Some(0),
    }
}
```
<!-- END COMPILED: score-format -->

At startup, distinguish these cases before writing anything.

| What you find | What this game does |
| --- | --- |
| Successful load, no score | Start at zero and allow saves |
| Valid score | Start with those points |
| Wrong length, unknown format or impossible score | Play from zero and leave the original bytes alone |
| Disabled storage or failed load | Use any readable score, keep new records in this session only |

The host tries to load before `Game::new`. A file read error can leave
the store empty. A [partial load](@/reference/storage-limits.md) can
leave some keys readable. Both report `StorageStatus::Failed`. The
engine can give you that status without logging the read error. Check it
in `new` and keep your decision. A later successful write can clear the
failure without recovering missing entries.

<!-- BEGIN COMPILED: score-state -->

```rust
pub struct HighScore {
    pub best: u32,
    pub message: &'static str,
    writable: bool,
    pending: Option<StorageFlush>,
}

impl HighScore {
    pub fn load(storage: &Storage) -> Self {
        let loaded = starting_score(storage);
        let writable = storage.is_enabled()
            && !matches!(storage.status(), StorageStatus::Failed(_))
            && loaded.is_some();
        Self {
            best: loaded.unwrap_or(0),
            message: if writable { "" } else { "Session only" },
            writable,
            pending: None,
        }
    }

    pub fn finish(&mut self, storage: &mut Storage, score: u32) {
        if score <= self.best || score > MAX_SCORE {
            return;
        }
        self.best = score;
        if !self.writable {
            return;
        }
        match storage.set(SCORE, encode(score)) {
            Ok(()) => {
                self.pending = Some(storage.flush());
                self.message = "Saving...";
            }
            Err(_) => {
                self.pending = None;
                self.message = "Session only";
            }
        }
    }

    pub fn poll(&mut self, storage: &Storage) {
        if let Some(request) = self.pending {
            self.message = match storage.flush_status(request) {
                StorageFlushStatus::Saving => "Saving...",
                StorageFlushStatus::Failed => "Save failed",
                StorageFlushStatus::Saved => {
                    self.pending = None;
                    "Saved"
                }
            };
        }
    }
}
```
<!-- END COMPILED: score-state -->

Add a `HighScore` field to your game. Initialize it with
`HighScore::load(ctx.storage)` in `new`. Call its `finish` method with
`ctx.storage` and the round's points once when the round ends.
Call `poll(ctx.storage)` every frame, including on menus. Update your
label when `best` or `message` changes. Clear an old “Saved” label
when starting a round, keeping pending requests and warnings intact.

## Never Wait On A Disk

`set` changes memory. You can read the new value immediately, even
while the previous value is still on disk. `flush` requests a write
and returns a handle. Here is one possible sequence.

| Event | Best | Message | Request to check |
| --- | ---: | --- | --- |
| Load 80 points | 80 | blank | none |
| Finish with 90 | 90 | Saving… | first |
| Finish with 100 before confirmation | 100 | Saving… | second |
| Only the first write finishes | 100 | Saving… | second |
| Second write fails | 100 | Save failed | keep second |
| Retry succeeds | 100 | Saved | none |

The host can combine changes to the same key. You may never see a
separate write for 90. Tracking the latest request prevents an old
confirmation from promising that 100 is safe.

## Failure Is Visible, Not Fatal

A rejected `set` leaves storage unchanged. The game keeps the points
and drops any older confirmation. A failed background write leaves the
change in memory for retry. Keep polling the same request. Calling
`flush` every frame can defeat the delay between retries.

Save during play. Closing a tab or losing a process can interrupt a
write. Desktop, mobile and libretro try to finish pending writes for
up to five seconds on normal shutdown. A background app may never get
that chance.

If a backend keeps reporting a pending load for ten seconds, desktop,
mobile and libretro stop startup. This timeout cannot interrupt a
synchronous file read. The web host abandons a timed-out backend,
starts with an empty store and reports failure. Changes then stay
in memory only.

## Verify A Restart

Use a fresh test ID. For the [finished tutorial](@/tutorials/finish-the-game.md),
use its best time in place of points.

1. Run `cargo run --features native`. Set a record, wait for **Saved**
   and write down the number. Quit the program completely. Run the
   same command again and compare the record before playing.
2. [Export and serve the web build](@/tutorials/share-your-game.md).
   Set a record there, wait for confirmation and reload the same address
   in the same browser profile. Compare again. Desktop and browser
   have separate stores.
3. If the number disappears, check the ID and desktop user, or the
   browser's scheme, host and port. Check startup status before
   assuming a first run. Restarting a round only tests memory.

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

File stores use `<key>.bin`. On the web, look in the `entries` store.
A browser can evict saved data. A custom
[storage backend](@/reference/storage-backend.md) can change where
values go. `MemoryStorage` loses them when the game closes.

## Saving Whole Structs

Keep fields that must agree in one value. Two separate keys can be
written only partly if a file write fails. See
[Keep old saves working](@/advanced/save-formats.md) for migration
and recovery, or [Quick-save and rewind](@/advanced/state-snapshots.md)
for restoring a moment in play.
