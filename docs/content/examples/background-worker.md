+++
title = "Background Worker"
description = "Simulates bouncing balls in a background worker and draws its newest snapshot."
template = "example.html"
[extra]
generated_by = "docs-generator"
package = "background-worker"
wasm = true
+++

Simulates bouncing balls in a background worker and draws its newest snapshot.

## What To Expect

Forty-eight colored balls fall, bounce off the walls and each other, and settle; a physics worker simulates them while the game only draws the newest snapshot.

## Controls

- Space or the primary pointer button throws every ball upward

## What This Teaches

- Registering a `Worker` in `Game::workers` and spawning it
- Keeping one step in flight and drawing `latest()`
- Serde messages that run unchanged on threads and Web Workers

## Portable Source

The shared `Game` implementation uses `engine::prelude::*`. Host launchers and generated web artifacts package that same game code; they do not fork gameplay logic.

## Run In Browser

<div class="example-runner" data-example="background-worker">
  <canvas id="engine-canvas" tabindex="0" aria-label="Background Worker canvas"></canvas>
</div>

Focus the canvas for keyboard controls. Click, tap or press a key to enable audio before testing a sound effect. Runtime diagnostics are reported in the developer console.

## Run It From The Repository

This example lives in the engine's repository, with its files under `examples/`. To run it on your machine, clone the repository and run the commands in its folder. There, `cargo rge` runs the repository's own copy of `rge-cli`, so it needs no install. To make a game of your own, follow the [Quick Start](@/quick-start/_index.md) instead.

```bash
git clone https://github.com/jefersondaniel/retro-game-engine.git
cd retro-game-engine
cargo run -p background-worker --features native
cargo build -p background-worker --features libretro --lib
cargo rge apk -p background-worker --run
cargo rge ios -p background-worker --run
cargo rge web -p background-worker --serve
```

For the browser, `cargo rge web --serve` builds the example with its files into `target/rge-web/<package>/` and serves it at `http://127.0.0.1:3000/`. It needs the `wasm-bindgen` CLI at the version the repository's `Cargo.lock` pins, and prints the line that installs it when it is missing.

For libretro, load `target/debug/libbackground_worker.so` in RetroArch on Linux, with an empty `.rge` file at the repository's top folder as the content: the examples load their files by paths such as `examples/assets/...` from there. See [Libretro](@/advanced/libretro.md) for frontend launch, Flatpak access, other operating systems and controls.

For Android, connect a device with USB debugging enabled; `cargo rge apk --run` packages the example with its files, installs and starts the APK through `adb`, and `adb logcat -s engine` shows host reports. See [Android app support](@/advanced/android.md) for requirements and touch and Back key behavior.

For iOS, run `cargo rge ios --run` on a Mac with Xcode; it builds the app into `target/rge-ios/<package>/`, then boots an iOS Simulator, installs, and launches it. See [iOS app support](@/advanced/ios.md) for physical devices, touch, and console output.

## Troubleshooting

- `wasm-bindgen` missing or another version: run the `cargo install` line `cargo rge web` prints.
- Asset 404s in the browser: the example's `[package.metadata.rge]` must list the folder its paths start with.
## Source Files

Start with the expanded shared `Game` implementation. The page turns each rendered source section into an accessible disclosure when JavaScript is available; without JavaScript, all syntax-highlighted source remains visible.

### Source File: Shared game logic (start here)

`examples/background-worker/src/lib.rs`

```rust
//! Simulates bouncing balls in a background worker and draws its newest snapshot.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

const WIDTH: u32 = 320;
const HEIGHT: u32 = 180;
const BALL_COUNT: u32 = 48;
const RADIUS: f32 = 5.0;
const GRAVITY: f32 = 400.0;
const RESTITUTION: f32 = 0.85;
const SUBSTEPS: u32 = 4;
const KEYBOARD_BINDINGS: &[KeyboardBinding] = &[KeyboardBinding::player(
    KeyboardKey::Space,
    PlayerId::P1,
    PlayerButton::A,
)];
const COLORS: [Color; 4] = [
    Color::rgb(0.95, 0.35, 0.35),
    Color::rgb(0.98, 0.78, 0.30),
    Color::rgb(0.35, 0.80, 0.55),
    Color::rgb(0.40, 0.60, 0.98),
];

/// What the game asks the physics worker to do.
#[derive(Serialize, Deserialize)]
pub enum Command {
    /// Advance the simulation and reply with a `Snapshot`.
    Step { dt: f32 },
    /// Throw every ball upward.
    Kick,
}

/// Where every ball is after a step, in logical pixels.
#[derive(Serialize, Deserialize)]
pub struct Snapshot {
    pub positions: Vec<Vec2>,
}

/// The physics server. It owns every ball and runs on its own thread, or in
/// a Web Worker in the browser; the game only sees its snapshots.
pub struct BallWorld {
    balls: Vec<Ball>,
    random: u32,
}

struct Ball {
    position: Vec2,
    velocity: Vec2,
}

impl Worker for BallWorld {
    const NAME: &'static str = "ball-world";
    type Start = u32;
    type In = Command;
    type Out = Snapshot;

    fn start(count: u32, out: &mut Outbox<Snapshot>) -> anyhow::Result<Self> {
        let mut world = Self {
            balls: Vec::new(),
            random: 0x9e37_79b9,
        };
        for index in 0..count {
            let column = (index % 12) as f32;
            let row = (index / 12) as f32;
            let jitter = world.random_between(-20.0, 20.0);
            world.balls.push(Ball {
                position: vec2(40.0 + column * 20.0, 20.0 + row * 14.0),
                velocity: vec2(jitter, 0.0),
            });
        }
        // Replies can be sent from `start` too: the first frame has positions.
        out.send(world.snapshot());
        Ok(world)
    }

    fn receive(&mut self, command: Command, out: &mut Outbox<Snapshot>) -> anyhow::Result<()> {
        match command {
            Command::Step { dt } => {
                for _ in 0..SUBSTEPS {
                    self.step(dt / SUBSTEPS as f32);
                }
                out.send(self.snapshot());
            }
            Command::Kick => {
                for index in 0..self.balls.len() {
                    let sideways = self.random_between(-120.0, 120.0);
                    self.balls[index].velocity += vec2(sideways, -320.0);
                }
            }
        }
        Ok(())
    }
}

impl BallWorld {
    fn step(&mut self, dt: f32) {
        let size = vec2(WIDTH as f32, HEIGHT as f32);
        for ball in &mut self.balls {
            ball.velocity.y += GRAVITY * dt;
            ball.position += ball.velocity * dt;
            if ball.position.x < RADIUS || ball.position.x > size.x - RADIUS {
                ball.position.x = ball.position.x.clamp(RADIUS, size.x - RADIUS);
                ball.velocity.x = -ball.velocity.x * RESTITUTION;
            }
            if ball.position.y > size.y - RADIUS {
                ball.position.y = size.y - RADIUS;
                ball.velocity.y = -ball.velocity.y.abs() * RESTITUTION;
            }
        }
        self.collide();
    }

    /// Separate overlapping balls and bounce them apart. Every pair is
    /// checked, which is the kind of work that belongs off the game thread.
    fn collide(&mut self) {
        for first in 0..self.balls.len() {
            for second in first + 1..self.balls.len() {
                let delta = self.balls[second].position - self.balls[first].position;
                let distance = delta.length();
                if distance >= RADIUS * 2.0 || distance == 0.0 {
                    continue;
                }
                let normal = delta / distance;
                let push = normal * (RADIUS * 2.0 - distance) / 2.0;
                self.balls[first].position -= push;
                self.balls[second].position += push;
                let closing =
                    (self.balls[second].velocity - self.balls[first].velocity).dot(normal);
                if closing < 0.0 {
                    let impulse = normal * closing * (1.0 + RESTITUTION) / 2.0;
                    self.balls[first].velocity += impulse;
                    self.balls[second].velocity -= impulse;
                }
            }
        }
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            positions: self.balls.iter().map(|ball| ball.position).collect(),
        }
    }

    /// A small xorshift generator, so every run starts the same way.
    fn random_between(&mut self, low: f32, high: f32) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        low + (self.random as f32 / u32::MAX as f32) * (high - low)
    }
}

pub struct BackgroundWorker {
    physics: WorkerHandle<BallWorld>,
    sprites: Vec<ItemId>,
}

impl Game for BackgroundWorker {
    fn config() -> GameConfig {
        GameConfig {
            title: "Background Worker",
            internal_resolution: uvec2(WIDTH, HEIGHT),
            input: InputConfig::default().with_keyboard(KEYBOARD_BINDINGS),
            ..GameConfig::default()
        }
    }

    fn workers(registry: &mut WorkerRegistry) {
        registry.add::<BallWorld>();
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.07, 0.08, 0.12));
        let ball = ctx.renderer.create_image(ball_image()?)?;
        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let sprites = (0..BALL_COUNT as usize)
            .map(|index| {
                ctx.renderer.create_sprite(
                    SpriteSource::Image(ball),
                    SpriteInit::new(layer)
                        .origin(Vec2::splat(RADIUS))
                        .position(vec2(-RADIUS, -RADIUS))
                        .color_mod(COLORS[index % COLORS.len()]),
                )
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        let physics = ctx.workers.spawn::<BallWorld>(BALL_COUNT)?;
        Ok(Self { physics, sprites })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if let WorkerStatus::Failed(reason) = self.physics.status() {
            anyhow::bail!("the physics worker stopped: {reason}");
        }

        // Replies arrive between frames. Draw the newest snapshot; older ones
        // are no longer needed.
        if let Some(snapshot) = self.physics.latest() {
            for (&sprite, &position) in self.sprites.iter().zip(&snapshot.positions) {
                ctx.renderer
                    .update_sprite(sprite, SpriteMutation::new().position(position))?;
            }
        }

        let kick =
            ctx.input.players().p1().a().pressed() || ctx.input.pointer().primary().pressed();
        if kick && self.physics.can_send() {
            self.physics.send(Command::Kick)?;
        }

        // Keep one step in flight: the worker simulates the next step while
        // this frame draws the previous one.
        if self.physics.pending() == 0 {
            let dt = ctx.dt.as_secs_f32().min(1.0 / 30.0);
            self.physics.send(Command::Step { dt })?;
        }
        Ok(())
    }
}

/// A white disc with a soft edge; each sprite tints it with `color_mod`.
fn ball_image() -> anyhow::Result<ImageData> {
    let size = (RADIUS * 2.0) as u32;
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let center = vec2(x as f32 + 0.5, y as f32 + 0.5);
            let distance = center.distance(Vec2::splat(RADIUS));
            let alpha = ((RADIUS + 0.5 - distance).clamp(0.0, 1.0) * 255.0) as u8;
            pixels.extend_from_slice(&[255, 255, 255, alpha]);
        }
    }
    ImageData::rgba8(size, size, pixels)
}

engine::run!(BackgroundWorker);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn balls_fall_and_stay_inside_the_view() {
        let mut registry = WorkerRegistry::new();
        registry.add::<BallWorld>();
        let mut workers = Workers::inline(registry);
        let mut physics = workers.spawn::<BallWorld>(BALL_COUNT).unwrap();
        for _ in 0..120 {
            physics.send(Command::Step { dt: 1.0 / 60.0 }).unwrap();
            workers.pump();
        }
        let snapshot = physics.latest().expect("a snapshot after stepping");
        assert_eq!(snapshot.positions.len(), BALL_COUNT as usize);
        for position in snapshot.positions {
            assert!((0.0..=WIDTH as f32).contains(&position.x), "{position}");
            assert!(position.y <= HEIGHT as f32, "{position}");
        }
        assert_eq!(physics.status(), WorkerStatus::Running);
    }
}

```

### Source File: Thin native wrapper

`examples/background-worker/src/main.rs`

```rust
//! Native launcher for the shared background-worker example.

engine::run!(background_worker::BackgroundWorker);

```
