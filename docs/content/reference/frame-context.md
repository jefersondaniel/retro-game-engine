+++
title = "FrameContext"
[extra]
generated_by = "docs-generator"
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

<a id="api-engine-3a-3aFrameContext"></a>

## API: `engine::FrameContext`

```rust
struct FrameContext<'a>
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L106)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::FrameContext::field::assets](#api-engine-3a-3aFrameContext-3a-3afield-3a-3aassets) | <code>assets: &amp;'a mut engine::Assets</code> | Mutable asset owner for submitting loads, checking pure-data readiness and releasing generic/binary entries. Retain returned handles, not this borrowed facade. |
| [engine::FrameContext::field::audio](#api-engine-3a-3aFrameContext-3a-3afield-3a-3aaudio) | <code>audio: &amp;'a mut engine::Audio</code> | Mutable direct-call audio facade. Sound resources and individual playback handles have different lifetimes; loading can remain pending after a play request. |
| [engine::FrameContext::field::available_heap_bytes](#api-engine-3a-3aFrameContext-3a-3afield-3a-3aavailable-5fheap-5fbytes) | <code>available_heap_bytes: core::option::Option&lt;u64&gt;</code> | How many bytes of memory the game could allocate when it was built, on a host whose memory for that has a fixed size; `None` elsewhere. It is the same in every call, for planning caches and what to load, and leaves nothing aside: keep some for what the plan does not count. Images on the GPU are not part of it. |
| [engine::FrameContext::field::dt](#api-engine-3a-3aFrameContext-3a-3afield-3a-3adt) | <code>dt: core::time::Duration</code> | Frame step, capped at `host::MAX_FRAME_DT`. Variable-rate hosts reset after a hidden or suspended gap. The first game frame can have a nonzero step in a browser while startup waits for storage. Fixed-rate hosts supply their fixed step from the first frame. |
| [engine::FrameContext::field::focused](#api-engine-3a-3aFrameContext-3a-3afield-3a-3afocused) | <code>focused: bool</code> | True while the game's window or page has focus and is visible. Libretro is always focused. The engine never pauses on focus loss; the game decides. |
| [engine::FrameContext::field::frame](#api-engine-3a-3aFrameContext-3a-3afield-3a-3aframe) | <code>frame: u64</code> | Host frame counter for this callback. It identifies runtime progression, not a serialized simulation tick or deterministic replay contract. |
| [engine::FrameContext::field::host_effects](#api-engine-3a-3aFrameContext-3a-3afield-3a-3ahost-5feffects) | <code>host_effects: &amp;'a mut alloc::vec::Vec&lt;engine::HostEffect&gt;</code> | Requests emitted during `frame` or `on_graphics_reset` for the host to apply. Requests emitted during `new` are not supported; use `GameConfig` for initial configuration and return an error to reject startup. |
| [engine::FrameContext::field::input](#api-engine-3a-3aFrameContext-3a-3afield-3a-3ainput) | <code>input: &amp;'a engine::SampledInputs</code> | Immutable input sampled before this callback: system, players, pointer, actions, keyboard and controllers, with separate control_events and device_events lists. A viewport or binding change now affects later samples, not this value. |
| [engine::FrameContext::field::input_bindings](#api-engine-3a-3aFrameContext-3a-3afield-3a-3ainput-5fbindings) | <code>input_bindings: &amp;'a mut engine::InputBindings</code> | Keyboard bindings and controller assignment; changes apply from the next frame's input. |
| [engine::FrameContext::field::render_stats](#api-engine-3a-3aFrameContext-3a-3afield-3a-3arender-5fstats) | <code>render_stats: engine::RenderStats</code> | Read-only observations from the previous host render attempt. Skipped output may report zero; these fields do not control batching. |
| [engine::FrameContext::field::renderer](#api-engine-3a-3aFrameContext-3a-3afield-3a-3arenderer) | <code>renderer: &amp;'a mut engine::Renderer</code> | Mutable retained renderer owner. Create resources/items once and patch them as game state changes; host extraction occurs outside the callback. |
| [engine::FrameContext::field::rumble](#api-engine-3a-3aFrameContext-3a-3afield-3a-3arumble) | <code>rumble: &amp;'a mut engine::Rumble</code> | Controller rumble requests, applied after the frame; the last request for a slot in a frame wins. |
| [engine::FrameContext::field::storage](#api-engine-3a-3aFrameContext-3a-3afield-3a-3astorage) | <code>storage: &amp;'a mut engine::Storage</code> | Saved game data, loaded before `Game::new`. |
| [engine::FrameContext::field::time](#api-engine-3a-3aFrameContext-3a-3afield-3a-3atime) | <code>time: engine::FrameTime</code> | Monotonic and wall-clock time, and how the host paces frames. |
| [engine::FrameContext::field::workers](#api-engine-3a-3aFrameContext-3a-3afield-3a-3aworkers) | <code>workers: &amp;'a mut engine::Workers</code> | Background workers registered in `Game::workers`. |

<a id="api-engine-3a-3aFrameContext-3a-3afield-3a-3aassets"></a>

#### `engine::FrameContext::field::assets`

```rust
assets: &'a mut engine::Assets
```

Mutable asset owner for submitting loads, checking pure-data readiness and releasing generic/binary entries. Retain returned handles, not this borrowed facade.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L133)

<a id="api-engine-3a-3aFrameContext-3a-3afield-3a-3aaudio"></a>

#### `engine::FrameContext::field::audio`

```rust
audio: &'a mut engine::Audio
```

Mutable direct-call audio facade. Sound resources and individual playback handles have different lifetimes; loading can remain pending after a play request.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L135)

<a id="api-engine-3a-3aFrameContext-3a-3afield-3a-3aavailable-5fheap-5fbytes"></a>

#### `engine::FrameContext::field::available_heap_bytes`

```rust
available_heap_bytes: core::option::Option<u64>
```

How many bytes of memory the game could allocate when it was built, on a
host whose memory for that has a fixed size; `None` elsewhere. It is
the same in every call, for planning caches and what to load, and leaves
nothing aside: keep some for what the plan does not count. Images on the
GPU are not part of it.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L124)

<a id="api-engine-3a-3aFrameContext-3a-3afield-3a-3adt"></a>

#### `engine::FrameContext::field::dt`

```rust
dt: core::time::Duration
```

Frame step, capped at `host::MAX_FRAME_DT`. Variable-rate hosts
reset after a hidden or suspended gap. The first game frame can
have a nonzero step in a browser while startup waits for storage.
Fixed-rate hosts supply their fixed step from the first frame.

Frame step capped at 250 ms. Variable-rate hosts reset it after a hidden or suspended gap. Libretro supplies 1/60 second on every frame. Convert it explicitly to seconds for velocity integration; implement any fixed-step accumulator in game code.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L112)

<a id="api-engine-3a-3aFrameContext-3a-3afield-3a-3afocused"></a>

#### `engine::FrameContext::field::focused`

```rust
focused: bool
```

True while the game's window or page has focus and is visible.
Libretro is always focused. The engine never pauses on focus loss;
the game decides.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L118)

<a id="api-engine-3a-3aFrameContext-3a-3afield-3a-3aframe"></a>

#### `engine::FrameContext::field::frame`

```rust
frame: u64
```

Host frame counter for this callback. It identifies runtime progression, not a serialized simulation tick or deterministic replay contract.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L107)

<a id="api-engine-3a-3aFrameContext-3a-3afield-3a-3ahost-5feffects"></a>

#### `engine::FrameContext::field::host_effects`

```rust
host_effects: &'a mut alloc::vec::Vec<engine::HostEffect>
```

Requests emitted during `frame` or `on_graphics_reset` for the host to
apply. Requests emitted during `new` are not supported; use `GameConfig`
for initial configuration and return an error to reject startup.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L143)

<a id="api-engine-3a-3aFrameContext-3a-3afield-3a-3ainput"></a>

#### `engine::FrameContext::field::input`

```rust
input: &'a engine::SampledInputs
```

Immutable input sampled before this callback: system, players, pointer, actions, keyboard and controllers, with separate control_events and device_events lists. A viewport or binding change now affects later samples, not this value.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L125)

<a id="api-engine-3a-3aFrameContext-3a-3afield-3a-3ainput-5fbindings"></a>

#### `engine::FrameContext::field::input_bindings`

```rust
input_bindings: &'a mut engine::InputBindings
```

Keyboard bindings and controller assignment; changes apply from the
next frame's input.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L128)

<a id="api-engine-3a-3aFrameContext-3a-3afield-3a-3arender-5fstats"></a>

#### `engine::FrameContext::field::render_stats`

```rust
render_stats: engine::RenderStats
```

Read-only observations from the previous host render attempt. Skipped output may report zero; these fields do not control batching.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L132)

<a id="api-engine-3a-3aFrameContext-3a-3afield-3a-3arenderer"></a>

#### `engine::FrameContext::field::renderer`

```rust
renderer: &'a mut engine::Renderer
```

Mutable retained renderer owner. Create resources/items once and patch them as game state changes; host extraction occurs outside the callback.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L134)

<a id="api-engine-3a-3aFrameContext-3a-3afield-3a-3arumble"></a>

#### `engine::FrameContext::field::rumble`

```rust
rumble: &'a mut engine::Rumble
```

Controller rumble requests, applied after the frame; the last request
for a slot in a frame wins.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L131)

<a id="api-engine-3a-3aFrameContext-3a-3afield-3a-3astorage"></a>

#### `engine::FrameContext::field::storage`

```rust
storage: &'a mut engine::Storage
```

Saved game data, loaded before `Game::new`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L137)

<a id="api-engine-3a-3aFrameContext-3a-3afield-3a-3atime"></a>

#### `engine::FrameContext::field::time`

```rust
time: engine::FrameTime
```

Monotonic and wall-clock time, and how the host paces frames.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L114)

<a id="api-engine-3a-3aFrameContext-3a-3afield-3a-3aworkers"></a>

#### `engine::FrameContext::field::workers`

```rust
workers: &'a mut engine::Workers
```

Background workers registered in `Game::workers`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L139)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl<'a> !core::marker::Send for engine::FrameContext<'a>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl<'a> !core::marker::Sync for engine::FrameContext<'a>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl<'a> !core::panic::RefUnwindSafe for engine::FrameContext<'a>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl<'a> !core::panic::UnwindSafe for engine::FrameContext<'a>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl<'a> core::fmt::Debug for engine::FrameContext<'a>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl<'a> core::marker::Unpin for engine::FrameContext<'a>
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

Related types: [Game](@/reference/game.md), [GameConfig](@/reference/game-config.md), [HostEffect](@/reference/host-effect.md).

[Game lifecycle](@/concepts/game-lifecycle.md) explains callback ordering. [Quick Start](@/quick-start/_index.md) supplies the runnable host wrappers.
