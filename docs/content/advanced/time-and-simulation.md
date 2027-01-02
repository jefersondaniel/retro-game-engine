+++
title = "Run fixed simulation steps"
weight = 10
+++

A **frame** is one call to your game. A **step** is one turn of
your rules. Run the same second as 200 short frames or 25 long
ones. In both cases the test below should count 60 steps and
collect exactly one coin, even though the first short frame ends
before the first step.

Start with `src/simulation.rs` from
[Organize a growing game](@/advanced/organizing-a-game.md).
Append both blocks on this page to that file. The test supplies
the time and buttons, so you can compare frame rates without
changing display settings.

## Why a fixed step

For a label sliding across a menu, multiplying speed by the frame
duration is usually enough. For a jump, each update might first
add gravity to velocity and then use that new velocity to move.
Doing that twice over half the time gives a different distance.
A fixed step gives you the same sequence of calculations each time.
It also gives a timer like “invulnerable for 12 steps” a clear
duration of one fifth of a second at 60 steps per second.

The engine gives you [frame time](@/concepts/frame-context.md).
Your game decides when to advance. Keep one clock across frames
so unused time carries over.

## The step loop

<!-- BEGIN COMPILED: step-clock -->

```rust
use engine::{FrameContext, FramePacing};
use std::time::Duration;

#[derive(Default)]
pub struct Clock {
    credit: u128,
    pending: bool,
}

impl Clock {
    pub fn read_frame(&mut self, ctx: &FrameContext<'_>, now: &mut Moment) -> Option<u32> {
        let player = ctx.input.players().p1();
        self.advance(
            now,
            ctx.dt,
            ctx.time.pacing(),
            player.right().is_down(),
            player.a().pressed(),
        )
    }

    pub fn advance(
        &mut self,
        now: &mut Moment,
        dt: Duration,
        pacing: FramePacing,
        right: bool,
        pressed: bool,
    ) -> Option<u32> {
        self.pending |= pressed;
        let steps = match pacing {
            FramePacing::Fixed { hz: 60 } => 1,
            _ => {
                const ONE_STEP: u128 = 1_000_000_000;
                self.credit += dt.as_nanos() * 60;
                let due = self.credit / ONE_STEP;
                self.credit %= ONE_STEP;
                due.min(4)
            }
        };
        let mut pickup = None;
        for _ in 0..steps {
            let take = std::mem::take(&mut self.pending);
            if let Some(coin) = now.step(right, take) {
                pickup = Some(coin);
            }
        }
        pickup
    }
}
```
<!-- END COMPILED: step-clock -->

One second holds a billion nanoseconds. Multiply the nanoseconds
by 60 before dividing by a billion to count whole steps. This
avoids rounding each step to a whole number of microseconds.
Keep the remainder for the next frame.

Here are three consecutive frames starting with an empty clock.
Hold Right throughout and tap A on the first frame only.

| Frame duration | Steps due | Fraction left | What happens |
| --- | ---: | ---: | --- |
| 5 ms | 0 | 0.30 | Remember A |
| 15 ms | 1 | 0.20 | Take coin 9 |
| 40 ms | 2 | 0.60 | Advance twice without taking anything |

The host caps `ctx.dt` at 250 ms. Even that much time would mean
15 steps. This clock runs at most four in a frame, drops any other
whole steps and keeps the fraction. That bounds the work after a
stall. If every frame takes 100 ms, only 40 steps run per second.
A timer counted in steps will take longer in real time. For a
[network game](@/advanced/networked-games.md#send-the-inputs),
decide how peers catch up before discarding time independently.

## On libretro {#on-retroarch-one-step-per-frame}

The libretro host reports fixed pacing at 60 calls per emulated
second. That matches our rules, so run one step per call. A
frontend can advance a single frame or call more often during
fast-forward. Measuring real time between those calls would change
the number of steps in an emulated second. If you change the rules
to 30 steps per second, change both the multiplier and the rate
that qualifies for the one-step shortcut.

## Keep presses until a step uses them

To use the clock in play, store a `simulation::Clock::default()`
and a `simulation::Moment::start()` in your game. Call
`self.clock.read_frame(ctx, &mut self.now)` once per playing frame
with those fields named `clock` and `now`. Use the returned coin
number for the pickup effect. Calling `step` again would advance
the round twice on a one-step frame.

The two buttons have different jobs.

- A requests an action. The clock remembers a press even if A is
  released before the next step. Taking the flag clears it, so
  only the first step sees the press.
- Right selects the coin. Every step uses the latest held state.
  Press A on the left and move right before a step runs and you'll
  take the right coin. To lock in the choice at press time, store
  the chosen coin with the request.

Two presses before a step merge into one. That's why one optional
pickup per frame is enough here. For ordered commands, queue
[input events](@/concepts/input-events.md) and decide which step
receives each one. If several steps can produce effects, collect
all of them or handle each as it happens.

## Compare frame rates

<!-- BEGIN COMPILED: step-test -->

```rust
#[test]
fn same_second_in_short_and_long_frames() {
    let mut results = Vec::new();
    for ms in [5, 20, 40] {
        let mut clock = Clock::default();
        let mut now = Moment::start();
        let mut pickups = Vec::new();
        for frame in 0..1000 / ms {
            if let Some(id) = clock.advance(
                &mut now,
                Duration::from_millis(ms),
                FramePacing::Variable,
                true,
                frame == 0,
            ) {
                pickups.push(id);
            }
        }
        assert_eq!(pickups, [9]);
        assert_eq!(now.tick, 60);
        results.push(now);
    }
    assert!(results.windows(2).all(|pair| pair[0] == pair[1]));
}
```
<!-- END COMPILED: step-test -->

Run `cargo test --lib same_second_in_short_and_long_frames`.
The 5 ms case catches a lost press. The 40 ms case catches code
that runs at most one step per frame. If the count falls just
short of 60, check whether you rounded the step duration or threw
away the fraction. Try adding 100 to the list. Expect the count
to fail at 40 because of the four-step limit.

## Smooth drawing between steps

A fast display can show several frames at the same position. For a
moving player, keep the position just before each step as well as
the current one. After the loop, use the fraction left in the clock
to draw between them. At 0.25, draw a quarter of the way from the
previous position to the current one. This costs one step of visual
delay. For the fixed one-step branch, draw the current position
directly. After a teleport or restore, set both positions to the
destination. Always use the current position for collisions.

## Same inputs, same result

The test keeps Right held and supplies one request at the start.
A live player can change direction between samples. For a replay,
record what each step consumed. Keep random generator state in the
round, process objects in a stable order and keep file completion
times and wall clocks out of the rules. Then try
[restoring and repeating a move](@/advanced/state-snapshots.md).
