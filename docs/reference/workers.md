+++
title = "Workers"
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

<!-- API: engine::Workers -->

<!-- API: engine::WorkerRegistry -->

## Continue

[Worker](@/reference/worker.md) defines a worker, [JobPool](@/reference/job-pool.md) runs one-shot jobs, and [Worker limits](@/reference/worker-limits.md) lists how many can run.
