+++
title = "FrameTime and FramePacing"
+++

The host samples `ctx.time` for the callback. Two reads inside the
same call see the same value. For a load spanning several frames,
compare `elapsed()` on the request and ready frames. The difference
can include time the game spent paused. Use `unix_time()` for a
timestamp that can be saved. It can jump if the system clock changes.

For movement use `ctx.dt`, capped at 250 ms. Check
[`pacing()` and focus](@/concepts/frame-context.md#time-dates-and-frame-pacing)
before choosing how to count game steps.

## Example

With `use engine::prelude::*;`, call `run_ticks` once in `frame`.
Keep the accumulator in your game, starting at
`std::time::Duration::ZERO`. Run your rules as many times as the
helper returns. For libretro that is one step per game frame at
60 Hz. On variable-rate hosts the leftover time carries over to
the next call. The separate seed helper uses both clocks.

<!-- BEGIN COMPILED: frame_time -->

```rust
const TICK: std::time::Duration = std::time::Duration::from_micros(16_667);

/// Count the steps due for a game running at about 60 ticks per second.
pub fn run_ticks(ctx: &FrameContext<'_>, accumulator: &mut std::time::Duration) -> u32 {
    if !ctx.focused {
        return 0; // pause while the window is in the background
    }
    match ctx.time.pacing() {
        FramePacing::Fixed { .. } => 1,
        FramePacing::Variable => {
            *accumulator += ctx.dt;
            let mut ticks = 0;
            while *accumulator >= TICK {
                *accumulator -= TICK;
                ticks += 1;
            }
            ticks
        }
    }
}

/// A possible seed for a game. Two starts can give the same value.
pub fn random_seed(ctx: &FrameContext<'_>) -> u64 {
    ctx.time.unix_time().as_nanos() as u64 ^ ctx.time.elapsed().as_nanos() as u64
}
```
<!-- END COMPILED: frame_time -->

<!-- API: engine::FrameTime -->

<!-- API: engine::FramePacing -->

## Learn More

Read [FrameContext](@/concepts/frame-context.md) for the rest of the frame's fields.
