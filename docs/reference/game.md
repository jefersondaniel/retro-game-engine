+++
title = "Game"
+++

Implement `Game` on the type that remembers the state of one running
game. The host calls `new` to build that value and `frame` to give it
each turn. Both are required. You can accept the defaults for all
other callbacks.

Use `config` to describe what the host should prepare. In `new` you can
read saved data, request files and create items. Handle input in
`frame`. A graphics reset can arrive before fresh input, so leave
gameplay out of `on_graphics_reset`.

## Use it

With `use engine::prelude::*;`, this implementation sets the background
once and asks to quit when the system Back button is pressed. For a
desktop key, add a [binding](@/concepts/input.md) for
`SystemButton::Back`. The default keyboard bindings are empty.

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
