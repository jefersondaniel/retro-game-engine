+++
title = "StorageId"
+++

`StorageId` keeps one game's saved data apart from every other game's on the same machine or browser origin. Set it once in `GameConfig::storage_id` and never change it: a new id starts with empty storage. A reverse-domain name such as `com.example.space-dodge` avoids collisions.

The id uses 1–128 letters, digits, `.`, `-`, and `_`, starts with a letter or digit, and is not a reserved device name such as `con`. These rules let file backends use it as a directory name on every operating system. An invalid id fails startup with `StorageError::InvalidId`; the default, `StorageId::unset()`, disables storage.

## Name Your Saved Data

`StorageId::new` is a `const fn`, so the id can be a constant shared by the configuration and tools.

<!-- BEGIN COMPILED: storage-id -->

```rust
pub const STORAGE_ID: StorageId = StorageId::new("com.example.space-dodge");
```
<!-- END COMPILED: storage-id -->

<!-- API: engine::StorageId -->

## Continue

[Storage](@/reference/storage.md) reads and writes the data. [GameConfig](@/reference/game-config.md) holds the id.
