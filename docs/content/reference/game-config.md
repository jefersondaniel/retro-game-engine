+++
title = "GameConfig"
[extra]
generated_by = "docs-generator"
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

<a id="api-engine-3a-3aGameConfig"></a>

## API: `engine::GameConfig`

```rust
struct GameConfig
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L51)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::GameConfig::field::asset_path_case](#api-engine-3a-3aGameConfig-3a-3afield-3a-3aasset-5fpath-5fcase) | <code>asset_path_case: engine::AssetPathCase</code> | How asset paths match stored names. `Insensitive` suits content authored on Windows. |
| [engine::GameConfig::field::audio](#api-engine-3a-3aGameConfig-3a-3afield-3a-3aaudio) | <code>audio: engine::AudioConfig</code> | Initial sample-rate/channel configuration for software mixers. Graph-based browser audio may choose its own device format. |
| [engine::GameConfig::field::input](#api-engine-3a-3aGameConfig-3a-3afield-3a-3ainput) | <code>input: engine::InputConfig</code> | Portable player, keyboard and action binding configuration validated before input sampling. Define action slots here before querying them in frames. |
| [engine::GameConfig::field::internal_resolution](#api-engine-3a-3aGameConfig-3a-3afield-3a-3ainternal-5fresolution) | <code>internal_resolution: engine::UVec2</code> | Initial logical width and height, defaulting to 640 by 480. This is the game coordinate space, not the physical output size; zero or unsupported dimensions are rejected. |
| [engine::GameConfig::field::present_filter](#api-engine-3a-3aGameConfig-3a-3afield-3a-3apresent-5ffilter) | <code>present_filter: engine::PresentFilter</code> | How hosts scale the offscreen image onto the output; `Renderer::set_present_filter` changes it later. |
| [engine::GameConfig::field::projection](#api-engine-3a-3aGameConfig-3a-3afield-3a-3aprojection) | <code>projection: engine::Projection</code> | How logical content fits physical output; Letterbox is the default. Runtime changes use Renderer::set_logical_viewport. |
| [engine::GameConfig::field::render_resolution](#api-engine-3a-3aGameConfig-3a-3afield-3a-3arender-5fresolution) | <code>render_resolution: engine::RenderResolution</code> | Whether hosts rasterize at the output's resolution or at the logical size; `Renderer::set_render_resolution` changes it later. |
| [engine::GameConfig::field::storage_id](#api-engine-3a-3aGameConfig-3a-3afield-3a-3astorage-5fid) | <code>storage_id: engine::StorageId</code> | Identity for saved data; unset disables `ctx.storage` writes. It also names the game's `user://` directory under libretro. |
| [engine::GameConfig::field::texture_budget](#api-engine-3a-3aGameConfig-3a-3afield-3a-3atexture-5fbudget) | <code>texture_budget: engine::TextureBudget</code> | How much texture data hosts upload per frame and keep on the GPU; `Renderer::set_texture_budget` changes it later. |
| [engine::GameConfig::field::title](#api-engine-3a-3aGameConfig-3a-3afield-3a-3atitle) | <code>title: &amp;'static str</code> | Initial host window/title intent; defaults to retro-game-engine. Its static lifetime permits startup configuration without a runtime allocation. |

<a id="api-engine-3a-3aGameConfig-3a-3afield-3a-3aasset-5fpath-5fcase"></a>

#### `engine::GameConfig::field::asset_path_case`

```rust
asset_path_case: engine::AssetPathCase
```

How asset paths match stored names. `Insensitive` suits content
authored on Windows.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L62)

<a id="api-engine-3a-3aGameConfig-3a-3afield-3a-3aaudio"></a>

#### `engine::GameConfig::field::audio`

```rust
audio: engine::AudioConfig
```

Initial sample-rate/channel configuration for software mixers. Graph-based browser audio may choose its own device format.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L55)

<a id="api-engine-3a-3aGameConfig-3a-3afield-3a-3ainput"></a>

#### `engine::GameConfig::field::input`

```rust
input: engine::InputConfig
```

Portable player, keyboard and action binding configuration validated before input sampling. Define action slots here before querying them in frames.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L56)

<a id="api-engine-3a-3aGameConfig-3a-3afield-3a-3ainternal-5fresolution"></a>

#### `engine::GameConfig::field::internal_resolution`

```rust
internal_resolution: engine::UVec2
```

Initial logical width and height, defaulting to 640 by 480. This is the game coordinate space, not the physical output size; zero or unsupported dimensions are rejected.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L53)

<a id="api-engine-3a-3aGameConfig-3a-3afield-3a-3apresent-5ffilter"></a>

#### `engine::GameConfig::field::present_filter`

```rust
present_filter: engine::PresentFilter
```

How hosts scale the offscreen image onto the output;
`Renderer::set_present_filter` changes it later.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L68)

<a id="api-engine-3a-3aGameConfig-3a-3afield-3a-3aprojection"></a>

#### `engine::GameConfig::field::projection`

```rust
projection: engine::Projection
```

How logical content fits physical output; Letterbox is the default. Runtime changes use Renderer::set_logical_viewport.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L54)

<a id="api-engine-3a-3aGameConfig-3a-3afield-3a-3arender-5fresolution"></a>

#### `engine::GameConfig::field::render_resolution`

```rust
render_resolution: engine::RenderResolution
```

Whether hosts rasterize at the output's resolution or at the
logical size; `Renderer::set_render_resolution` changes it later.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L65)

<a id="api-engine-3a-3aGameConfig-3a-3afield-3a-3astorage-5fid"></a>

#### `engine::GameConfig::field::storage_id`

```rust
storage_id: engine::StorageId
```

Identity for saved data; unset disables `ctx.storage` writes. It
also names the game's `user://` directory under libretro.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L59)

<a id="api-engine-3a-3aGameConfig-3a-3afield-3a-3atexture-5fbudget"></a>

#### `engine::GameConfig::field::texture_budget`

```rust
texture_budget: engine::TextureBudget
```

How much texture data hosts upload per frame and keep on the GPU;
`Renderer::set_texture_budget` changes it later.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L71)

<a id="api-engine-3a-3aGameConfig-3a-3afield-3a-3atitle"></a>

#### `engine::GameConfig::field::title`

```rust
title: &'static str
```

Initial host window/title intent; defaults to retro-game-engine. Its static lifetime permits startup configuration without a runtime allocation.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L52)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::GameConfig::impl::core::default::Default::default](#api-engine-3a-3aGameConfig-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault) | <code>fn default() -&gt; Self</code> | Uses the default title, 640×480 logical size, Letterbox projection and default audio/input configurations. Override startup intent explicitly in Game::config. |

<a id="api-engine-3a-3aGameConfig-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault"></a>

#### `engine::GameConfig::impl::core::default::Default::default`

```rust
fn default() -> Self
```

Implementation bounds:

```rust
impl core::default::Default for engine::GameConfig
```

Uses the default title, 640×480 logical size, Letterbox projection and default audio/input configurations. Override startup intent explicitly in Game::config.

[Trait documentation: `core::default::Default`](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L75)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::GameConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::GameConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::GameConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::GameConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::GameConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::GameConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::GameConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::GameConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::GameConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::GameConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::GameConfig
```

```rust
impl<Q, K> equivalent::Equivalent<K> for Q where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for T where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for T where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for T where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for T where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for T where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for T where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for T where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for T
```

</details>



## Continue

Related types: [Game](/reference/game/), [FrameContext](/reference/frame-context/), [HostEffect](/reference/host-effect/).

[Game lifecycle](/concepts/game-lifecycle/) explains callback ordering. [Quick Start](/quick-start/) supplies the runnable host wrappers.
