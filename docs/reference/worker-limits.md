+++
title = "Worker limits"
+++

A game can run at most 8 workers at once, counting every member of every job pool. Each Web Worker holds its own copy of the game's memory, so the limit keeps browser memory predictable. The engine's own workers, such as the browser's image decoders, do not count. Each worker accepts at most 64 messages whose completion has not yet been collected by `Workers::pump`. A failed handle still occupies a worker slot until dropped. `WorkerHandle::send` and `JobPool::submit` fail when the mailbox is full instead of queueing without bound.

## Inspect The Limits

<!-- BEGIN COMPILED: worker-limits -->

```rust
pub fn worker_limits() -> (usize, usize) {
    (engine::MAX_WORKERS, engine::WORKER_MAILBOX_CAPACITY)
}
```
<!-- END COMPILED: worker-limits -->

<!-- API: engine::MAX_WORKERS -->

<!-- API: engine::WORKER_MAILBOX_CAPACITY -->

## Continue

[Workers](@/reference/workers.md) reports `TooManyWorkers` when the limit is reached; dropping a handle or pool frees its workers.
