+++
title = "JobPool"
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

<!-- API: engine::Job -->

<!-- API: engine::JobPool -->

<!-- API: engine::JobId -->

## Continue

[Worker](@/reference/worker.md) covers stateful background logic, and [Background work](@/concepts/background-work.md) explains how each host runs jobs.
