+++
title = "Game"
+++

`Game` is the portable entry point for your game's state and rules. Implement it once and let a host runner provide the event loop, rendering device, input sampling and asset transport. The trait deliberately has one frame callback: fixed simulation ticks and scene transitions remain game policy.

Configuration and loader registration happen before construction. Use `new` to reserve resources, `frame` to advance state and mutate retained items, and `on_graphics_reset` only for additional game-side reassertion after host recovery.

## Use it

This minimal implementation declares startup resolution and requests quit from a sampled system button. Import `engine::prelude::*`; the host invokes these callbacks.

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

<!-- API: engine::Game -->

## Continue

Related types: [GameConfig](@/reference/game-config.md), [FrameContext](@/reference/frame-context.md), [HostEffect](@/reference/host-effect.md).

[Game lifecycle](@/concepts/game-lifecycle.md) explains callback ordering. [Quick Start](@/quick-start/_index.md) supplies the runnable host wrappers.
