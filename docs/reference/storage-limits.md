+++
title = "Storage limits"
+++

These limits bound how much saved data the engine accepts and loads at
startup. A browser quota or a full disk can still prevent a write within
the limits. Check `Storage::status` or `Storage::flush_status`. Keys are at most 64 bytes, a value is at most 1 MiB, and all values for one game total at most 16 MiB. `Storage::set` rejects a change that would break a limit and leaves storage unchanged.

A startup load can be **partial**. The engine skips entries with invalid keys or values that would exceed a limit. It keeps accepted entries readable and leaves skipped entries on disk or in browser storage. Even one such skipped entry makes the whole store report `StorageStatus::Failed`. The reason gives a count, without naming the keys.

A file read error can instead leave the whole store empty. Check `status()` in `Game::new` even if there was no log message. After either failure, a missing key may still exist outside memory. Avoid replacing it with a default. Fix the cause and restart. A later successful write can clear the warning without reloading anything.

Start a key with an ASCII letter or digit. After that you can also use
`.`, `-` and `_`. Reserved device names such as `nul` are rejected on
every host, even with an extension. The limits apply to accepted
values. The file backend reads a file before checking its size.

## Inspect The Limits

<!-- BEGIN COMPILED: storage-limits -->

```rust
pub fn storage_limits() -> (usize, usize, usize) {
    (
        engine::MAX_STORAGE_KEY_LEN,
        engine::MAX_STORAGE_VALUE_BYTES,
        engine::MAX_STORAGE_TOTAL_BYTES,
    )
}
```
<!-- END COMPILED: storage-limits -->

<!-- API: engine::MAX_STORAGE_KEY_LEN -->

<!-- API: engine::MAX_STORAGE_VALUE_BYTES -->

<!-- API: engine::MAX_STORAGE_TOTAL_BYTES -->

## Continue

[Storage](@/reference/storage.md) explains how `set` reports these errors.
