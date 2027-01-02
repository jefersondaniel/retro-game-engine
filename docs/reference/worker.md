+++
title = "Worker"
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

<!-- API: engine::Worker -->

<!-- API: engine::Outbox -->

<!-- API: engine::WorkerMessage -->

## Continue

[Workers](@/reference/workers.md) registers and starts workers, [WorkerHandle](@/reference/worker-handle.md) sends and reads messages, and [JobPool](@/reference/job-pool.md) runs one-shot work. [Background work](@/concepts/background-work.md) explains how each host runs workers.
