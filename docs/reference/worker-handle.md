+++
title = "WorkerHandle"
+++

`WorkerHandle<W>` is the game's end of one running worker, returned by `ctx.workers.spawn`. `send` queues a message and returns immediately; replies arrive between frames, so `messages`, `next_message`, and `latest` return the same set throughout one `Game::frame`. Dropping the handle stops the worker after its current message.

A worker answers in a later frame than the one that sent the message. A common pattern keeps one message in flight, so the worker computes the next result while the game draws the previous one.

## Send And Read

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

`send` fails and changes nothing when the worker has failed or [`WORKER_MAILBOX_CAPACITY`](@/reference/worker-limits.md) messages are already waiting; check `can_send` first to skip building a message that would be rejected.

## Report Failures

A worker that returns an error or panics stops with `WorkerStatus::Failed`. Messages it sent before stopping can still be read; messages still queued for it are dropped. Spawn it again to restart it.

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

<!-- API: engine::WorkerHandle -->

<!-- API: engine::WorkerStatus -->

<!-- API: engine::WorkerError -->

## Continue

[Worker](@/reference/worker.md) defines the worker itself, and [Workers](@/reference/workers.md) starts it.
