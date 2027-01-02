+++
title = "Jobs and workers"
description = "Limit pending jobs, ignore stale replies and recover when a worker stops."
weight = 42
+++

A player scrolls through a list of levels. The menu shows the size of
the selected level and a small simulation of falling objects. While the
player scrolls, the size of an earlier level comes back. How do you
keep it out of the new preview?

Build the calculation behind that menu and test it without a window.
A [job pool](@/reference/job-pool.md) measures independent files.
A [worker](@/reference/worker.md) remembers the moving objects between
steps. We'll give each one bad input to see which can keep working.

## Set up the sample

Start with a [game package](@/quick-start/_index.md). In the existing
`[dependencies]` section of `Cargo.toml`, add this line so Rust can
generate the code that turns messages into bytes and back.

```toml
serde = { version = "1", features = ["derive"] }
```

Add `mod preview;` at the top level of `src/lib.rs`. Create
`src/preview.rs` with `use engine::prelude::*;` at the top and append
the four Rust blocks below in order. The test supplies the file bytes
and starts the workers. You need no assets or changes to your launcher.

## Give each file its own job

Use one ASCII character per tile and one line per row. The width is
the length of the longest row in bytes. A shorter row still counts
toward the height. Invalid UTF-8 gives the caller an error. This small
calculation makes the answers easy to check. For tiny files the cost
of sending the bytes may exceed the cost of counting them.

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

## Keep only the selected answer

Give this preview its own pool. `select` clears the old answer **and**
the old request ID before checking for space. Otherwise, when the
player picks a third file while two jobs are pending, the second
answer could still appear under the third name.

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

Call `collect` once per frame, even when the selection stays still.
It consumes every available result, including errors for files the
player has left behind. Only the matching `JobId` can change `shown`.
Draw the size for `Some(Ok(...))`, show the reason for `Some(Err(...))`
and leave the size blank for `None`.

When the selection changes, pass its bytes to `select`. Keep the
selected file's key in the menu because the call takes ownership of
the bytes, even on refusal.

| Return value | What the menu should do |
| --- | --- |
| `Ok(true)` | Wait for the answer. Sending again every frame would keep replacing the wanted ID. |
| `Ok(false)` | Remember just the newest selection. After collecting results, retry it when `pending() < 2`. |
| `Err(error)` | Show why submission failed. Check worker health and message encoding before trying again. |

Two is a limit we chose for this menu. A pool of two workers alone
would accept many more jobs. The limit covers unread results too.
Also cap the size of each file before loading it. Two files can still
take more memory than the game has.

## Give the simulation a worker

Each step needs the positions from the previous step. Send the starting
bodies once and keep them in a single worker. This sample treats a
negative or non-finite duration as a broken simulation and stops.
If a bad request is routine, send a rejection through `Outbox` and
return `Ok(())` so the next request can still run.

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

## Test overload and failure

Append this test. `Workers::inline` runs the work on the test thread.
Each `pump` processes the queued inputs and collects replies. This
lets you choose exactly when answers become available without sleeps.

<!-- BEGIN COMPILED: preview-test -->

```rust
#[test]
fn preview_under_load() -> engine::Result<()> {
    let mut registry = WorkerRegistry::new();
    registry.add_job::<MeasureLevel>();
    registry.add::<PhysicsServer>();
    let mut workers = Workers::inline(registry);
    let mut pool = workers.pool::<MeasureLevel>(2)?;
    let mut preview = Preview::default();

    assert!(preview.select(&mut pool, b"old".to_vec())?);
    assert!(preview.select(&mut pool, b"new".to_vec())?);
    assert!(!preview.select(&mut pool, b"abc\nde".to_vec())?);
    workers.pump();
    assert_eq!(pool.pending(), 2);
    preview.collect(&mut pool);
    assert_eq!(pool.pending(), 0);
    assert!(preview.shown.is_none());

    assert!(preview.select(&mut pool, b"abc\nde".to_vec())?);
    workers.pump();
    preview.collect(&mut pool);
    let level = preview.shown.take().unwrap().unwrap();
    assert_eq!((level.width, level.height), (3, 2));

    assert!(preview.select(&mut pool, vec![255])?);
    workers.pump();
    preview.collect(&mut pool);
    assert!(preview.shown.unwrap().is_err());
    assert!(pool.can_submit());

    let mut physics = workers.spawn::<PhysicsServer>(vec![])?;
    for _ in 0..engine::WORKER_MAILBOX_CAPACITY {
        physics.send(Step { dt: 0.0 })?;
    }
    assert!(matches!(
        physics.send(Step { dt: 0.0 }),
        Err(WorkerError::MailboxFull { .. })
    ));
    workers.pump();
    assert_eq!(physics.pending(), 0);
    assert_eq!(physics.messages().count(), engine::WORKER_MAILBOX_CAPACITY);

    physics.send(Step { dt: -1.0 })?;
    workers.pump();
    assert!(matches!(physics.status(), WorkerStatus::Failed(_)));
    assert!(!physics.can_send());
    assert_eq!(workers.running(), 3);
    drop(physics);
    assert_eq!(workers.running(), 2);
    Ok(())
}
```
<!-- END COMPILED: preview-test -->

Run `cargo test --lib preview_under_load` from the game package. Check
that one test ran and passed. If zero tests ran, check the `mod preview;`
line and the test name. If the derives are missing, check that you
added `serde` to the game package with the `derive` feature.

Read the assertions as four checks you can repeat after changing the code.

1. The first two answers are ready after the pump. Both still count
   until `collect` reads them. Neither belongs to the third selection.
   Retry that selection and expect width 3 and height 2.
2. The byte 255 alone is invalid UTF-8. The job returns an error and
   the pool can accept more work.
3. Filling the mailbox with zero-duration steps makes the next send
   fail. After the pump, no steps are pending but all 64 replies are
   still there to read. This stress test deliberately sends more
   steps than a game would.
4. The negative step stops the physics worker. Its slot stays occupied
   until the test drops the handle. The two pool members remain.

Try moving the two assignments at the start of `select` below the
capacity check. Run again. The assertion that `shown` is empty should
fail because the second job still has permission to update the menu.
Restore the assignments before continuing.

## Connect it to frames

In `Game::workers`, use the two registration calls from the test.
In `Game::new`, use `ctx.workers` for the pool and spawn calls,
passing your initial bodies. Store the pool, preview and handle on
the game. The host pumps before each frame. Leave the test's manual
`pump` calls out of the game.

Read `latest()` for drawing and check `status()` before sending another
step. Keep at most one step pending. If a step takes several frames,
accumulate elapsed time or choose how much to skip with a
[fixed step](@/advanced/time-and-simulation.md). On `Failed(reason)`,
stop sending, keep the last good picture and report the reason.
Drop the handle before starting a replacement from known good state.
If you replace the pool, reset `Preview` too. A new pool can reuse IDs.

## Check the cost

Compare the same scroll through ten levels with one and two pool
members. Record the highest `pending()`, how many selections had to
wait, and how many frames passed from the last selection to its
answer. Compare [frame times](@/advanced/diagnose-performance.md)
as well. If the menu stutters, try smaller messages or less frequent
previews before adding workers.

Check `ctx.workers.run_in_background()` each frame on the web. If it
turns false, queued work can take time on the page thread. Disable
expensive previews or split them into smaller requests and send fewer
per frame. The inline test checks the message format and your decisions.
Use the [browser checks](@/advanced/web-checks.md) to identify where
the work actually runs.
