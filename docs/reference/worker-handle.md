+++
title = "WorkerHandle"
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

<!-- API: engine::WorkerHandle -->

<!-- API: engine::WorkerStatus -->

<!-- API: engine::WorkerError -->

## Continue

[Worker](@/reference/worker.md) defines the worker itself, and [Workers](@/reference/workers.md) starts it.
