+++
title = "Game"
[extra]
generated_by = "docs-generator"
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
| [engine::Game::config](#api-engine-3a-3aGame-3a-3aconfig) | <code>fn config() -&gt; engine::GameConfig</code> | Choose initial settings before any frame context exists. The default uses `GameConfig::default()`. |
| [engine::Game::frame](#api-engine-3a-3aGame-3a-3aframe) | <code>fn frame(&amp;mut self, ctx: &amp;mut engine::FrameContext&lt;'_&gt;) -&gt; engine::Result&lt;()&gt;</code> | Read the current input, advance the rules and update the scene. Return `Ok(())` while waiting for a load. An error ends normal play. |
| [engine::Game::loaders](#api-engine-3a-3aGame-3a-3aloaders) | <code>fn loaders() -&gt; alloc::vec::Vec&lt;engine::BoxedLoader&gt;</code> | Register loaders for custom file formats before `new` asks for files. Registering the same extension and output type twice rejects startup. |
| [engine::Game::new](#api-engine-3a-3aGame-3a-3anew) | <code>fn new(ctx: &amp;mut engine::FrameContext&lt;'_&gt;) -&gt; engine::Result&lt;Self&gt;</code> | Build one game instance. Request files, create items and keep the handles you need. Return an error if startup cannot continue. Host requests here are unsupported. |
| [engine::Game::on_graphics_reset](#api-engine-3a-3aGame-3a-3aon-5fgraphics-5freset) | <code>fn on_graphics_reset(&amp;mut self, _ctx: &amp;mut engine::FrameContext&lt;'_&gt;) -&gt; engine::Result&lt;()&gt;</code> | React after the host rebuilds graphics. The renderer keeps your scene. Leave the default in place unless your game needs extra work after a reset. |
| [engine::Game::storage](#api-engine-3a-3aGame-3a-3astorage) | <code>fn storage() -&gt; core::option::Option&lt;alloc::boxed::Box&lt;dyn engine::StorageBackend&gt;&gt;</code> | Where saved data lives. `None` uses the host default: files in the user's data directory on desktop, the frontend save directory on libretro, and IndexedDB in the browser. |
| [engine::Game::workers](#api-engine-3a-3aGame-3a-3aworkers) | <code>fn workers(_registry: &amp;mut engine::WorkerRegistry)</code> | Workers and jobs this game can start through `ctx.workers`. Every host builds workers from this list, including a Web Worker that runs its own copy of the game, so keep it free of side effects. |

<a id="api-engine-3a-3aGame-3a-3aconfig"></a>

#### `engine::Game::config`

```rust
fn config() -> engine::GameConfig
```

Choose initial settings before any frame context exists. The default uses `GameConfig::default()`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L22)

<a id="api-engine-3a-3aGame-3a-3aframe"></a>

#### `engine::Game::frame`

```rust
fn frame(&mut self, ctx: &mut engine::FrameContext<'_>) -> engine::Result<()>
```

Read the current input, advance the rules and update the scene. Return `Ok(())` while waiting for a load. An error ends normal play.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L44)

<a id="api-engine-3a-3aGame-3a-3aloaders"></a>

#### `engine::Game::loaders`

```rust
fn loaders() -> alloc::vec::Vec<engine::BoxedLoader>
```

Register loaders for custom file formats before `new` asks for files. Registering the same extension and output type twice rejects startup.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L26)

<a id="api-engine-3a-3aGame-3a-3anew"></a>

#### `engine::Game::new`

```rust
fn new(ctx: &mut engine::FrameContext<'_>) -> engine::Result<Self>
```

Build one game instance. Request files, create items and keep the handles you need. Return an error if startup cannot continue. Host requests here are unsupported.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L42)

<a id="api-engine-3a-3aGame-3a-3aon-5fgraphics-5freset"></a>

#### `engine::Game::on_graphics_reset`

```rust
fn on_graphics_reset(&mut self, _ctx: &mut engine::FrameContext<'_>) -> engine::Result<()>
```

React after the host rebuilds graphics. The renderer keeps your scene. Leave the default in place unless your game needs extra work after a reset.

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
