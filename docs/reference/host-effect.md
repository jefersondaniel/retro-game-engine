+++
title = "HostEffect"
+++

`HostEffect` lets portable game code request host actions without importing a window or browser API. Variants represent intent such as quitting, changing a title or reporting an error; the active host interprets them according to its environment.

Append effects to `FrameContext::host_effects` during `frame` or `on_graphics_reset`. Requests during `new` are unsupported. A request is not a portable guarantee that an operating system or browser can perform the action, especially graphics reset or window resizing.

## Use it

Use a system action to enqueue a quit request. The game remains independent of the host's window lifecycle.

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

<!-- API: engine::HostEffect -->

## Continue

Related types: [Game](/reference/game/), [GameConfig](/reference/game-config/), [FrameContext](/reference/frame-context/).

[Game lifecycle](/concepts/game-lifecycle/) explains callback ordering. [Quick Start](/quick-start/) supplies the runnable host wrappers.
