+++
title = "SampledInputs"
[extra]
generated_by = "docs-generator"
+++

Read the current input through `ctx.input`. The snapshot has player and
system buttons, pointer state, named actions, keyboard keys and controller
slots. Read `control_events()` for changes to player and system buttons,
and `device_events()` for keys, pad buttons and connections. There is no
text-entry query.

The game receives an immutable view. Repeated reads in one callback see the same sample and do not consume edges. The host updates the underlying state between callbacks. An unavailable controller produces an empty state in its configured slot rather than changing player identities. To change which keys or pads drive players, use `ctx.input_bindings`.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: sampled_inputs -->

```rust
pub fn sampled_inputs(ctx: &FrameContext<'_>) -> bool {
    let moving_right = ctx.input.players().p1().right().is_down();
    let back_pressed = ctx.input.system().back().pressed();
    moving_right && !back_pressed
}
```
<!-- END COMPILED: sampled_inputs -->

Configure inputs in `Game::config`, then read them here. Host-writing methods are listed separately from game operations; ordinary game code should not construct or mutate its own replacement host snapshot.

<a id="api-engine-3a-3aSampledInputs"></a>

## API: `engine::SampledInputs`

```rust
struct SampledInputs
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L20)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::SampledInputs::action](#api-engine-3a-3aSampledInputs-3a-3aaction) | <code>fn action(&amp;self, name: &amp;str) -&gt; engine::ButtonState</code> | Read the resolved state of a configured action name. Unknown names return an empty ButtonState; several bindings can contribute to one action. |
| [engine::SampledInputs::capabilities](#api-engine-3a-3aSampledInputs-3a-3acapabilities) | <code>fn capabilities(&amp;self) -&gt; engine::InputCapabilities</code> | What this host's input offers, such as whether it has a keyboard. |
| [engine::SampledInputs::control_events](#api-engine-3a-3aSampledInputs-3a-3acontrol-5fevents) | <code>fn control_events(&amp;self) -&gt; &amp;[engine::ControlEvent]</code> | Player and system button changes since the previous frame, oldest first, whatever key or pad moved them. Read these for gameplay and menus when order or timing within a frame matters (button sequences, a fixed tick). A tap appears as a press and a release when the host observes both and the event list has room. |
| [engine::SampledInputs::control_events_overflowed](#api-engine-3a-3aSampledInputs-3a-3acontrol-5fevents-5foverflowed) | <code>fn control_events_overflowed(&amp;self) -&gt; bool</code> | True when more than [`MAX_INPUT_EVENTS`](@/reference/input-event.md#api-engine-3a-3aMAX-5fINPUT-5fEVENTS) player and system events happened since the previous frame and [`control_events`](@/reference/sampled-inputs.md#api-engine-3a-3aSampledInputs-3a-3acontrol-5fevents) was cut short. |
| [engine::SampledInputs::controllers](#api-engine-3a-3aSampledInputs-3a-3acontrollers) | <code>fn controllers(&amp;self) -&gt; &amp;engine::ControllerSet</code> | Every controller slot, with raw buttons and sticks. |
| [engine::SampledInputs::device_events](#api-engine-3a-3aSampledInputs-3a-3adevice-5fevents) | <code>fn device_events(&amp;self) -&gt; &amp;[engine::DeviceEvent]</code> | Physical key and controller changes since the previous frame, oldest first, before any binding: keys, pad buttons, and pads connecting or leaving. Read these for controls screens and developer shortcuts, where the device matters rather than the player. |
| [engine::SampledInputs::device_events_overflowed](#api-engine-3a-3aSampledInputs-3a-3adevice-5fevents-5foverflowed) | <code>fn device_events_overflowed(&amp;self) -&gt; bool</code> | True when more than [`MAX_INPUT_EVENTS`](@/reference/input-event.md#api-engine-3a-3aMAX-5fINPUT-5fEVENTS) device events happened since the previous frame and [`device_events`](@/reference/sampled-inputs.md#api-engine-3a-3aSampledInputs-3a-3adevice-5fevents) was cut short. |
| [engine::SampledInputs::keyboard](#api-engine-3a-3aSampledInputs-3a-3akeyboard) | <code>fn keyboard(&amp;self) -&gt; &amp;engine::KeyboardSnapshot</code> | Every keyboard key, bound or not. |
| [engine::SampledInputs::players](#api-engine-3a-3aSampledInputs-3a-3aplayers) | <code>fn players(&amp;self) -&gt; &amp;engine::PlayerInputSet</code> | Borrow all configured logical player slots. Slot presence does not prove a controller is connected. |
| [engine::SampledInputs::pointer](#api-engine-3a-3aSampledInputs-3a-3apointer) | <code>fn pointer(&amp;self) -&gt; &amp;engine::PointerInputSnapshot</code> | Borrow the current primary pointer snapshot in logical game coordinates. Check its optional position before hit testing. |
| [engine::SampledInputs::sample_time](#api-engine-3a-3aSampledInputs-3a-3asample-5ftime) | <code>fn sample_time(&amp;self) -&gt; core::time::Duration</code> | When the host took this sample, on the clock event times use. Only differences between times are meaningful. |
| [engine::SampledInputs::system](#api-engine-3a-3aSampledInputs-3a-3asystem) | <code>fn system(&amp;self) -&gt; &amp;engine::SystemInputSnapshot</code> | Borrow the system Back/Menu snapshot for this frame. Handling those requests remains game policy. |

<a id="api-engine-3a-3aSampledInputs-3a-3aaction"></a>

#### `engine::SampledInputs::action`

```rust
fn action(&self, name: &str) -> engine::ButtonState
```

Implementation bounds:

```rust
impl engine::SampledInputs
```

Read the resolved state of a configured action name. Unknown names return an empty ButtonState; several bindings can contribute to one action.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L65)

<a id="api-engine-3a-3aSampledInputs-3a-3acapabilities"></a>

#### `engine::SampledInputs::capabilities`

```rust
fn capabilities(&self) -> engine::InputCapabilities
```

Implementation bounds:

```rust
impl engine::SampledInputs
```

What this host's input offers, such as whether it has a keyboard.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L118)

<a id="api-engine-3a-3aSampledInputs-3a-3acontrol-5fevents"></a>

#### `engine::SampledInputs::control_events`

```rust
fn control_events(&self) -> &[engine::ControlEvent]
```

Implementation bounds:

```rust
impl engine::SampledInputs
```

Player and system button changes since the previous frame, oldest
first, whatever key or pad moved them. Read these for gameplay and
menus when order or timing within a frame matters (button
sequences, a fixed tick). A tap appears as a press and a release
when the host observes both and the event list has room.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L84)

<a id="api-engine-3a-3aSampledInputs-3a-3acontrol-5fevents-5foverflowed"></a>

#### `engine::SampledInputs::control_events_overflowed`

```rust
fn control_events_overflowed(&self) -> bool
```

Implementation bounds:

```rust
impl engine::SampledInputs
```

True when more than [`MAX_INPUT_EVENTS`](@/reference/input-event.md#api-engine-3a-3aMAX-5fINPUT-5fEVENTS)
player and system events happened since the previous frame and
[`control_events`](@/reference/sampled-inputs.md#api-engine-3a-3aSampledInputs-3a-3acontrol-5fevents) was cut short.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L91)

<a id="api-engine-3a-3aSampledInputs-3a-3acontrollers"></a>

#### `engine::SampledInputs::controllers`

```rust
fn controllers(&self) -> &engine::ControllerSet
```

Implementation bounds:

```rust
impl engine::SampledInputs
```

Every controller slot, with raw buttons and sticks.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L75)

<a id="api-engine-3a-3aSampledInputs-3a-3adevice-5fevents"></a>

#### `engine::SampledInputs::device_events`

```rust
fn device_events(&self) -> &[engine::DeviceEvent]
```

Implementation bounds:

```rust
impl engine::SampledInputs
```

Physical key and controller changes since the previous frame,
oldest first, before any binding: keys, pad buttons, and pads
connecting or leaving. Read these for controls screens and
developer shortcuts, where the device matters rather than the
player.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L100)

<a id="api-engine-3a-3aSampledInputs-3a-3adevice-5fevents-5foverflowed"></a>

#### `engine::SampledInputs::device_events_overflowed`

```rust
fn device_events_overflowed(&self) -> bool
```

Implementation bounds:

```rust
impl engine::SampledInputs
```

True when more than [`MAX_INPUT_EVENTS`](@/reference/input-event.md#api-engine-3a-3aMAX-5fINPUT-5fEVENTS)
device events happened since the previous frame and
[`device_events`](@/reference/sampled-inputs.md#api-engine-3a-3aSampledInputs-3a-3adevice-5fevents) was cut short.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L107)

<a id="api-engine-3a-3aSampledInputs-3a-3akeyboard"></a>

#### `engine::SampledInputs::keyboard`

```rust
fn keyboard(&self) -> &engine::KeyboardSnapshot
```

Implementation bounds:

```rust
impl engine::SampledInputs
```

Every keyboard key, bound or not.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L70)

<a id="api-engine-3a-3aSampledInputs-3a-3aplayers"></a>

#### `engine::SampledInputs::players`

```rust
fn players(&self) -> &engine::PlayerInputSet
```

Implementation bounds:

```rust
impl engine::SampledInputs
```

Borrow all configured logical player slots. Slot presence does not prove a controller is connected.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L57)

<a id="api-engine-3a-3aSampledInputs-3a-3apointer"></a>

#### `engine::SampledInputs::pointer`

```rust
fn pointer(&self) -> &engine::PointerInputSnapshot
```

Implementation bounds:

```rust
impl engine::SampledInputs
```

Borrow the current primary pointer snapshot in logical game coordinates. Check its optional position before hit testing.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L61)

<a id="api-engine-3a-3aSampledInputs-3a-3asample-5ftime"></a>

#### `engine::SampledInputs::sample_time`

```rust
fn sample_time(&self) -> core::time::Duration
```

Implementation bounds:

```rust
impl engine::SampledInputs
```

When the host took this sample, on the clock event times use. Only
differences between times are meaningful.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L113)

<a id="api-engine-3a-3aSampledInputs-3a-3asystem"></a>

#### `engine::SampledInputs::system`

```rust
fn system(&self) -> &engine::SystemInputSnapshot
```

Implementation bounds:

```rust
impl engine::SampledInputs
```

Borrow the system Back/Menu snapshot for this frame. Handling those requests remains game policy.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L53)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::SampledInputs::impl::core::default::Default::default](#api-engine-3a-3aSampledInputs-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault) | <code>fn default() -&gt; Self</code> | Implementation of [core::default::Default](https://doc.rust-lang.org/stable/core/default/trait.Default.html). |

<a id="api-engine-3a-3aSampledInputs-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault"></a>

#### `engine::SampledInputs::impl::core::default::Default::default`

```rust
fn default() -> Self
```

Implementation bounds:

```rust
impl core::default::Default for engine::SampledInputs
```



[Trait documentation: `core::default::Default`](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L124)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::SampledInputs
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::SampledInputs
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::SampledInputs
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::SampledInputs
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::SampledInputs
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::SampledInputs
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::SampledInputs
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::SampledInputs
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::SampledInputs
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



## Learn More

Read the [input guide](@/concepts/input.md) for the complete workflow. Follow [Move a character](@/tutorials/move-a-sprite.md) to connect input to retained graphics.
