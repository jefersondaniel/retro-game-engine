+++
title = "ButtonState"
[extra]
generated_by = "docs-generator"
+++

Distinguish a held button from the frame when it changes. Use `is_down` for continuous movement, `pressed` for a one-time jump or menu selection, and `released` for ending an interaction. Reading a state does not consume it.

Keyboard, controller, player and system buttons retain observed presses and releases between frames. A complete tap can report both while up, and a release followed by a press can report both while down. Pointer buttons compare consecutive samples and can miss a complete tap. Named actions combine their controls and can miss a release and re-press while the action stays down. Edges belong to the delivered frame, not to an independent fixed simulation tick. If your game runs its own fixed-step loop, latch an edge until a simulation step handles it, or read the ordered `ctx.input.control_events()` (player and system buttons) or `ctx.input.device_events()` (keys and pads).

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: button_state -->

```rust
pub fn button_state(ctx: &FrameContext<'_>) -> bool {
    ctx.input.players().p1().a().pressed()
}
```
<!-- END COMPILED: button_state -->

The helper checks one portable player action. For tests or game-side helpers, `from_down_transition(false, true)` produces a pressed/down state without accessing a device.

<a id="api-engine-3a-3aButtonState"></a>

## API: `engine::ButtonState`

```rust
struct ButtonState
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L139)

Available in the checked configurations: libretro, native, wasm.

One control's state this frame. Keyboard, controller, player and
system buttons retain observed edges between frames. Pointer buttons
compare consecutive samples. Named actions combine their controls
and can lose a release and re-press while the action stays down.
Polling can miss a change between samples.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::ButtonState::from_down_transition](#api-engine-3a-3aButtonState-3a-3afrom-5fdown-5ftransition) | <code>const fn from_down_transition(previous_down: bool, current_down: bool) -&gt; Self</code> | Build a state from previous/current held values: false→true is pressed, true→false is released, and an unchanged value has neither edge. Useful for pure input helpers and tests. |
| [engine::ButtonState::is_down](#api-engine-3a-3aButtonState-3a-3ais-5fdown) | <code>fn is_down(self) -&gt; bool</code> | True if this button is down at the current sample. A press followed by a release in the same frame can leave it false. Use for continuous movement. |
| [engine::ButtonState::pressed](#api-engine-3a-3aButtonState-3a-3apressed) | <code>fn pressed(self) -&gt; bool</code> | True only for an up-to-down transition in the delivered sample. Reading does not consume the edge; use for one-time actions. |
| [engine::ButtonState::released](#api-engine-3a-3aButtonState-3a-3areleased) | <code>fn released(self) -&gt; bool</code> | True only for a down-to-up transition in the delivered sample. Reading does not consume the edge; use to end a hold interaction. |

<a id="api-engine-3a-3aButtonState-3a-3afrom-5fdown-5ftransition"></a>

#### `engine::ButtonState::from_down_transition`

```rust
const fn from_down_transition(previous_down: bool, current_down: bool) -> Self
```

Implementation bounds:

```rust
impl engine::ButtonState
```

Build a state from previous/current held values: false→true is pressed, true→false is released, and an unchanged value has neither edge. Useful for pure input helpers and tests.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L146)

<a id="api-engine-3a-3aButtonState-3a-3ais-5fdown"></a>

#### `engine::ButtonState::is_down`

```rust
fn is_down(self) -> bool
```

Implementation bounds:

```rust
impl engine::ButtonState
```

True if this button is down at the current sample. A press followed by a release in the same frame can leave it false. Use for continuous movement.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L154)

<a id="api-engine-3a-3aButtonState-3a-3apressed"></a>

#### `engine::ButtonState::pressed`

```rust
fn pressed(self) -> bool
```

Implementation bounds:

```rust
impl engine::ButtonState
```

True only for an up-to-down transition in the delivered sample. Reading does not consume the edge; use for one-time actions.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L158)

<a id="api-engine-3a-3aButtonState-3a-3areleased"></a>

#### `engine::ButtonState::released`

```rust
fn released(self) -> bool
```

Implementation bounds:

```rust
impl engine::ButtonState
```

True only for a down-to-up transition in the delivered sample. Reading does not consume the edge; use to end a hold interaction.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L162)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::ButtonState
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::ButtonState
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::ButtonState
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::ButtonState
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::ButtonState
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::ButtonState
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::ButtonState
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::ButtonState
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::ButtonState
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::ButtonState
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::ButtonState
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
