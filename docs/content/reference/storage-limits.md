+++
title = "Storage limits"
[extra]
generated_by = "docs-generator"
+++

These limits bound how much saved data the engine accepts and loads at
startup. A browser quota or a full disk can still prevent a write within
the limits. Check `Storage::status` or `Storage::flush_status`. Keys are at most 64 bytes, a value is at most 1 MiB, and all values for one game total at most 16 MiB. `Storage::set` rejects a change that would break a limit and leaves storage unchanged.

Values loaded at startup that break a limit, for example files edited by hand, are skipped and reported through `Storage::status`; they are never deleted.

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

<a id="api-engine-3a-3aMAX-5fSTORAGE-5fKEY-5fLEN"></a>

## API: `engine::MAX_STORAGE_KEY_LEN`

```rust
const MAX_STORAGE_KEY_LEN: usize = 64
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L36)

Available in the checked configurations: libretro, native, wasm.

Longest allowed key, in bytes.



<a id="api-engine-3a-3aMAX-5fSTORAGE-5fVALUE-5fBYTES"></a>

## API: `engine::MAX_STORAGE_VALUE_BYTES`

```rust
const MAX_STORAGE_VALUE_BYTES: usize = _
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L38)

Available in the checked configurations: libretro, native, wasm.

Largest allowed value, in bytes.



<a id="api-engine-3a-3aMAX-5fSTORAGE-5fTOTAL-5fBYTES"></a>

## API: `engine::MAX_STORAGE_TOTAL_BYTES`

```rust
const MAX_STORAGE_TOTAL_BYTES: usize = _
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L40)

Available in the checked configurations: libretro, native, wasm.

Largest total of all values for one game, in bytes.



## Continue

[Storage](@/reference/storage.md) explains how `set` reports these errors.
