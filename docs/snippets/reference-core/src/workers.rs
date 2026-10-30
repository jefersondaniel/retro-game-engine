//! Checked reference examples for background workers and job pools.
//!
//! Messages are ordinary serde types: derive `Serialize` and `Deserialize`.
//! `glam` vectors such as `Vec2` can be used in them directly.

use engine::prelude::*;
use engine::{MAX_WORKERS, WORKER_MAILBOX_CAPACITY};
use serde::{Deserialize, Serialize};

// ANCHOR: worker-define
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Body {
    pub position: Vec2,
    pub velocity: Vec2,
}

#[derive(Serialize, Deserialize)]
pub struct Step {
    pub dt: f32,
}

#[derive(Serialize, Deserialize)]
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
// ANCHOR_END: worker-define

// ANCHOR: worker-use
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
// ANCHOR_END: worker-use

// ANCHOR: worker-status
pub fn physics_problem(physics: &WorkerHandle<PhysicsServer>) -> Option<String> {
    match physics.status() {
        WorkerStatus::Starting | WorkerStatus::Running => None,
        // The worker stopped; spawn a new one to restart it.
        WorkerStatus::Failed(reason) => Some(reason),
    }
}
// ANCHOR_END: worker-status

// ANCHOR: worker-test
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
// ANCHOR_END: worker-test

// ANCHOR: job-define
#[derive(Debug, Serialize, Deserialize)]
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
// ANCHOR_END: job-define

// ANCHOR: job-use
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
// ANCHOR_END: job-use

// ANCHOR: worker-limits
pub fn worker_limits() -> (usize, usize) {
    (MAX_WORKERS, WORKER_MAILBOX_CAPACITY)
}
// ANCHOR_END: worker-limits

#[cfg(test)]
mod tests {
    #[test]
    fn inline_workers_answer_after_one_pump() {
        let bodies = super::step_once().expect("one step");
        assert_eq!(bodies[0].position, engine::vec2(1.0, 0.0));
    }
}
