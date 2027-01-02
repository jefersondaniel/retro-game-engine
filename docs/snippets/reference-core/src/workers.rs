//! Checked reference examples for background workers and job pools.
//!
//! Messages are ordinary serde types: derive `Serialize` and `Deserialize`.
//! `glam` vectors such as `Vec2` can be used in them directly.

use engine::prelude::*;

// ANCHOR: worker-define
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
// ANCHOR_END: job-define

// ANCHOR: job-use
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
// ANCHOR_END: job-use

// ANCHOR: worker-limits
pub fn worker_limits() -> (usize, usize) {
    (engine::MAX_WORKERS, engine::WORKER_MAILBOX_CAPACITY)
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

// ANCHOR: preview-test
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
// ANCHOR_END: preview-test
