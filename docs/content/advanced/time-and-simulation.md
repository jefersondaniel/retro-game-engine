+++
title = "Time And Simulation"
weight = 10
+++

## The Framework Delivers Frames

`Game::frame` is the only recurring callback. `ctx.dt` describes elapsed host
time for that frame; it is not a promise of a fixed rate and the framework does
not decide how many gameplay ticks should occur. This keeps frame cadence and
simulation policy independent.

Variable-step games can update directly from bounded elapsed time. Games that
need stable authored timing, replayable commands, or deterministic ordering can
layer a fixed-step accumulator above the callback.

## Fixed-Step Accumulator

```rust
const TICK: Duration = Duration::from_nanos(16_666_667);
const MAX_STEPS: usize = 4;

self.accumulator += ctx.dt.min(Duration::from_millis(250));
let mut steps = 0;
while self.accumulator >= TICK && steps < MAX_STEPS {
    self.simulate_tick(TICK, &mut self.pending_input)?;
    self.accumulator -= TICK;
    steps += 1;
}
if steps == MAX_STEPS {
    self.accumulator = self.accumulator.min(TICK);
}
```

The catch-up cap prevents an interrupted host from spending an unbounded frame
replaying old time. Whether to discard, clamp, pause, or surface excess backlog
is a game rule and should be tested explicitly.

## Latch Input Edges

Input is sampled once per outer frame. If the accumulator performs zero ticks,
copy `pressed`/`released` edges into game-owned pending input. Consume each edge
on the first later simulation tick while preserving `is_down` for every tick.
Without this latch, a short press can disappear between simulation steps.

For command-heavy games, store compact logical button frames rather than raw
keyboard/controller events. Apply facing, sequence, charge, leniency, replay,
and rollback policy in helper code over that portable history.

## Interpolate Presentation

After fixed simulation, `accumulator / TICK` is a presentation fraction. Keep
previous/current simulation transforms and interpolate retained sprite or layer
positions for smooth output. Do not feed interpolated values back into collision
or authoritative state.

Audio and one-shot effects need the same discipline: emit them when a simulation
event is first committed, not once per rendered interpolation frame.

## Define Determinism Precisely

A fixed tick alone does not guarantee deterministic replay. The game must also
control RNG state, iteration order, floating-point assumptions, content
identity, input consumption, and side-effect timing. Renderer statistics,
wall-clock diagnostics, asset completion order, and backend playback completion
must never influence authoritative simulation.

The framework intentionally leaves replay, rollback, and save formats to game
code. [State Snapshots](/advanced/state-snapshots/) shows how to separate that
authoritative state from reconstructible engine resources.
