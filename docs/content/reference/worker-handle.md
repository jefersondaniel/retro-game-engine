+++
title = "WorkerHandle"
[extra]
generated_by = "docs-generator"
+++

`WorkerHandle<W>` is the game's end of one worker, returned by
`ctx.workers.spawn`. `send` queues a message. Hosts collect replies
before each frame. `next_message` takes the oldest unread reply.
`messages` takes replies as you iterate. `latest` takes the newest
and discards the rest. Dropping the handle disconnects it. A thread can
still finish queued messages, while a browser worker can stop immediately.

A worker answers in a later frame than the one that sent the message. A common pattern keeps one message in flight, so the worker computes the next result while the game draws the previous one.

## Send And Read

The example uses `PhysicsServer`, `Body` and `Step` from
[Worker](@/reference/worker.md#define-a-worker).

<!-- BEGIN COMPILED: worker-use -->

```rust
pub struct PhysicsGame {
    physics: WorkerHandle<PhysicsServer>,
    pub bodies: Vec<Body>,
}

impl Game for PhysicsGame {
    fn workers(registry: &mut WorkerRegistry) {
        registry.add::<PhysicsServer>();
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        let bodies = vec![Body {
            position: vec2(0.0, 0.0),
            velocity: vec2(30.0, 10.0),
        }];
        let physics = ctx.workers.spawn::<PhysicsServer>(bodies.clone())?;
        Ok(Self { physics, bodies })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        // Show the newest finished step; older ones are skipped.
        if let Some(snapshot) = self.physics.latest() {
            self.bodies = snapshot.bodies;
        }
        // Keep one step in flight: the worker computes while this frame draws.
        if self.physics.pending() == 0 {
            self.physics.send(Step {
                dt: ctx.dt.as_secs_f32(),
            })?;
        }
        Ok(())
    }
}
```
<!-- END COMPILED: worker-use -->

`send` fails without queuing the message if the worker has failed, the
[mailbox](@/reference/worker-limits.md) is full, or encoding fails.
`can_send` checks the worker and mailbox. It cannot check whether a
message you have yet to build will encode.

## Report Failures

A worker error or caught panic stops the worker with
`WorkerStatus::Failed`. Replies from earlier successful calls remain
readable. Replies added during the failed call are lost, as are queued
requests. Drop the handle and spawn a new worker to restart it.

<!-- BEGIN COMPILED: worker-status -->

```rust
pub fn physics_problem(physics: &WorkerHandle<PhysicsServer>) -> Option<String> {
    match physics.status() {
        WorkerStatus::Starting | WorkerStatus::Running => None,
        // The worker stopped; spawn a new one to restart it.
        WorkerStatus::Failed(reason) => Some(reason),
    }
}
```
<!-- END COMPILED: worker-status -->

<a id="api-engine-3a-3aWorkerHandle"></a>

## API: `engine::WorkerHandle`

```rust
struct WorkerHandle<W: engine::Worker>
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/handle.rs#L215)

Available in the checked configurations: libretro, native, wasm.

The game's connection to a worker. Dropping the handle releases its
slot. A thread may still process queued messages. A Web Worker can
stop immediately.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::WorkerHandle::can_send](#api-engine-3a-3aWorkerHandle-3a-3acan-5fsend) | <code>fn can_send(&amp;self) -&gt; bool</code> | Whether the worker has room and has not failed. `send` can still fail to encode the message. |
| [engine::WorkerHandle::latest](#api-engine-3a-3aWorkerHandle-3a-3alatest) | <code>fn latest(&amp;mut self) -&gt; core::option::Option&lt;&lt;W as engine::Worker&gt;::Out&gt;</code> | The newest unread message, discarding older ones; useful when only the latest result matters, such as a physics snapshot. |
| [engine::WorkerHandle::messages](#api-engine-3a-3aWorkerHandle-3a-3amessages) | <code>fn messages(&amp;mut self) -&gt; impl core::iter::Iterator&lt;Item = &lt;W as engine::Worker&gt;::Out&gt; + '_</code> | Take unread replies, oldest first. Each iteration removes one reply. Dropping the iterator leaves the rest unread. Hosts collect new replies before the next frame. |
| [engine::WorkerHandle::next_message](#api-engine-3a-3aWorkerHandle-3a-3anext-5fmessage) | <code>fn next_message(&amp;mut self) -&gt; core::option::Option&lt;&lt;W as engine::Worker&gt;::Out&gt;</code> | The oldest unread message from the worker. |
| [engine::WorkerHandle::pending](#api-engine-3a-3aWorkerHandle-3a-3apending) | <code>fn pending(&amp;self) -&gt; usize</code> | Messages sent whose completion has not yet been collected. Worker failure clears this count. |
| [engine::WorkerHandle::send](#api-engine-3a-3aWorkerHandle-3a-3asend) | <code>fn send(&amp;mut self, message: &lt;W as engine::Worker&gt;::In) -&gt; core::result::Result&lt;(), engine::WorkerError&gt;</code> | Queue `message`. Nothing is queued if the worker failed, the mailbox is full, or encoding fails. |
| [engine::WorkerHandle::status](#api-engine-3a-3aWorkerHandle-3a-3astatus) | <code>fn status(&amp;self) -&gt; engine::WorkerStatus</code> | Whether the worker is starting, running, or failed. |

<a id="api-engine-3a-3aWorkerHandle-3a-3acan-5fsend"></a>

#### `engine::WorkerHandle::can_send`

```rust
fn can_send(&self) -> bool
```

Implementation bounds:

```rust
impl<W: engine::Worker> engine::WorkerHandle<W>
```

Whether the worker has room and has not failed. `send` can still
fail to encode the message.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/handle.rs#L255)

<a id="api-engine-3a-3aWorkerHandle-3a-3alatest"></a>

#### `engine::WorkerHandle::latest`

```rust
fn latest(&mut self) -> core::option::Option<<W as engine::Worker>::Out>
```

Implementation bounds:

```rust
impl<W: engine::Worker> engine::WorkerHandle<W>
```

The newest unread message, discarding older ones; useful when only the
latest result matters, such as a physics snapshot.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/handle.rs#L276)

<a id="api-engine-3a-3aWorkerHandle-3a-3amessages"></a>

#### `engine::WorkerHandle::messages`

```rust
fn messages(&mut self) -> impl core::iter::Iterator<Item = <W as engine::Worker>::Out> + '_
```

Implementation bounds:

```rust
impl<W: engine::Worker> engine::WorkerHandle<W>
```

Take unread replies, oldest first. Each iteration removes one
reply. Dropping the iterator leaves the rest unread. Hosts collect
new replies before the next frame.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/handle.rs#L270)

<a id="api-engine-3a-3aWorkerHandle-3a-3anext-5fmessage"></a>

#### `engine::WorkerHandle::next_message`

```rust
fn next_message(&mut self) -> core::option::Option<<W as engine::Worker>::Out>
```

Implementation bounds:

```rust
impl<W: engine::Worker> engine::WorkerHandle<W>
```

The oldest unread message from the worker.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/handle.rs#L261)

<a id="api-engine-3a-3aWorkerHandle-3a-3apending"></a>

#### `engine::WorkerHandle::pending`

```rust
fn pending(&self) -> usize
```

Implementation bounds:

```rust
impl<W: engine::Worker> engine::WorkerHandle<W>
```

Messages sent whose completion has not yet been collected.
Worker failure clears this count.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/handle.rs#L290)

<a id="api-engine-3a-3aWorkerHandle-3a-3asend"></a>

#### `engine::WorkerHandle::send`

```rust
fn send(&mut self, message: <W as engine::Worker>::In) -> core::result::Result<(), engine::WorkerError>
```

Implementation bounds:

```rust
impl<W: engine::Worker> engine::WorkerHandle<W>
```

Queue `message`. Nothing is queued if the worker failed, the
mailbox is full, or encoding fails.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/handle.rs#L234)

<a id="api-engine-3a-3aWorkerHandle-3a-3astatus"></a>

#### `engine::WorkerHandle::status`

```rust
fn status(&self) -> engine::WorkerStatus
```

Implementation bounds:

```rust
impl<W: engine::Worker> engine::WorkerHandle<W>
```

Whether the worker is starting, running, or failed.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/handle.rs#L284)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::WorkerHandle::impl::core::fmt::Debug::fmt](#api-engine-3a-3aWorkerHandle-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt) | <code>fn fmt(&amp;self, f: &amp;mut core::fmt::Formatter&lt;'_&gt;) -&gt; core::fmt::Result</code> | Implementation of [core::fmt::Debug](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html). |

<a id="api-engine-3a-3aWorkerHandle-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt"></a>

#### `engine::WorkerHandle::impl::core::fmt::Debug::fmt`

```rust
fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result
```

Implementation bounds:

```rust
impl<W: engine::Worker> core::fmt::Debug for engine::WorkerHandle<W>
```



[Trait documentation: `core::fmt::Debug`](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/handle.rs#L221)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for T where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for T where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for T where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for T where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for T where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for T where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for T
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl<W: engine::Worker> core::fmt::Debug for engine::WorkerHandle<W>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl<W> !core::marker::Send for engine::WorkerHandle<W>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl<W> !core::marker::Sync for engine::WorkerHandle<W>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl<W> !core::panic::RefUnwindSafe for engine::WorkerHandle<W>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl<W> !core::panic::UnwindSafe for engine::WorkerHandle<W>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl<W> core::marker::Unpin for engine::WorkerHandle<W> where core::marker::PhantomData<fn() -> W>: core::marker::Unpin
```

</details>



<a id="api-engine-3a-3aWorkerStatus"></a>

## API: `engine::WorkerStatus`

```rust
enum WorkerStatus
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L119)

Available in the checked configurations: libretro, native, wasm.

Whether a worker can take messages.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::WorkerStatus::Failed](#api-engine-3a-3aWorkerStatus-3a-3aFailed) | <code>Failed(alloc::string::String)</code> | The worker stopped after an error or panic, or could not start. Messages already received can still be read. |
| [engine::WorkerStatus::Failed::field::0](#api-engine-3a-3aWorkerStatus-3a-3aFailed-3a-3afield-3a-3a0) | <code>0: alloc::string::String</code> | The error or panic message that stopped the worker, suitable for logs; show players a game-specific message instead. |
| [engine::WorkerStatus::Running](#api-engine-3a-3aWorkerStatus-3a-3aRunning) | <code>Running</code> | The worker is running and handling messages. |
| [engine::WorkerStatus::Starting](#api-engine-3a-3aWorkerStatus-3a-3aStarting) | <code>Starting</code> | The worker is being created; messages sent now wait for it. |

<a id="api-engine-3a-3aWorkerStatus-3a-3aFailed"></a>

#### `engine::WorkerStatus::Failed`

```rust
Failed(alloc::string::String)
```

The worker stopped after an error or panic, or could not start.
Messages already received can still be read.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L126)

<a id="api-engine-3a-3aWorkerStatus-3a-3aFailed-3a-3afield-3a-3a0"></a>

#### `engine::WorkerStatus::Failed::field::0`

```rust
0: alloc::string::String
```

The error or panic message that stopped the worker, suitable for logs; show players a game-specific message instead.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L126)

<a id="api-engine-3a-3aWorkerStatus-3a-3aRunning"></a>

#### `engine::WorkerStatus::Running`

```rust
Running
```

The worker is running and handling messages.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L123)

<a id="api-engine-3a-3aWorkerStatus-3a-3aStarting"></a>

#### `engine::WorkerStatus::Starting`

```rust
Starting
```

The worker is being created; messages sent now wait for it.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L121)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::WorkerStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::WorkerStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::WorkerStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::WorkerStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::WorkerStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::WorkerStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::WorkerStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::WorkerStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::WorkerStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for T where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for T where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for T where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for T where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for T where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for T where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for T where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for T
```

</details>



<a id="api-engine-3a-3aWorkerError"></a>

## API: `engine::WorkerError`

```rust
enum WorkerError
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L131)

Available in the checked configurations: libretro, native, wasm.

Why a worker call was rejected. Rejected calls change nothing.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::WorkerError::Encode](#api-engine-3a-3aWorkerError-3a-3aEncode) | <code>Encode { name: &amp;'static str, reason: alloc::string::String }</code> | A message could not be encoded for the worker. |
| [engine::WorkerError::Encode::field::name](#api-engine-3a-3aWorkerError-3a-3aEncode-3a-3afield-3a-3aname) | <code>name: &amp;'static str</code> | The worker the message was for. |
| [engine::WorkerError::Encode::field::reason](#api-engine-3a-3aWorkerError-3a-3aEncode-3a-3afield-3a-3areason) | <code>reason: alloc::string::String</code> | The encoder error, for example a type whose serde form cannot be encoded. |
| [engine::WorkerError::Failed](#api-engine-3a-3aWorkerError-3a-3aFailed) | <code>Failed { name: &amp;'static str, reason: alloc::string::String }</code> | The worker stopped; spawn it again to restart. |
| [engine::WorkerError::Failed::field::name](#api-engine-3a-3aWorkerError-3a-3aFailed-3a-3afield-3a-3aname) | <code>name: &amp;'static str</code> | The worker that stopped. |
| [engine::WorkerError::Failed::field::reason](#api-engine-3a-3aWorkerError-3a-3aFailed-3a-3afield-3a-3areason) | <code>reason: alloc::string::String</code> | Why it stopped: the error or panic message from `start` or `receive`. |
| [engine::WorkerError::InvalidRegistration](#api-engine-3a-3aWorkerError-3a-3aInvalidRegistration) | <code>InvalidRegistration(alloc::string::String)</code> | `Game::workers` added an invalid or conflicting name; startup fails. |
| [engine::WorkerError::InvalidRegistration::field::0](#api-engine-3a-3aWorkerError-3a-3aInvalidRegistration-3a-3afield-3a-3a0) | <code>0: alloc::string::String</code> | What was wrong with the registration, for example the conflicting name. |
| [engine::WorkerError::MailboxFull](#api-engine-3a-3aWorkerError-3a-3aMailboxFull) | <code>MailboxFull { name: &amp;'static str }</code> | `WORKER_MAILBOX_CAPACITY` messages are already waiting. |
| [engine::WorkerError::MailboxFull::field::name](#api-engine-3a-3aWorkerError-3a-3aMailboxFull-3a-3afield-3a-3aname) | <code>name: &amp;'static str</code> | The worker whose mailbox is full. |
| [engine::WorkerError::NotRegistered](#api-engine-3a-3aWorkerError-3a-3aNotRegistered) | <code>NotRegistered { name: &amp;'static str }</code> | The worker type was not added in `Game::workers`. |
| [engine::WorkerError::NotRegistered::field::name](#api-engine-3a-3aWorkerError-3a-3aNotRegistered-3a-3afield-3a-3aname) | <code>name: &amp;'static str</code> | The `Worker::NAME` or `Job::NAME` that was not added in `Game::workers`. |
| [engine::WorkerError::SpawnFailed](#api-engine-3a-3aWorkerError-3a-3aSpawnFailed) | <code>SpawnFailed { name: &amp;'static str, reason: alloc::string::String }</code> | The host could not create the worker. |
| [engine::WorkerError::SpawnFailed::field::name](#api-engine-3a-3aWorkerError-3a-3aSpawnFailed-3a-3afield-3a-3aname) | <code>name: &amp;'static str</code> | The worker that could not be created. |
| [engine::WorkerError::SpawnFailed::field::reason](#api-engine-3a-3aWorkerError-3a-3aSpawnFailed-3a-3afield-3a-3areason) | <code>reason: alloc::string::String</code> | The host error, for example a thread that could not be spawned. |
| [engine::WorkerError::TooManyWorkers](#api-engine-3a-3aWorkerError-3a-3aTooManyWorkers) | <code>TooManyWorkers</code> | Starting more workers would exceed `MAX_WORKERS`. |

<a id="api-engine-3a-3aWorkerError-3a-3aEncode"></a>

#### `engine::WorkerError::Encode`

```rust
Encode { name: &'static str, reason: alloc::string::String }
```

A message could not be encoded for the worker.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L151)

<a id="api-engine-3a-3aWorkerError-3a-3aEncode-3a-3afield-3a-3aname"></a>

#### `engine::WorkerError::Encode::field::name`

```rust
name: &'static str
```

The worker the message was for.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L151)

<a id="api-engine-3a-3aWorkerError-3a-3aEncode-3a-3afield-3a-3areason"></a>

#### `engine::WorkerError::Encode::field::reason`

```rust
reason: alloc::string::String
```

The encoder error, for example a type whose serde form cannot be encoded.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L151)

<a id="api-engine-3a-3aWorkerError-3a-3aFailed"></a>

#### `engine::WorkerError::Failed`

```rust
Failed { name: &'static str, reason: alloc::string::String }
```

The worker stopped; spawn it again to restart.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L148)

<a id="api-engine-3a-3aWorkerError-3a-3aFailed-3a-3afield-3a-3aname"></a>

#### `engine::WorkerError::Failed::field::name`

```rust
name: &'static str
```

The worker that stopped.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L148)

<a id="api-engine-3a-3aWorkerError-3a-3aFailed-3a-3afield-3a-3areason"></a>

#### `engine::WorkerError::Failed::field::reason`

```rust
reason: alloc::string::String
```

Why it stopped: the error or panic message from `start` or `receive`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L148)

<a id="api-engine-3a-3aWorkerError-3a-3aInvalidRegistration"></a>

#### `engine::WorkerError::InvalidRegistration`

```rust
InvalidRegistration(alloc::string::String)
```

`Game::workers` added an invalid or conflicting name; startup fails.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L137)

<a id="api-engine-3a-3aWorkerError-3a-3aInvalidRegistration-3a-3afield-3a-3a0"></a>

#### `engine::WorkerError::InvalidRegistration::field::0`

```rust
0: alloc::string::String
```

What was wrong with the registration, for example the conflicting name.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L137)

<a id="api-engine-3a-3aWorkerError-3a-3aMailboxFull"></a>

#### `engine::WorkerError::MailboxFull`

```rust
MailboxFull { name: &'static str }
```

`WORKER_MAILBOX_CAPACITY` messages are already waiting.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L145)

<a id="api-engine-3a-3aWorkerError-3a-3aMailboxFull-3a-3afield-3a-3aname"></a>

#### `engine::WorkerError::MailboxFull::field::name`

```rust
name: &'static str
```

The worker whose mailbox is full.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L145)

<a id="api-engine-3a-3aWorkerError-3a-3aNotRegistered"></a>

#### `engine::WorkerError::NotRegistered`

```rust
NotRegistered { name: &'static str }
```

The worker type was not added in `Game::workers`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L134)

<a id="api-engine-3a-3aWorkerError-3a-3aNotRegistered-3a-3afield-3a-3aname"></a>

#### `engine::WorkerError::NotRegistered::field::name`

```rust
name: &'static str
```

The `Worker::NAME` or `Job::NAME` that was not added in `Game::workers`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L134)

<a id="api-engine-3a-3aWorkerError-3a-3aSpawnFailed"></a>

#### `engine::WorkerError::SpawnFailed`

```rust
SpawnFailed { name: &'static str, reason: alloc::string::String }
```

The host could not create the worker.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L154)

<a id="api-engine-3a-3aWorkerError-3a-3aSpawnFailed-3a-3afield-3a-3aname"></a>

#### `engine::WorkerError::SpawnFailed::field::name`

```rust
name: &'static str
```

The worker that could not be created.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L154)

<a id="api-engine-3a-3aWorkerError-3a-3aSpawnFailed-3a-3afield-3a-3areason"></a>

#### `engine::WorkerError::SpawnFailed::field::reason`

```rust
reason: alloc::string::String
```

The host error, for example a thread that could not be spawned.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L154)

<a id="api-engine-3a-3aWorkerError-3a-3aTooManyWorkers"></a>

#### `engine::WorkerError::TooManyWorkers`

```rust
TooManyWorkers
```

Starting more workers would exceed `MAX_WORKERS`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L140)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::WorkerError
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::WorkerError
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::WorkerError
```

[Trait documentation](https://doc.rust-lang.org/stable/core/error/trait.Error.html)

```rust
impl core::error::Error for engine::WorkerError
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::WorkerError
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Display.html)

```rust
impl core::fmt::Display for engine::WorkerError
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::WorkerError
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::WorkerError
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::WorkerError
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::WorkerError
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::WorkerError
```

```rust
impl<'a, T> thiserror::aserror::AsDynError<'a> for T where T: core::error::Error + 'a
```

```rust
impl<E> anyhow::kind::TraitKind for E where E: core::convert::Into<anyhow::Error>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for T where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for T where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for T where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for T where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/string/trait.ToString.html)

```rust
impl<T> alloc::string::ToString for T where T: core::fmt::Display + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for T where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for T where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for T where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for T
```

```rust
impl<T> thiserror::provide::ThiserrorProvide for T where T: core::error::Error + ?core::marker::Sized
```

</details>



## Continue

[Worker](@/reference/worker.md) defines the worker itself, and [Workers](@/reference/workers.md) starts it.
