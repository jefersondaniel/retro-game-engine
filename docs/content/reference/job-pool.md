+++
title = "JobPool"
[extra]
generated_by = "docs-generator"
+++

A `JobPool` runs independent calls to the same `Job`. Use it when
each input has one answer and the next call needs no state from the
last one. A pool sends each job to the least busy available worker.
Keep the returned `JobId` to match replies across frames. Different
workers can finish in either order.

## Define A Job

In your game's `Cargo.toml`, add
`serde = { version = "1", features = ["derive"] }` under `[dependencies]`.
Put both blocks in a module with `use engine::prelude::*;`. This job
measures a text map with one ASCII character per tile. Invalid UTF-8
fails just that job.

<!-- BEGIN COMPILED: job-define -->

```rust
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct LevelSummary {
    pub width: usize,
    pub height: usize,
}

/// Measures rows in bytes. Use one ASCII character per tile.
pub struct MeasureLevel;

impl Job for MeasureLevel {
    const NAME: &'static str = "measure-level";
    type Input = Vec<u8>;
    type Output = LevelSummary;

    fn run(file: Vec<u8>) -> engine::Result<LevelSummary> {
        let text = std::str::from_utf8(&file)?;
        let width = text.lines().map(str::len).max().unwrap_or(0);
        Ok(LevelSummary {
            width,
            height: text.lines().count(),
        })
    }
}
```
<!-- END COMPILED: job-define -->

## Submit And Collect

Call `registry.add_job::<MeasureLevel>()` in `Game::workers`. In
`Game::new`, keep `ctx.workers.pool::<MeasureLevel>(2)?` and
`Preview::default()` on the game. Collect each frame and select on
changes. If `select` returns `Ok(false)`, retry the newest selection
later. This sample caps pending jobs at two.

<!-- BEGIN COMPILED: job-use -->

```rust
#[derive(Default)]
pub struct Preview {
    wanted: Option<JobId>,
    pub shown: Option<Result<LevelSummary, String>>,
}

impl Preview {
    pub fn select(
        &mut self,
        pool: &mut JobPool<MeasureLevel>,
        file: Vec<u8>,
    ) -> Result<bool, WorkerError> {
        self.wanted = None;
        self.shown = None;
        if pool.pending() >= 2 {
            return Ok(false);
        }
        self.wanted = Some(pool.submit(file)?);
        Ok(true)
    }

    pub fn collect(&mut self, pool: &mut JobPool<MeasureLevel>) {
        for (id, result) in pool.finished() {
            if self.wanted == Some(id) {
                self.shown = Some(result);
                self.wanted = None;
            }
        }
    }
}
```
<!-- END COMPILED: job-use -->

A failed pool member leaves its unanswered jobs with errors.
Drain `finished()` to see them. Other members keep working.
`size()` includes failed members. If all fail, `submit` returns
`WorkerError::Failed`. Drop the pool before replacing it and forget
its IDs. [Run the preview test](@/advanced/jobs-and-workers.md#test-overload-and-failure).

<a id="api-engine-3a-3aJob"></a>

## API: `engine::Job`

```rust
trait Job: 'static
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/pool.rs#L16)

Available in the checked configurations: libretro, native, wasm.

Stateless background work: one input, one output. Register it with
`WorkerRegistry::add_job` and run it through `ctx.workers.pool::<J>(n)`.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::Job::Input](#api-engine-3a-3aJob-3a-3aInput) | <code>type Input: engine::WorkerMessage</code> | What the game submits. |
| [engine::Job::NAME](#api-engine-3a-3aJob-3a-3aNAME) | <code>const NAME: &amp;'static str</code> | Stable name, with the same rules as `Worker::NAME`. |
| [engine::Job::Output](#api-engine-3a-3aJob-3a-3aOutput) | <code>type Output: engine::WorkerMessage</code> | What the job produces. |
| [engine::Job::run](#api-engine-3a-3aJob-3a-3arun) | <code>fn run(input: &lt;Self as engine::Job&gt;::Input) -&gt; anyhow::Result&lt;&lt;Self as engine::Job&gt;::Output&gt;</code> | Do the work. Runs on a worker, never on the game thread (except in the inline fallback). An error becomes this job's result. |

<a id="api-engine-3a-3aJob-3a-3aInput"></a>

#### `engine::Job::Input`

```rust
type Input: engine::WorkerMessage
```

What the game submits.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/pool.rs#L20)

<a id="api-engine-3a-3aJob-3a-3aNAME"></a>

#### `engine::Job::NAME`

```rust
const NAME: &'static str
```

Stable name, with the same rules as `Worker::NAME`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/pool.rs#L18)

<a id="api-engine-3a-3aJob-3a-3aOutput"></a>

#### `engine::Job::Output`

```rust
type Output: engine::WorkerMessage
```

What the job produces.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/pool.rs#L22)

<a id="api-engine-3a-3aJob-3a-3arun"></a>

#### `engine::Job::run`

```rust
fn run(input: <Self as engine::Job>::Input) -> anyhow::Result<<Self as engine::Job>::Output>
```

Do the work. Runs on a worker, never on the game thread (except in
the inline fallback). An error becomes this job's result.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/pool.rs#L26)



<a id="api-engine-3a-3aJobPool"></a>

## API: `engine::JobPool`

```rust
struct JobPool<J: engine::Job>
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/pool.rs#L57)

Available in the checked configurations: libretro, native, wasm.

Workers running one kind of `Job`. Dropping the pool releases their
handles. Work already sent to a thread may still finish.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::JobPool::can_submit](#api-engine-3a-3aJobPool-3a-3acan-5fsubmit) | <code>fn can_submit(&amp;self) -&gt; bool</code> | Whether a worker has room and has not failed. Encoding the job can still fail. |
| [engine::JobPool::finished](#api-engine-3a-3aJobPool-3a-3afinished) | <code>fn finished(&amp;mut self) -&gt; impl core::iter::Iterator&lt;Item = (engine::JobId, core::result::Result&lt;&lt;J as engine::Job&gt;::Output, alloc::string::String&gt;)&gt; + '_</code> | Take unread job results as you iterate. Hosts collect new results between frames. Results from different workers can arrive in any order. |
| [engine::JobPool::next_finished](#api-engine-3a-3aJobPool-3a-3anext-5ffinished) | <code>fn next_finished(&amp;mut self) -&gt; core::option::Option&lt;(engine::JobId, core::result::Result&lt;&lt;J as engine::Job&gt;::Output, alloc::string::String&gt;)&gt;</code> | The next finished job, in no particular order across workers. |
| [engine::JobPool::pending](#api-engine-3a-3aJobPool-3a-3apending) | <code>fn pending(&amp;self) -&gt; usize</code> | Jobs submitted and not yet taken through `finished` or `next_finished`. |
| [engine::JobPool::size](#api-engine-3a-3aJobPool-3a-3asize) | <code>fn size(&amp;self) -&gt; usize</code> | Number of workers in the pool, including failed ones. |
| [engine::JobPool::submit](#api-engine-3a-3aJobPool-3a-3asubmit) | <code>fn submit(&amp;mut self, input: &lt;J as engine::Job&gt;::Input) -&gt; core::result::Result&lt;engine::JobId, engine::WorkerError&gt;</code> | Queue `input` on the least busy worker. Fails when every worker is full or has failed; nothing is queued then. |

<a id="api-engine-3a-3aJobPool-3a-3acan-5fsubmit"></a>

#### `engine::JobPool::can_submit`

```rust
fn can_submit(&self) -> bool
```

Implementation bounds:

```rust
impl<J: engine::Job> engine::JobPool<J>
```

Whether a worker has room and has not failed. Encoding the job
can still fail.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/pool.rs#L105)

<a id="api-engine-3a-3aJobPool-3a-3afinished"></a>

#### `engine::JobPool::finished`

```rust
fn finished(&mut self) -> impl core::iter::Iterator<Item = (engine::JobId, core::result::Result<<J as engine::Job>::Output, alloc::string::String>)> + '_
```

Implementation bounds:

```rust
impl<J: engine::Job> engine::JobPool<J>
```

Take unread job results as you iterate. Hosts collect new results
between frames. Results from different workers can arrive in any order.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/pool.rs#L135)

<a id="api-engine-3a-3aJobPool-3a-3anext-5ffinished"></a>

#### `engine::JobPool::next_finished`

```rust
fn next_finished(&mut self) -> core::option::Option<(engine::JobId, core::result::Result<<J as engine::Job>::Output, alloc::string::String>)>
```

Implementation bounds:

```rust
impl<J: engine::Job> engine::JobPool<J>
```

The next finished job, in no particular order across workers.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/pool.rs#L110)

<a id="api-engine-3a-3aJobPool-3a-3apending"></a>

#### `engine::JobPool::pending`

```rust
fn pending(&self) -> usize
```

Implementation bounds:

```rust
impl<J: engine::Job> engine::JobPool<J>
```

Jobs submitted and not yet taken through `finished` or `next_finished`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/pool.rs#L140)

<a id="api-engine-3a-3aJobPool-3a-3asize"></a>

#### `engine::JobPool::size`

```rust
fn size(&self) -> usize
```

Implementation bounds:

```rust
impl<J: engine::Job> engine::JobPool<J>
```

Number of workers in the pool, including failed ones.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/pool.rs#L145)

<a id="api-engine-3a-3aJobPool-3a-3asubmit"></a>

#### `engine::JobPool::submit`

```rust
fn submit(&mut self, input: <J as engine::Job>::Input) -> core::result::Result<engine::JobId, engine::WorkerError>
```

Implementation bounds:

```rust
impl<J: engine::Job> engine::JobPool<J>
```

Queue `input` on the least busy worker. Fails when every worker is
full or has failed; nothing is queued then.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/pool.rs#L89)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::JobPool::impl::core::fmt::Debug::fmt](#api-engine-3a-3aJobPool-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt) | <code>fn fmt(&amp;self, f: &amp;mut core::fmt::Formatter&lt;'_&gt;) -&gt; core::fmt::Result</code> | Implementation of [core::fmt::Debug](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html). |

<a id="api-engine-3a-3aJobPool-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt"></a>

#### `engine::JobPool::impl::core::fmt::Debug::fmt`

```rust
fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result
```

Implementation bounds:

```rust
impl<J: engine::Job> core::fmt::Debug for engine::JobPool<J>
```



[Trait documentation: `core::fmt::Debug`](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/pool.rs#L67)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl<J: engine::Job> core::fmt::Debug for engine::JobPool<J>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl<J> !core::marker::Send for engine::JobPool<J>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl<J> !core::marker::Sync for engine::JobPool<J>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl<J> !core::panic::RefUnwindSafe for engine::JobPool<J>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl<J> !core::panic::UnwindSafe for engine::JobPool<J>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl<J> core::marker::Unpin for engine::JobPool<J> where alloc::vec::Vec<engine::WorkerHandle<JobWorker<J>>>: core::marker::Unpin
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



<a id="api-engine-3a-3aJobId"></a>

## API: `engine::JobId`

```rust
struct JobId
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/worker/pool.rs#L31)

Available in the checked configurations: libretro, native, wasm.

Identifies one submitted job.

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::JobId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::JobId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Ord.html)

```rust
impl core::cmp::Ord for engine::JobId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::JobId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialOrd.html)

```rust
impl core::cmp::PartialOrd for engine::JobId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::JobId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::JobId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::JobId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::JobId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::JobId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::JobId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::JobId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::JobId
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



## Continue

[Worker](@/reference/worker.md) covers stateful background logic, and [Background work](@/concepts/background-work.md) explains how each host runs jobs.
