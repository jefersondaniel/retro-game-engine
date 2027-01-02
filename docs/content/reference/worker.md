+++
title = "Worker"
[extra]
generated_by = "docs-generator"
+++

A `Worker` owns state between messages. Use one when the next
calculation depends on the last, like the positions below. The game
keeps a handle and draws a copy of the result. The worker has no
`FrameContext`. Load any files in the game and send the data it needs.

## Define A Worker

Add `serde = { version = "1", features = ["derive"] }` under
`[dependencies]` in the game's `Cargo.toml`. Put this block in a module
with `use engine::prelude::*;`. Derive both traits for each custom
message, including types nested inside a vector. Use owned data that
can move between threads (`Send + 'static`).

Register `PhysicsServer` in `Game::workers` and spawn it with the
initial bodies in `Game::new`. Give each worker and job a unique,
stable `NAME`. The browser uses it to find the right code.
`start` runs once. Each `receive` handles one input and can send
zero or more replies.

<!-- BEGIN COMPILED: worker-define -->

```rust
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Body {
    pub position: Vec2,
    pub velocity: Vec2,
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Step {
    pub dt: f32,
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Snapshot {
    pub bodies: Vec<Body>,
}

/// Moves bodies in the background and reports where they are after each step.
pub struct PhysicsServer {
    bodies: Vec<Body>,
}

impl Worker for PhysicsServer {
    const NAME: &'static str = "physics";
    type Start = Vec<Body>;
    type In = Step;
    type Out = Snapshot;

    fn start(bodies: Vec<Body>, _out: &mut Outbox<Snapshot>) -> engine::Result<Self> {
        Ok(Self { bodies })
    }

    fn receive(&mut self, step: Step, out: &mut Outbox<Snapshot>) -> engine::Result<()> {
        if !step.dt.is_finite() || step.dt < 0.0 {
            return Err(std::io::Error::other("invalid step duration").into());
        }
        for body in &mut self.bodies {
            body.position += body.velocity * step.dt;
        }
        out.send(Snapshot {
            bodies: self.bodies.clone(),
        });
        Ok(())
    }
}
```
<!-- END COMPILED: worker-define -->

An error from either method stops the worker. Here a negative step
leaves the handle in `WorkerStatus::Failed` once the host collects
the failure. Check [the failure test](@/advanced/jobs-and-workers.md#test-overload-and-failure)
or [send a valid step](@/reference/worker-handle.md).

<a id="api-engine-3a-3aWorker"></a>

## API: `engine::Worker`

```rust
trait Worker: core::marker::Sized + 'static
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L72)

Available in the checked configurations: libretro, native, wasm.

Background logic with its own state, such as a physics server or a file
processor. Register it in `Game::workers` and start it with
`ctx.workers.spawn::<MyWorker>(start)`.

`start` and `receive` run on the worker, or on the game thread in the
inline fallback. Check `Workers::run_in_background` when this matters.
There is no `FrameContext`. Send the data the worker needs in messages
so the same code works in a browser. Keep each call bounded: hosts
allow only a limited time for worker shutdown.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::Worker::In](#api-engine-3a-3aWorker-3a-3aIn) | <code>type In: engine::WorkerMessage</code> | Messages the game sends to the worker. |
| [engine::Worker::NAME](#api-engine-3a-3aWorker-3a-3aNAME) | <code>const NAME: &amp;'static str</code> | Stable name that identifies this worker in every host, including a Web Worker that starts it from its own copy of the game. Use letters, digits, `.`, `-`, and `_`; names starting with `engine.` are reserved. |
| [engine::Worker::Out](#api-engine-3a-3aWorker-3a-3aOut) | <code>type Out: engine::WorkerMessage</code> | Messages the worker sends back. |
| [engine::Worker::Start](#api-engine-3a-3aWorker-3a-3aStart) | <code>type Start: engine::WorkerMessage</code> | The message that creates the worker. |
| [engine::Worker::receive](#api-engine-3a-3aWorker-3a-3areceive) | <code>fn receive(&amp;mut self, message: &lt;Self as engine::Worker&gt;::In, out: &amp;mut engine::Outbox&lt;&lt;Self as engine::Worker&gt;::Out&gt;) -&gt; anyhow::Result&lt;()&gt;</code> | Handle one message, sending any number of replies. An error or panic stops the worker with `WorkerStatus::Failed`; queued messages are dropped. Spawn it again to restart. |
| [engine::Worker::start](#api-engine-3a-3aWorker-3a-3astart) | <code>fn start(start: &lt;Self as engine::Worker&gt;::Start, out: &amp;mut engine::Outbox&lt;&lt;Self as engine::Worker&gt;::Out&gt;) -&gt; anyhow::Result&lt;Self&gt;</code> | Build the worker. An error stops it with `WorkerStatus::Failed`. |

<a id="api-engine-3a-3aWorker-3a-3aIn"></a>

#### `engine::Worker::In`

```rust
type In: engine::WorkerMessage
```

Messages the game sends to the worker.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L80)

<a id="api-engine-3a-3aWorker-3a-3aNAME"></a>

#### `engine::Worker::NAME`

```rust
const NAME: &'static str
```

Stable name that identifies this worker in every host, including a Web
Worker that starts it from its own copy of the game. Use letters,
digits, `.`, `-`, and `_`; names starting with `engine.` are reserved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L76)

<a id="api-engine-3a-3aWorker-3a-3aOut"></a>

#### `engine::Worker::Out`

```rust
type Out: engine::WorkerMessage
```

Messages the worker sends back.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L82)

<a id="api-engine-3a-3aWorker-3a-3aStart"></a>

#### `engine::Worker::Start`

```rust
type Start: engine::WorkerMessage
```

The message that creates the worker.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L78)

<a id="api-engine-3a-3aWorker-3a-3areceive"></a>

#### `engine::Worker::receive`

```rust
fn receive(&mut self, message: <Self as engine::Worker>::In, out: &mut engine::Outbox<<Self as engine::Worker>::Out>) -> anyhow::Result<()>
```

Handle one message, sending any number of replies. An error or panic
stops the worker with `WorkerStatus::Failed`; queued messages are
dropped. Spawn it again to restart.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L90)

<a id="api-engine-3a-3aWorker-3a-3astart"></a>

#### `engine::Worker::start`

```rust
fn start(start: <Self as engine::Worker>::Start, out: &mut engine::Outbox<<Self as engine::Worker>::Out>) -> anyhow::Result<Self>
```

Build the worker. An error stops it with `WorkerStatus::Failed`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L85)



<a id="api-engine-3a-3aOutbox"></a>

## API: `engine::Outbox`

```rust
struct Outbox<T>
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L96)

Available in the checked configurations: libretro, native, wasm.

Where a worker puts replies. They are forwarded after `start` or
`receive` succeeds. A failed call loses its replies.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::Outbox::send](#api-engine-3a-3aOutbox-3a-3asend) | <code>fn send(&amp;mut self, message: T)</code> | Queue `message` for the game. Messages arrive in the order sent. |

<a id="api-engine-3a-3aOutbox-3a-3asend"></a>

#### `engine::Outbox::send`

```rust
fn send(&mut self, message: T)
```

Implementation bounds:

```rust
impl<T> engine::Outbox<T>
```

Queue `message` for the game. Messages arrive in the order sent.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L108)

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

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl<T: core::fmt::Debug> core::fmt::Debug for engine::Outbox<T>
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

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl<T> core::marker::Send for engine::Outbox<T> where alloc::vec::Vec<T>: core::marker::Send
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl<T> core::marker::Sync for engine::Outbox<T> where alloc::vec::Vec<T>: core::marker::Sync
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl<T> core::marker::Unpin for engine::Outbox<T> where alloc::vec::Vec<T>: core::marker::Unpin
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl<T> core::panic::RefUnwindSafe for engine::Outbox<T> where alloc::vec::Vec<T>: core::panic::RefUnwindSafe
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl<T> core::panic::UnwindSafe for engine::Outbox<T> where alloc::vec::Vec<T>: core::panic::UnwindSafe
```

</details>



<a id="api-engine-3a-3aWorkerMessage"></a>

## API: `engine::WorkerMessage`

```rust
trait WorkerMessage: serde_core::ser::Serialize + serde_core::de::DeserializeOwned + core::marker::Send + 'static
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker.rs#L59)

Available in the checked configurations: libretro, native, wasm.

Data that can cross into or out of a worker. Any `serde` type that is
`Send + 'static` qualifies; derive `Serialize` and `Deserialize`.

Desktop and libretro move values without encoding them; the browser and
the inline executor encode them with `postcard`. Types whose serde form
drops data (for example skipped fields) behave differently there, so keep
messages plain data.



## Continue

[Workers](@/reference/workers.md) registers and starts workers, [WorkerHandle](@/reference/worker-handle.md) sends and reads messages, and [JobPool](@/reference/job-pool.md) runs one-shot work. [Background work](@/concepts/background-work.md) explains how each host runs workers.
