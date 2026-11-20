+++
title = "GameConfig"
+++

`GameConfig` describes startup intent before any `FrameContext` exists. It carries the title, logical resolution, projection, audio configuration and portable input bindings that the host needs to construct the runtime.

Start from `Default` and override the values your game requires. The defaults are a 640×480 logical resolution with letterbox projection; this resolution describes game coordinates, not a guarantee about physical window pixels. Runtime viewport changes use `Renderer`, not a new configuration object.

## Use it

Return configuration from `Game::config`; the example overrides only the title and logical size.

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

<!-- API: engine::GameConfig -->

`fullscreen` takes a `FullscreenPolicy`. `FullscreenPolicy::WHEN_ASKED`, the
default, makes the game fullscreen only through `HostEffect::SetFullscreen`.
Each kind of device is added on its own:
`FullscreenPolicy::WHEN_ASKED.on_touchscreens()` also enters it at every tap
in a phone's or tablet's browser, as Android and iOS apps always are, and
`.on_televisions()` at every key press, click or tap in a TV's browser (LG
webOS, Samsung Tizen, Android TV, Fire TV and others). A desktop's page stays
windowed (see [HostEffect](/reference/host-effect/)).

<!-- API: engine::FullscreenPolicy -->

## Continue

Related types: [Game](/reference/game/), [FrameContext](/reference/frame-context/), [HostEffect](/reference/host-effect/).

[Game lifecycle](/concepts/game-lifecycle/) explains callback ordering. [Quick Start](/quick-start/) supplies the runnable host wrappers.
