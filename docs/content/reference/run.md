+++
title = "run!"
[extra]
generated_by = "docs-generator"
+++

`engine::run!` selects a host entry point for one shared `Game` implementation. It keeps native executable startup and library-style host exports outside your game logic; it does not introduce another gameplay callback.

Invoke it with your game type in the shared library and in the thin native launcher as appropriate to the package layout. Desktop launch requires a local `native` feature forwarding to `engine/native`. Other hosts package the same game; a successful compile does not establish a working device runtime.

## Use it

After this Game implementation, use `engine::run!(ReferenceGame);` in your game's entry point. Follow Quick Start for the exact library/native wrapper layout.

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
