+++
title = "Workers"
[extra]
generated_by = "docs-generator"
+++

`Workers` starts background workers and is available as `ctx.workers` in every callback. Every worker a game starts must be registered first, in `Game::workers`, through a `WorkerRegistry`. The browser builds each Web Worker from this list in its own copy of the game, so the same registration is checked on every host: spawning an unregistered worker fails on desktop too.

Worker and job names use letters, digits, `.`, `-`, and `_`, start with a letter or digit, and are at most 64 bytes. Names starting with `engine.` are reserved for the engine's own workers. An invalid name, or two different types with one name, fails startup.

## Register And Start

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

## Test Workers

`Workers::inline` runs workers on the calling thread and encodes every message exactly as the browser does, so an ordinary `#[test]` can check a worker and its messages. `pump` delivers replies, as hosts do before each frame.

<!-- BEGIN COMPILED: worker-test -->

```rust
/// Runs a worker on the calling thread, exactly as the browser would encode
/// its messages, so a plain `#[test]` can check it.
pub fn step_once() -> Option<Vec<Body>> {
    let mut registry = WorkerRegistry::new();
    registry.add::<PhysicsServer>();
    let mut workers = Workers::inline(registry);
    let bodies = vec![Body {
        position: Vec2::ZERO,
        velocity: Vec2::X,
    }];
    let mut physics = workers.spawn::<PhysicsServer>(bodies).ok()?;
    physics.send(Step { dt: 1.0 }).ok()?;
    workers.pump(); // Hosts do this before every frame.
    physics.latest().map(|snapshot| snapshot.bodies)
}
```
<!-- END COMPILED: worker-test -->

<a id="api-engine-3a-3aWorkers"></a>

## API: `engine::Workers`

```rust
struct Workers
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/handle.rs#L23)

Available in the checked configurations: libretro, native, wasm.

Starts background workers, available as `ctx.workers`.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::Workers::inline](#api-engine-3a-3aWorkers-3a-3ainline) | <code>fn inline(registry: engine::WorkerRegistry) -&gt; Self</code> | Run workers on the calling thread during `pump`, for tests. Messages are encoded exactly as for a Web Worker. Panics on an invalid registry. |
| [engine::Workers::pool](#api-engine-3a-3aWorkers-3a-3apool) | <code>fn pool&lt;J: engine::Job&gt;(&amp;mut self, size: usize) -&gt; core::result::Result&lt;engine::JobPool&lt;J&gt;, engine::WorkerError&gt;</code> | Start `size` workers for jobs added with `WorkerRegistry::add_job`. A size of zero starts one worker. |
| [engine::Workers::pump](#api-engine-3a-3aWorkers-3a-3apump) | <code>fn pump(&amp;mut self)</code> | Collect worker replies. Hosts call this once before each frame; tests call it to advance `Workers::inline`. |
| [engine::Workers::run_in_background](#api-engine-3a-3aWorkers-3a-3arun-5fin-5fbackground) | <code>fn run_in_background(&amp;self) -&gt; bool</code> | Whether workers run off the game thread: on a thread of their own, or in a Web Worker. `false` when they run inside the frame instead, where a slow `receive` delays it: under `Workers::inline`, and in a browser from the moment a Web Worker could not be created or did not boot. It can turn `false` during a run and never turns back, so a game that depends on background work checks it every frame, and can then drop its handles and tell the player instead of doing that work in its frames. |
| [engine::Workers::running](#api-engine-3a-3aWorkers-3a-3arunning) | <code>fn running(&amp;self) -&gt; usize</code> | Occupied slots in this instance, including failed workers whose handles are still held. |
| [engine::Workers::spawn](#api-engine-3a-3aWorkers-3a-3aspawn) | <code>fn spawn&lt;W: engine::Worker&gt;(&amp;mut self, start: &lt;W as engine::Worker&gt;::Start) -&gt; core::result::Result&lt;engine::WorkerHandle&lt;W&gt;, engine::WorkerError&gt;</code> | Start a worker added in `Game::workers`. It reports `WorkerStatus::Starting` until it runs; messages sent meanwhile wait. |

<a id="api-engine-3a-3aWorkers-3a-3ainline"></a>

#### `engine::Workers::inline`

```rust
fn inline(registry: engine::WorkerRegistry) -> Self
```

Implementation bounds:

```rust
impl engine::Workers
```

Run workers on the calling thread during `pump`, for tests. Messages
are encoded exactly as for a Web Worker. Panics on an invalid registry.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/handle.rs#L60)

<a id="api-engine-3a-3aWorkers-3a-3apool"></a>

#### `engine::Workers::pool`

```rust
fn pool<J: engine::Job>(&mut self, size: usize) -> core::result::Result<engine::JobPool<J>, engine::WorkerError>
```

Implementation bounds:

```rust
impl engine::Workers
```

Start `size` workers for jobs added with `WorkerRegistry::add_job`.
A size of zero starts one worker.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/handle.rs#L80)

<a id="api-engine-3a-3aWorkers-3a-3apump"></a>

#### `engine::Workers::pump`

```rust
fn pump(&mut self)
```

Implementation bounds:

```rust
impl engine::Workers
```

Collect worker replies. Hosts call this once before each frame; tests
call it to advance `Workers::inline`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/handle.rs#L111)

<a id="api-engine-3a-3aWorkers-3a-3arun-5fin-5fbackground"></a>

#### `engine::Workers::run_in_background`

```rust
fn run_in_background(&self) -> bool
```

Implementation bounds:

```rust
impl engine::Workers
```

Whether workers run off the game thread: on a thread of their own, or
in a Web Worker. `false` when they run inside the frame instead, where
a slow `receive` delays it: under `Workers::inline`, and in a browser
from the moment a Web Worker could not be created or did not boot. It
can turn `false` during a run and never turns back, so a game that
depends on background work checks it every frame, and can then drop its
handles and tell the player instead of doing that work in its frames.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/handle.rs#L96)

<a id="api-engine-3a-3aWorkers-3a-3arunning"></a>

#### `engine::Workers::running`

```rust
fn running(&self) -> usize
```

Implementation bounds:

```rust
impl engine::Workers
```

Occupied slots in this instance, including failed workers whose
handles are still held.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/handle.rs#L102)

<a id="api-engine-3a-3aWorkers-3a-3aspawn"></a>

#### `engine::Workers::spawn`

```rust
fn spawn<W: engine::Worker>(&mut self, start: <W as engine::Worker>::Start) -> core::result::Result<engine::WorkerHandle<W>, engine::WorkerError>
```

Implementation bounds:

```rust
impl engine::Workers
```

Start a worker added in `Game::workers`. It reports
`WorkerStatus::Starting` until it runs; messages sent meanwhile wait.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/handle.rs#L70)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::Workers::impl::core::default::Default::default](#api-engine-3a-3aWorkers-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault) | <code>fn default() -&gt; Self</code> | No registered workers; every `spawn` fails with `NotRegistered`. |
| [engine::Workers::impl::core::fmt::Debug::fmt](#api-engine-3a-3aWorkers-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt) | <code>fn fmt(&amp;self, f: &amp;mut core::fmt::Formatter&lt;'_&gt;) -&gt; core::fmt::Result</code> | Implementation of [core::fmt::Debug](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html). |

<a id="api-engine-3a-3aWorkers-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault"></a>

#### `engine::Workers::impl::core::default::Default::default`

```rust
fn default() -> Self
```

Implementation bounds:

```rust
impl core::default::Default for engine::Workers
```

No registered workers; every `spawn` fails with `NotRegistered`.

[Trait documentation: `core::default::Default`](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/handle.rs#L41)

<a id="api-engine-3a-3aWorkers-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt"></a>

#### `engine::Workers::impl::core::fmt::Debug::fmt`

```rust
fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result
```

Implementation bounds:

```rust
impl core::fmt::Debug for engine::Workers
```



[Trait documentation: `core::fmt::Debug`](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/handle.rs#L31)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl !core::marker::Send for engine::Workers
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl !core::marker::Sync for engine::Workers
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl !core::panic::RefUnwindSafe for engine::Workers
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl !core::panic::UnwindSafe for engine::Workers
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::Workers
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::Workers
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::Workers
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



<a id="api-engine-3a-3aWorkerRegistry"></a>

## API: `engine::WorkerRegistry`

```rust
struct WorkerRegistry
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/registry.rs#L32)

Available in the checked configurations: libretro, native, wasm.

The workers a game can start, filled in `Game::workers`.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::WorkerRegistry::add](#api-engine-3a-3aWorkerRegistry-3a-3aadd) | <code>fn add&lt;W: engine::Worker&gt;(&amp;mut self)</code> | Allow `ctx.workers.spawn::&lt;W&gt;()`. Adding the same type twice is fine; two types with one name fail startup. |
| [engine::WorkerRegistry::add_job](#api-engine-3a-3aWorkerRegistry-3a-3aadd-5fjob) | <code>fn add_job&lt;J: engine::Job&gt;(&amp;mut self)</code> | Allow `ctx.workers.pool::&lt;J&gt;(size)`. |
| [engine::WorkerRegistry::new](#api-engine-3a-3aWorkerRegistry-3a-3anew) | <code>fn new() -&gt; Self</code> | An empty registry, for tests that drive workers through `Workers::inline`. |

<a id="api-engine-3a-3aWorkerRegistry-3a-3aadd"></a>

#### `engine::WorkerRegistry::add`

```rust
fn add<W: engine::Worker>(&mut self)
```

Implementation bounds:

```rust
impl engine::WorkerRegistry
```

Allow `ctx.workers.spawn::<W>()`. Adding the same type twice is fine;
two types with one name fail startup.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/registry.rs#L55)

<a id="api-engine-3a-3aWorkerRegistry-3a-3aadd-5fjob"></a>

#### `engine::WorkerRegistry::add_job`

```rust
fn add_job<J: engine::Job>(&mut self)
```

Implementation bounds:

```rust
impl engine::WorkerRegistry
```

Allow `ctx.workers.pool::<J>(size)`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/registry.rs#L67)

<a id="api-engine-3a-3aWorkerRegistry-3a-3anew"></a>

#### `engine::WorkerRegistry::new`

```rust
fn new() -> Self
```

Implementation bounds:

```rust
impl engine::WorkerRegistry
```

An empty registry, for tests that drive workers through
`Workers::inline`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/registry.rs#L49)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::WorkerRegistry::impl::core::fmt::Debug::fmt](#api-engine-3a-3aWorkerRegistry-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt) | <code>fn fmt(&amp;self, f: &amp;mut core::fmt::Formatter&lt;'_&gt;) -&gt; core::fmt::Result</code> | Implementation of [core::fmt::Debug](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html). |

<a id="api-engine-3a-3aWorkerRegistry-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt"></a>

#### `engine::WorkerRegistry::impl::core::fmt::Debug::fmt`

```rust
fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result
```

Implementation bounds:

```rust
impl core::fmt::Debug for engine::WorkerRegistry
```



[Trait documentation: `core::fmt::Debug`](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/registry.rs#L39)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::WorkerRegistry
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::WorkerRegistry
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::WorkerRegistry
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::WorkerRegistry
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::WorkerRegistry
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::WorkerRegistry
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::WorkerRegistry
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



## Continue

[Worker](@/reference/worker.md) defines a worker, [JobPool](@/reference/job-pool.md) runs one-shot jobs, and [Worker limits](@/reference/worker-limits.md) lists how many can run.
