+++
title = "Result"
[extra]
generated_by = "docs-generator"
+++

`engine::Result<T>` is the framework's alias for `anyhow::Result<T>`. It allows startup, resource validation and frame work to propagate contextual failures with `?` while preserving concrete errors that callers can downcast.

Use this alias or `anyhow::Result` consistently in game helpers. A successful return does not imply every asynchronous asset or browser media operation has finished; those operations have separate readiness or playback semantics.

## Use it

The lifecycle example uses the equivalent `anyhow::Result` spelling. Return an error from construction when required setup cannot proceed.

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

<a id="api-engine-3a-3aResult"></a>

## API: `engine::Result`

```rust
type Result<T> = anyhow::Result<T>
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L19)

Available in the checked configurations: libretro, native, wasm.



## Continue

Related types: [Game](@/reference/game.md), [GameConfig](@/reference/game-config.md), [FrameContext](@/reference/frame-context.md), [HostEffect](@/reference/host-effect.md).

[Game lifecycle](@/concepts/game-lifecycle.md) explains callback ordering. [Quick Start](@/quick-start/_index.md) supplies the runnable host wrappers.
