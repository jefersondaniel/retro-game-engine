+++
title = "JobPool"
+++

A `Job` is stateless background work with one input and one output, such as parsing a level file or decompressing data. A `JobPool` runs one kind of job on several workers, sends each submitted job to the least busy one, and returns results tagged with the `JobId` that `submit` returned. Results arrive between frames and in no particular order.

A job's own error is its result and does not stop the pool. If a worker panics, the jobs queued on it finish with an error and the pool keeps using its other workers. Register jobs with `WorkerRegistry::add_job` and start a pool with `ctx.workers.pool::<MyJob>(size)`; every pool member counts toward [`MAX_WORKERS`](@/reference/worker-limits.md).

## Define A Job

<!-- BEGIN COMPILED: job-define -->

```rust
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct LevelSummary {
    pub width: usize,
    pub height: usize,
}

/// Measures a text level file, one row per line, off the game thread.
pub struct MeasureLevel;

impl Job for MeasureLevel {
    const NAME: &'static str = "measure-level";
    type Input = Vec<u8>;
    type Output = LevelSummary;

    fn run(file: Vec<u8>) -> anyhow::Result<LevelSummary> {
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

<!-- BEGIN COMPILED: job-use -->

```rust
pub fn start_level_pool(ctx: &mut FrameContext<'_>) -> Result<JobPool<MeasureLevel>, WorkerError> {
    // Register it first, in Game::workers: `registry.add_job::<MeasureLevel>()`.
    ctx.workers.pool::<MeasureLevel>(2)
}

pub fn measure_levels(
    pool: &mut JobPool<MeasureLevel>,
    files: Vec<Vec<u8>>,
) -> Result<Vec<JobId>, WorkerError> {
    files.into_iter().map(|file| pool.submit(file)).collect()
}

pub fn finished_levels(pool: &mut JobPool<MeasureLevel>) -> Vec<(JobId, LevelSummary)> {
    let mut levels = Vec::new();
    for (id, result) in pool.finished() {
        match result {
            Ok(summary) => levels.push((id, summary)),
            Err(reason) => eprintln!("level {id:?} could not be measured: {reason}"),
        }
    }
    levels
}
```
<!-- END COMPILED: job-use -->

<!-- API: engine::Job -->

<!-- API: engine::JobPool -->

<!-- API: engine::JobId -->

## Continue

[Worker](@/reference/worker.md) covers stateful background logic, and [Background work](@/concepts/background-work.md) explains how each host runs jobs.
