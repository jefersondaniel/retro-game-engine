+++
title = "Fixed-Step Simulation"
weight = 10
+++

## Why A Fixed Step

Moving things by `speed * dt` works well for most games. It has limits that
show up in some games:

- **Physics and jumps differ slightly with the frame rate.** Gravity added
  in 7 ms steps on a 144 Hz screen and in 16 ms steps at 60 Hz gives a jump
  of a slightly different height, which matters for a precise platformer.
- **Replays need identical results.** Replaying recorded inputs only
  reproduces the game if every step is the same length. So does
  [online play that sends inputs](@/advanced/networked-games.md#send-the-inputs).
- **Fighting and rhythm games count frames.** "This attack lasts 12 frames"
  needs frames of a fixed length.

A **fixed step** runs your rules in steps of exactly the same length, for
example 1/60 of a second, whatever the screen's frame rate. Each call to
`frame` runs as many steps as the elapsed time covers: none on a fast
screen's short frame, two after a slow one. Drawing stays in `frame`.

## The Step Loop

Keep a running total of time not yet simulated, and take out one step at a
time:

```rust
use std::time::Duration;

const STEP: Duration = Duration::from_micros(16_667); // 60 steps per second
const MAX_STEPS_PER_FRAME: u32 = 4;

struct Platformer {
    time_to_simulate: Duration,
    world: World,           // your rules' state: positions, speeds, timers
    input: StepInput,       // see "Keep presses until a step uses them"
    previous: World,        // the state one step ago, for smoothing
    player_sprite: ItemId,
}

impl Game for Platformer {
    // config and new omitted

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        self.input.collect(ctx);
        self.time_to_simulate += ctx.dt;

        let mut steps = 0;
        while self.time_to_simulate >= STEP && steps < MAX_STEPS_PER_FRAME {
            self.previous = self.world.clone();
            self.world.step(STEP.as_secs_f32(), &self.input);
            self.input.used_by_a_step();
            self.time_to_simulate -= STEP;
            steps += 1;
        }
        if steps == MAX_STEPS_PER_FRAME {
            // The game fell far behind (a long freeze): skip the rest
            // rather than run dozens of steps at once.
            self.time_to_simulate = self.time_to_simulate.min(STEP);
        }

        self.draw(ctx)
    }
}
```

`world.step` is your rules, written for one step of a known length:
gravity, movement, collisions, timers counted in steps.

`MAX_STEPS_PER_FRAME` keeps a long freeze from making the game run many steps
at once to catch up; after it, the game simply continues from where it was.

## On RetroArch: One Step Per Frame

RetroArch calls the game 60 times per emulated second with a constant `dt`,
and implements fast-forward, slow motion, and frame stepping by calling it
more or less often. There, run exactly one step per call:

```rust
match ctx.time.pacing() {
    FramePacing::Fixed { .. } => {
        self.previous = self.world.clone();
        self.world.step(STEP.as_secs_f32(), &self.input);
        self.input.used_by_a_step();
    }
    FramePacing::Variable => { /* the step loop above */ }
}
```

## Keep Presses Until A Step Uses Them

Input is read once per frame, but steps do not happen every frame. A jump
pressed in a frame that runs no step would be lost, and one pressed in a
frame that runs two steps would jump twice. So keep each press until the
first step that uses it, and keep held buttons for every step:

```rust
#[derive(Default)]
struct StepInput {
    jump_pressed: bool, // pressed since the last step
    left_held: bool,
    right_held: bool,
}

impl StepInput {
    /// Every frame: add this frame's presses, refresh what is held.
    fn collect(&mut self, ctx: &FrameContext<'_>) {
        let p1 = ctx.input.players().p1();
        self.jump_pressed |= p1.a().pressed();
        self.left_held = p1.left().is_down();
        self.right_held = p1.right().is_down();
    }

    /// After a step: presses are used up; held buttons stay.
    fn used_by_a_step(&mut self) {
        self.jump_pressed = false;
    }
}
```

For games that need the exact order and timing of presses inside a frame,
such as fighting-game commands, collect
[control events](@/concepts/input.md#read-events) instead and give each step the
events whose time falls inside it.

## Smooth Drawing Between Steps

At 60 steps per second on a 144 Hz screen, the world moves only every second
or third frame, which looks jerky. Draw positions in between instead: after
the step loop, `time_to_simulate / STEP` says how far the game is into the
next step, from 0.0 to 1.0. Blend the previous and current positions by
that amount:

```rust
fn draw(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
    let blend = self.time_to_simulate.as_secs_f32() / STEP.as_secs_f32();
    let shown = self.previous.player.lerp(self.world.player, blend);
    ctx.renderer.update_sprite(self.player_sprite, SpriteMutation::new().position(shown))
}
```

The blended position is only for drawing. Collisions and rules always use
`world`; never feed `shown` back into them.

Sounds and effects belong to steps, not to drawing: play the jump sound in
the step where the jump happens, not in every frame that draws it.

## Same Inputs, Same Result

A fixed step alone does not make a game repeat exactly. For replays and
netplay, every step must depend only on the previous state and the step's
input. That rules out:

- random numbers without a seed you control: seed your generator once and
  keep it in `world`;
- anything about the machine or the moment: `ctx.dt`, `ctx.time`, frame
  counts, when a file finished loading, when a sound ended;
- iterating a `HashMap`, whose order can vary: use a `Vec` or `BTreeMap`.

Keep everything the rules need in `world`, and saving, replays, and rewind
become copies of `world`; [Quick-save and rewind](@/advanced/state-snapshots.md)
shows how.
