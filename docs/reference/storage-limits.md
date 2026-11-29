+++
title = "Storage limits"
+++

Saved data is bounded so every backend can hold it, including browser storage with small quotas, and so the startup load stays fast. Keys are at most 64 bytes, a value is at most 1 MiB, and all values for one game total at most 16 MiB. `Storage::set` rejects a change that would break a limit and leaves storage unchanged.

Values loaded at startup that break a limit, for example files edited by hand, are skipped and reported through `Storage::status`; they are never deleted.

## Inspect The Limits

<!-- BEGIN COMPILED: storage-limits -->

```rust
pub fn storage_limits() -> (usize, usize, usize) {
    (
        MAX_STORAGE_KEY_LEN,
        MAX_STORAGE_VALUE_BYTES,
        MAX_STORAGE_TOTAL_BYTES,
    )
}
```
<!-- END COMPILED: storage-limits -->

<!-- API: engine::MAX_STORAGE_KEY_LEN -->

<!-- API: engine::MAX_STORAGE_VALUE_BYTES -->

<!-- API: engine::MAX_STORAGE_TOTAL_BYTES -->

## Continue

[Storage](@/reference/storage.md) explains how `set` reports these errors.
