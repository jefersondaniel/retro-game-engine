+++
title = "Retro Game Engine Documentation"
template = "index.html"
+++

Build a portable 2D game in Rust with one `Game` implementation. Native desktop
and browser runtimes are usable today. The same game-facing API also compiles
through mobile and libretro seams, but those two hosts do not yet provide a
visible or audible runtime.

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
   and builds a minimal game crate for native and wasm.
2. [Concepts](/concepts/) follows the path from lifecycle and input through
   loading, retained rendering, audio, and resource cleanup.
3. [Examples](/examples/) runs the real workspace examples and shows their
   shared source.
4. [Advanced](/advanced/) explains custom pipelines, performance, portability,
   and the limits of the current implementation.

## Implemented Host Status

| Target | Current implementation |
|---|---|
| Native desktop | Visible rendering, filesystem loading, keyboard/controller/pointer input, and audio output |
| WebAssembly | WebGL gallery artifacts, browser input, asset fetching, and WebAudio |
| Mobile | Shared API and compile seam only |
| Libretro | Shared API and compile seam only |

The API is designed for all four targets; the status table says which host
runtimes are implemented. Runtime test evidence is recorded separately from
build support.
