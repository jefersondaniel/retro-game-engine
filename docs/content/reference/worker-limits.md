+++
title = "Worker limits"
[extra]
generated_by = "docs-generator"
+++

A game can run at most 8 workers at once, counting every member of every job pool. Each Web Worker holds its own copy of the game's memory, so the limit keeps browser memory predictable. The engine's own workers, such as the browser's image decoders, do not count. Each worker accepts at most 64 messages waiting to be handled; `WorkerHandle::send` and `JobPool::submit` fail beyond that instead of queueing without bound.

## Inspect The Limits

<!-- BEGIN COMPILED: worker-limits -->

```rust
pub fn worker_limits() -> (usize, usize) {
    (MAX_WORKERS, WORKER_MAILBOX_CAPACITY)
}
```
<!-- END COMPILED: worker-limits -->

<a id="api-engine-3a-3aMAX-5fWORKERS"></a>

## API: `engine::MAX_WORKERS`

```rust
const MAX_WORKERS: usize = 8
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L47)

Available in the checked configurations: libretro, native, wasm.

Most workers one game can run at once, counting every member of every
`JobPool` and the engine's own workers. Each Web Worker holds its own copy
of the game's memory, so the limit keeps browser memory predictable.



<a id="api-engine-3a-3aWORKER-5fMAILBOX-5fCAPACITY"></a>

## API: `engine::WORKER_MAILBOX_CAPACITY`

```rust
const WORKER_MAILBOX_CAPACITY: usize = 64
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L51)

Available in the checked configurations: libretro, native, wasm.

Most messages that can wait for one worker. `WorkerHandle::send` fails
with `WorkerError::MailboxFull` beyond this instead of queueing forever.



## Continue

[Workers](@/reference/workers.md) reports `TooManyWorkers` when the limit is reached; dropping a handle or pool frees its workers.
