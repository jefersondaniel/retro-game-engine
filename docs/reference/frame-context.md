+++
title = "FrameContext"
+++

`FrameContext` lends a game the current frame's services. It combines elapsed time and immutable sampled input with mutable input bindings and asset, renderer and audio owners. Keep gameplay state and copied resource IDs in your `Game`, rather than trying to retain the borrowed context.

The input snapshot was captured before the callback. `render_stats` describes the previous render attempt; it is not a prediction for this callback's mutations. Emit host effects during frames or reset callbacks, and use `GameConfig` for initial configuration.

`available_heap_bytes` is what the game could allocate when it was built, on a host whose heap has a fixed size, and `None` on every other. It does not change during a run and says nothing about GPU memory: use it to size caches, not to watch them.

## Use it

The same context is available during construction, frame callbacks and reset handling; only frame/reset callbacks support host effects.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-lifecycle -->

```rust
pub struct ReferenceGame;
impl Game for ReferenceGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "Reference",
            internal_resolution: uvec2(320, 180),
            ..GameConfig::default()
        }
    }
    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.1, 0.15, 0.2));
        Ok(Self)
    }
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if ctx.input.system().back().pressed() {
            ctx.host_effects.push(engine::HostEffect::RequestQuit);
        }
        Ok(())
    }
}
```
<!-- END COMPILED: reference-lifecycle -->

<!-- API: engine::FrameContext -->

## Continue

Related types: [Game](@/reference/game.md), [GameConfig](@/reference/game-config.md), [HostEffect](@/reference/host-effect.md).

[Game lifecycle](@/concepts/game-lifecycle.md) explains callback ordering. [Quick Start](@/quick-start/_index.md) supplies the runnable host wrappers.
