# 0037. Frame time, pacing, and focus on `FrameContext`

- Status: Accepted
- Date: 2026-10-31

## Context

`FrameContext` gave games only `dt`, and each host made it differently:
native capped it at 250 ms, the browser did not cap it, and libretro used a
constant 1/60 s. Games could not tell whether frames arrive at a fixed rate
(libretro, where the frontend fast-forwards and steps frames by calling more
often), had no clock (`Instant` and `SystemTime` panic on
`wasm32-unknown-unknown`), and were not told when the window lost focus.
Native desktop also spun its event loop when vsync could not be set.

## Decision

- The engine reports time; it still schedules nothing (principles: no
  framework-owned fixed tick).
- `FrameContext` gains `time: FrameTime` and `focused: bool`.
  - `FrameTime::elapsed()` is monotonic time since startup and is not
    capped.
  - `unix_time()` is the wall clock.
  - `pacing()` is `FramePacing::Fixed { hz }` on libretro (60 Hz, constant
    `dt`) and `FramePacing::Variable` on the other hosts.
- `focused` is false while the window or page is unfocused or hidden, or an
  Android app is paused. Libretro is always focused. The engine releases
  held input on focus loss but never pauses the game.
- One `dt` rule on every host: zero on the first frame and after the game
  was hidden, unfocused, or suspended, and otherwise the elapsed time capped
  at `host::MAX_FRAME_DT` (250 ms). Libretro's constant `dt` is below the
  cap.
- Native desktop relies on vsync. When the swap interval cannot be set, it
  waits until the next interval of the monitor's refresh rate (60 Hz when
  unknown) instead of polling.

## Consequences

- Fixed-step games run one tick per frame under `Fixed` pacing and an
  accumulator under `Variable` pacing. Fast-forward, frame advance, and
  audio sync then work on libretro.
- Hosts and tests that build `FrameContext` must fill the two new fields.
- A browser stall longer than 250 ms now loses time instead of arriving as
  one huge step.
- Not covered yet: a game-selectable vsync or frame-rate cap, and a libretro
  frame rate other than 60 Hz (`SET_SYSTEM_AV_INFO`).
