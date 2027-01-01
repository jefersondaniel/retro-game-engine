+++
title = "FrameContext"
[extra]
generated_by = "docs-generator"
+++

The host lends `ctx` to `new`, `frame` and `on_graphics_reset`. A
helper that only reads time or checks a font can take `&FrameContext<'_>`.
Give it `&mut FrameContext<'_>` if it also needs to change the label.

The game owns its timer and the IDs it keeps between calls. The
renderer owns the items. Save the label's `ItemId` so you can update
it through the next call's `ctx.renderer`.

## Use it

This method comes from the [complete clock](@/concepts/game-lifecycle.md#a-complete-small-game).
It checks the font even on unfocused frames. The timer only runs when
the font is ready and the game has focus.

<!-- BEGIN COMPILED: clock-frame -->

```rust
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> engine::Result<()> {
        if !font_ready(ctx, self.font)? || !ctx.focused {
            return Ok(());
        }

        let before = self.elapsed.as_secs();
        if ctx.input.players().p1().start().pressed() {
            self.elapsed = Duration::ZERO;
            engine::log::info!("Clock reset on frame {}", ctx.frame);
        } else {
            self.elapsed += ctx.dt;
        }

        let seconds = self.elapsed.as_secs();
        if seconds != before {
            ctx.renderer
                .update_text(self.label, TextMutation::new().text(format!("{seconds} s")))?;
        }
        Ok(())
    }
```
<!-- END COMPILED: clock-frame -->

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
| [engine::FrameContext::field::assets](#api-engine-3a-3aFrameContext-3a-3afield-3a-3aassets) | <code>assets: &amp;'a mut engine::Assets</code> | Ask for files and keep their handles. Check pictures and fonts through `renderer`, sounds through `audio` and data files through `assets`. |
| [engine::FrameContext::field::audio](#api-engine-3a-3aFrameContext-3a-3afield-3a-3aaudio) | <code>audio: &amp;'a mut engine::Audio</code> | Play sounds and control individual playbacks. Keep a `Sound` to play again and a `PlaybackHandle` to control one instance. |
| [engine::FrameContext::field::available_heap_bytes](#api-engine-3a-3aFrameContext-3a-3afield-3a-3aavailable-5fheap-5fbytes) | <code>available_heap_bytes: core::option::Option&lt;u64&gt;</code> | How many bytes of memory the game could allocate when it was built, on a host whose memory for that has a fixed size; `None` elsewhere. It is the same in every call, for planning caches and what to load, and leaves nothing aside: keep some for what the plan does not count. Images on the GPU are not part of it. |
| [engine::FrameContext::field::dt](#api-engine-3a-3aFrameContext-3a-3afield-3a-3adt) | <code>dt: core::time::Duration</code> | Frame step, capped at `host::MAX_FRAME_DT`. Variable-rate hosts reset after a hidden or suspended gap. The first game frame can have a nonzero step in a browser while startup waits for storage. Fixed-rate hosts supply their fixed step from the first frame. |
| [engine::FrameContext::field::focused](#api-engine-3a-3aFrameContext-3a-3afield-3a-3afocused) | <code>focused: bool</code> | True while the game's window or page has focus and is visible. Libretro is always focused. The engine never pauses on focus loss; the game decides. |
| [engine::FrameContext::field::frame](#api-engine-3a-3aFrameContext-3a-3afield-3a-3aframe) | <code>frame: u64</code> | Number of the game frame, starting at zero. Useful in logs. Construction also uses zero, and a graphics reset can share a frame number. |
| [engine::FrameContext::field::host_effects](#api-engine-3a-3aFrameContext-3a-3afield-3a-3ahost-5feffects) | <code>host_effects: &amp;'a mut alloc::vec::Vec&lt;engine::HostEffect&gt;</code> | Requests emitted during `frame` or `on_graphics_reset` for the host to apply. Requests emitted during `new` are not supported; use `GameConfig` for initial configuration and return an error to reject startup. |
| [engine::FrameContext::field::input](#api-engine-3a-3aFrameContext-3a-3afield-3a-3ainput) | <code>input: &amp;'a engine::SampledInputs</code> | Input sampled for this frame. Changes to bindings or the viewport affect later samples. Read `control_events` and `device_events` for ordered changes. |
| [engine::FrameContext::field::input_bindings](#api-engine-3a-3aFrameContext-3a-3afield-3a-3ainput-5fbindings) | <code>input_bindings: &amp;'a mut engine::InputBindings</code> | Keyboard bindings and controller assignment; changes apply from the next frame's input. |
| [engine::FrameContext::field::render_stats](#api-engine-3a-3aFrameContext-3a-3afield-3a-3arender-5fstats) | <code>render_stats: engine::RenderStats</code> | Numbers from the previous render attempt. Inspect a change on a later frame. Skipped output can leave zero counts. |
| [engine::FrameContext::field::renderer](#api-engine-3a-3aFrameContext-3a-3afield-3a-3arenderer) | <code>renderer: &amp;'a mut engine::Renderer</code> | Create layers and items, then use their IDs to update or remove them. The renderer keeps unchanged items between frames. |
| [engine::FrameContext::field::rumble](#api-engine-3a-3aFrameContext-3a-3afield-3a-3arumble) | <code>rumble: &amp;'a mut engine::Rumble</code> | Controller rumble requests, applied after the frame; the last request for a slot in a frame wins. |
| [engine::FrameContext::field::storage](#api-engine-3a-3aFrameContext-3a-3afield-3a-3astorage) | <code>storage: &amp;'a mut engine::Storage</code> | Saved game data, loaded before `Game::new`. |
| [engine::FrameContext::field::time](#api-engine-3a-3aFrameContext-3a-3afield-3a-3atime) | <code>time: engine::FrameTime</code> | Monotonic and wall-clock time, and how the host paces frames. |
| [engine::FrameContext::field::workers](#api-engine-3a-3aFrameContext-3a-3afield-3a-3aworkers) | <code>workers: &amp;'a mut engine::Workers</code> | Background workers registered in `Game::workers`. |

<a id="api-engine-3a-3aFrameContext-3a-3afield-3a-3aassets"></a>

#### `engine::FrameContext::field::assets`

```rust
assets: &'a mut engine::Assets
```

Ask for files and keep their handles. Check pictures and fonts through `renderer`, sounds through `audio` and data files through `assets`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L133)

<a id="api-engine-3a-3aFrameContext-3a-3afield-3a-3aaudio"></a>

#### `engine::FrameContext::field::audio`

```rust
audio: &'a mut engine::Audio
```

Play sounds and control individual playbacks. Keep a `Sound` to play again and a `PlaybackHandle` to control one instance.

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

Step for movement and timers, capped at 250 ms. Multiply a speed in pixels per second by `dt.as_secs_f32()` to get a distance.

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

Number of the game frame, starting at zero. Useful in logs. Construction also uses zero, and a graphics reset can share a frame number.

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

Input sampled for this frame. Changes to bindings or the viewport affect later samples. Read `control_events` and `device_events` for ordered changes.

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

Numbers from the previous render attempt. Inspect a change on a later frame. Skipped output can leave zero counts.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/game.rs#L132)

<a id="api-engine-3a-3aFrameContext-3a-3afield-3a-3arenderer"></a>

#### `engine::FrameContext::field::renderer`

```rust
renderer: &'a mut engine::Renderer
```

Create layers and items, then use their IDs to update or remove them. The renderer keeps unchanged items between frames.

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

[Time and focus](@/concepts/frame-context.md) explains when a frame
can be skipped. [HostEffect](@/reference/host-effect.md) lists requests
you can send during a frame or a graphics reset.
