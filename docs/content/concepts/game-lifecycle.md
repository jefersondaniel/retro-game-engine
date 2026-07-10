+++
title = "Game Lifecycle"
weight = 10
+++

## Mental Model

Your game is one Rust type that owns gameplay state. The host owns the window or
canvas, event loop, graphics context, loading pump, and audio device. The
`Game` trait is the boundary between them.

This separation is what makes one game module portable. `engine::run!(MyGame)`
selects the available host seam; game code never implements a host adapter.
Native and wasm execute the lifecycle today. Mobile and libretro currently
provide provisional compile-only stubs and do not call `new` or `frame`.

## Lifecycle Order

| Step | Method | What belongs there |
|---|---|---|
| 1 | `Game::config()` | Title, logical resolution, projection, audio format, and portable input declarations |
| 2 | `Game::loaders()` | Game-specific pure asset loaders registered before requests begin |
| 3 | `Game::new(ctx)` | Initial game state, asset requests, layers, sprites, text, meshes, and audio groups |
| 4 | `Game::frame(ctx)` | Read the sampled frame, advance gameplay, and mutate retained engine state |
| Reset only | `Game::on_graphics_reset(ctx)` | Reassert game-owned graphics state that CPU-backed engine resources cannot rebuild themselves |

`config`, `loaders`, and `on_graphics_reset` have defaults. Every game must
implement `new` and `frame`.

```rust
use engine::prelude::*;

struct CounterGame {
    elapsed: f32,
}

impl Game for CounterGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "Counter Game",
            internal_resolution: uvec2(320, 180),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.04, 0.06, 0.10));
        Ok(Self { elapsed: 0.0 })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        self.elapsed += ctx.dt.as_secs_f32();
        Ok(())
    }
}

engine::run!(CounterGame);
```

## Game State And Engine State

Store gameplay values such as positions, health, timers, and screen state in
your `Game` type. Store handles and retained IDs there too, so later frames can
refer to resources created in `new`:

```rust
struct Scene {
    player_position: Vec2,
    player_sprite: ItemId,
    jump_sound: Sound,
}
```

The renderer is retained-mode. Creating a sprite once keeps it present until
you mutate or destroy it; `frame` does not redraw the entire scene from scratch.

## Errors And Reset

All fallible lifecycle methods return `anyhow::Result`. Returning an error hands
it to the host runner with its context instead of panicking inside engine code.
Use `?` on renderer and audio calls so failures remain visible.

Framework resources keep CPU mirrors so ordinary images, text, and geometry are
reset-safe without game-side recreation. Most games therefore leave
`on_graphics_reset` at its default and override it only for extra graphics state
owned outside those resources. Real browser context-loss event integration
remains future host work.

## What The Framework Does Not Schedule

There is one variable-cadence `frame` callback. The framework does not add a
fixed update, deterministic simulation, replay, rollback, or save-state hook.
Games that need a fixed simulation step implement an accumulator in game/helper
code while keeping rendering in `frame`.

**Next:** [FrameContext](/concepts/frame-context/) explains every service and
piece of data passed to the frame callback. The
[clear-color example](/examples/clear-color/) is the smallest complete
lifecycle implementation.
