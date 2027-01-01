+++
title = "Worker"
+++

A `Worker` is background logic with its own state, such as a physics server, a pathfinder, or a file processor. It runs on a thread on desktop, phones and libretro, and normally in a
Web Worker in the browser. The browser can fall back to the main thread.
A worker receives its own state and messages, without a `FrameContext`.
For portable file access, load the data in the game and send it to the
worker.

Messages are any `serde` types that are `Send + 'static` ([`WorkerMessage`](#api-engine-3a-3aWorkerMessage)): derive `Serialize` and `Deserialize`. The browser encodes them, because a Web Worker runs its own copy of the game with its own memory. Desktop and libretro move them without encoding.

## Define A Worker

`NAME` identifies the worker on every host, including inside a Web Worker. `start` builds it from the `Start` message; `receive` handles one `In` message at a time and sends any number of `Out` messages through the [`Outbox`](#api-engine-3a-3aOutbox). An error or a panic stops the worker.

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

    fn start(bodies: Vec<Body>, _out: &mut Outbox<Snapshot>) -> anyhow::Result<Self> {
        Ok(Self { bodies })
    }

    fn receive(&mut self, step: Step, out: &mut Outbox<Snapshot>) -> anyhow::Result<()> {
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

<!-- API: engine::Worker -->

<!-- API: engine::Outbox -->

<!-- API: engine::WorkerMessage -->

## Continue

[Workers](@/reference/workers.md) registers and starts workers, [WorkerHandle](@/reference/worker-handle.md) sends and reads messages, and [JobPool](@/reference/job-pool.md) runs one-shot work. [Background work](@/concepts/background-work.md) explains how each host runs workers.
