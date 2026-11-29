+++
title = "Game"
[extra]
generated_by = "docs-generator"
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

<a id="api-engine-3a-3aGame"></a>

## API: `engine::Game`

```rust
trait Game: core::marker::Sized + 'static
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L21)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::Game::config](#api-engine-3a-3aGame-3a-3aconfig) | <code>fn config() -&gt; engine::GameConfig</code> | Declares startup title, logical viewport, audio and input before subsystem construction. Override selected defaults rather than sending configuration effects from new. |
| [engine::Game::frame](#api-engine-3a-3aGame-3a-3aframe) | <code>fn frame(&amp;mut self, ctx: &amp;mut engine::FrameContext&lt;'_&gt;) -&gt; engine::Result&lt;()&gt;</code> | Advances game state from the sampled input and elapsed dt, then mutates retained presentation. The callback is synchronous; request loads instead of doing host I/O or expensive parsing here. |
| [engine::Game::loaders](#api-engine-3a-3aGame-3a-3aloaders) | <code>fn loaders() -&gt; alloc::vec::Vec&lt;engine::BoxedLoader&gt;</code> | Returns application format loaders to register before new submits assets. Duplicate extension/output registrations reject startup instead of overriding formats by order. |
| [engine::Game::new](#api-engine-3a-3aGame-3a-3anew) | <code>fn new(ctx: &amp;mut engine::FrameContext&lt;'_&gt;) -&gt; engine::Result&lt;Self&gt;</code> | Constructs game state once with initialized facade services. Reserve assets and retain resource IDs here; return an error to reject startup. Host effects emitted here are unsupported. |
| [engine::Game::on_graphics_reset](#api-engine-3a-3aGame-3a-3aon-5fgraphics-5freset) | <code>fn on_graphics_reset(&amp;mut self, _ctx: &amp;mut engine::FrameContext&lt;'_&gt;) -&gt; engine::Result&lt;()&gt;</code> | Reasserts extra game-side state after host graphics recovery. Framework CPU mirrors support resource reconstruction; this hook is not a request to create a GPU context yourself. |
| [engine::Game::storage](#api-engine-3a-3aGame-3a-3astorage) | <code>fn storage() -&gt; core::option::Option&lt;alloc::boxed::Box&lt;dyn engine::StorageBackend&gt;&gt;</code> | Where saved data lives. `None` uses the host default: files in the user's data directory on desktop, the frontend save directory on libretro, and IndexedDB in the browser. |
| [engine::Game::workers](#api-engine-3a-3aGame-3a-3aworkers) | <code>fn workers(_registry: &amp;mut engine::WorkerRegistry)</code> | Workers and jobs this game can start through `ctx.workers`. Every host builds workers from this list, including a Web Worker that runs its own copy of the game, so keep it free of side effects. |

<a id="api-engine-3a-3aGame-3a-3aconfig"></a>

#### `engine::Game::config`

```rust
fn config() -> engine::GameConfig
```

Declares startup title, logical viewport, audio and input before subsystem construction. Override selected defaults rather than sending configuration effects from new.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L22)

<a id="api-engine-3a-3aGame-3a-3aframe"></a>

#### `engine::Game::frame`

```rust
fn frame(&mut self, ctx: &mut engine::FrameContext<'_>) -> engine::Result<()>
```

Advances game state from the sampled input and elapsed dt, then mutates retained presentation. The callback is synchronous; request loads instead of doing host I/O or expensive parsing here.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L44)

<a id="api-engine-3a-3aGame-3a-3aloaders"></a>

#### `engine::Game::loaders`

```rust
fn loaders() -> alloc::vec::Vec<engine::BoxedLoader>
```

Returns application format loaders to register before new submits assets. Duplicate extension/output registrations reject startup instead of overriding formats by order.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L26)

<a id="api-engine-3a-3aGame-3a-3anew"></a>

#### `engine::Game::new`

```rust
fn new(ctx: &mut engine::FrameContext<'_>) -> engine::Result<Self>
```

Constructs game state once with initialized facade services. Reserve assets and retain resource IDs here; return an error to reject startup. Host effects emitted here are unsupported.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L42)

<a id="api-engine-3a-3aGame-3a-3aon-5fgraphics-5freset"></a>

#### `engine::Game::on_graphics_reset`

```rust
fn on_graphics_reset(&mut self, _ctx: &mut engine::FrameContext<'_>) -> engine::Result<()>
```

Reasserts extra game-side state after host graphics recovery. Framework CPU mirrors support resource reconstruction; this hook is not a request to create a GPU context yourself.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L46)

<a id="api-engine-3a-3aGame-3a-3astorage"></a>

#### `engine::Game::storage`

```rust
fn storage() -> core::option::Option<alloc::boxed::Box<dyn engine::StorageBackend>>
```

Where saved data lives. `None` uses the host default: files in the
user's data directory on desktop, the frontend save directory on
libretro, and IndexedDB in the browser.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L33)

<a id="api-engine-3a-3aGame-3a-3aworkers"></a>

#### `engine::Game::workers`

```rust
fn workers(_registry: &mut engine::WorkerRegistry)
```

Workers and jobs this game can start through `ctx.workers`. Every
host builds workers from this list, including a Web Worker that runs
its own copy of the game, so keep it free of side effects.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L40)



## Continue

Related types: [GameConfig](@/reference/game-config.md), [FrameContext](@/reference/frame-context.md), [HostEffect](@/reference/host-effect.md).

[Game lifecycle](@/concepts/game-lifecycle.md) explains callback ordering. [Quick Start](@/quick-start/_index.md) supplies the runnable host wrappers.
