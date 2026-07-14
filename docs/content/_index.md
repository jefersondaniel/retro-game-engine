+++
title = "Retro Game Engine Documentation"
template = "index.html"
+++

Build a portable 2D game in Rust with one `Game` implementation. Game code owns
simulation and content policy; the framework owns portable rendering, loading,
input, audio, and resource lifetime; host runners connect those contracts to a
window, browser, mobile application, frontend, or custom platform runtime.

```rust
use engine::prelude::*;

struct MyGame;

impl Game for MyGame {
    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.08, 0.11, 0.18));
        Ok(Self)
    }

    fn frame(&mut self, _ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        Ok(())
    }
}

engine::run!(MyGame);
```

## Start Here

1. [Quick Start](/quick-start/) runs a real example, makes a visible change,
   and builds a minimal game crate.
2. [Engine Model](/concepts/engine-model/) explains what belongs to your game,
   the framework, and a host before introducing individual APIs.
3. [Concepts](/concepts/) follows the path from lifecycle and input through
   loading, retained rendering, audio, and resource cleanup.
4. [Examples](/examples/) runs the real workspace examples and shows their
   shared source.
5. [Advanced](/advanced/) explains fixed-step simulation, content pipelines,
   state reconstruction, performance, and host integration.

## Learn In Layers

The introductory path teaches enough to create a game and reason about one
frame. Concept pages then document each subsystem's ordinary use, ownership,
failure behavior, and cleanup. Advanced pages explain policies deliberately left
to game/helper code: fixed simulation steps, animation state, content archives,
channel replacement, snapshots, and platform packaging.

This separation keeps the framework game-agnostic and platform-agnostic. A
complex game can build rich domain systems above the same small portable API
without turning its formats, simulation rules, or host packaging into framework
requirements.
