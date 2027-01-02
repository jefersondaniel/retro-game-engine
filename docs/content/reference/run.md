+++
title = "run!"
[extra]
generated_by = "docs-generator"
+++

`engine::run!` selects a host entry point for one shared `Game` implementation. It keeps native executable startup and library-style host exports outside your game logic; it does not introduce another gameplay callback.

Invoke it with your game type in the shared library and in the thin native launcher as appropriate to the package layout. Desktop launch requires a local `native` feature forwarding to `engine/native`. Other hosts package the same game; a successful compile does not establish a working device runtime.

## Use it

Put `engine::run!` at the top level of your desktop program and pass it the type that implements `Game`.

<!-- BEGIN COMPILED: blank-game -->

```rust
use engine::prelude::*;

pub struct Course;

impl Game for Course {
    fn config() -> GameConfig {
        GameConfig {
            title: "Collect the coins",
            internal_resolution: uvec2(640, 360),
            render_resolution: RenderResolution::Logical,
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.55, 0.78, 0.95));
        Ok(Self)
    }

    fn frame(&mut self, _ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        Ok(())
    }
}

engine::run!(Course);
```
<!-- END COMPILED: blank-game -->

<a id="api-engine-3a-3arun"></a>

## API: `engine::run`

```rust
macro_rules! run {
    ($game:ty) => { ... };
}
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine/src/lib.rs#L28)

Available in the checked configurations: libretro, native, wasm.



## Continue

Related types: [Game](@/reference/game.md), [GameConfig](@/reference/game-config.md), [FrameContext](@/reference/frame-context.md), [HostEffect](@/reference/host-effect.md).

[Game lifecycle](@/concepts/game-lifecycle.md) explains callback ordering. [Quick Start](@/quick-start/_index.md) supplies the runnable host wrappers.
