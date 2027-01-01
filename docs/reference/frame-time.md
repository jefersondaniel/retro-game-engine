+++
title = "FrameTime and FramePacing"
+++

`ctx.time` describes time at the start of the frame. `elapsed` is monotonic time since the game started; it is not capped like `dt` and keeps counting while the game is hidden, so use it to measure frame cost or load times. `unix_time` is wall-clock time since 1970, for random seeds and save timestamps; it can jump when the user changes the clock. Both work in browsers, where `std::time::Instant` and `SystemTime` panic.

`pacing` says how the host delivers frames. `FramePacing::Fixed { hz }` means exactly `hz` calls per emulated second with a constant `dt`; libretro reports 60 Hz, and its frontend fast-forwards, pauses, and steps frames by calling more or less often. A fixed-step game should run one tick per frame there. `FramePacing::Variable` means frames follow the display on desktop, mobile, and browsers; run an accumulator over `dt`.

`dt` is capped at 250 ms. Desktop and phone hosts start at zero.
A browser can advance its clock while saved data loads, before the first
game frame. Variable-rate hosts reset the clock after a hidden or suspended
gap. A loss of focus alone need not reset it. Libretro supplies 1/60
second on every frame, including the first. `ctx.focused` says whether the window or page has focus; the engine never pauses on its own.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: frame_time -->

```rust
const TICK: std::time::Duration = std::time::Duration::from_micros(16_667);

/// Runs a 60 Hz game tick: once per frame where the host paces frames
/// itself, from an accumulator elsewhere. Returns how many ticks ran.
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

/// A seed that differs between runs, on every host.
pub fn random_seed(ctx: &FrameContext<'_>) -> u64 {
    ctx.time.unix_time().as_nanos() as u64 ^ ctx.time.elapsed().as_nanos() as u64
}
```
<!-- END COMPILED: frame_time -->

<!-- API: engine::FrameTime -->

<!-- API: engine::FramePacing -->

## Learn More

Read [FrameContext](@/concepts/frame-context.md) for the rest of the frame's fields.
