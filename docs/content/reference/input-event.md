+++
title = "InputEvent"
[extra]
generated_by = "docs-generator"
+++

`ctx.input.events()` lists what changed since the previous frame, oldest first. Snapshots say what is held now; events say what happened and in which order. Read them when a game runs its own fixed tick at a different rate from the display, or matches button sequences where order and short taps matter, such as fighting-game commands.

Each event has a `sequence` number that grows for the whole run, a host `time`, and a `kind`:

- `Key`, `ControllerButton`, and `ControllerConnected` are raw device changes;
- `Player` and `System` follow the raw change that moved a mapped control, after keyboard bindings, controller assignment, and the default controller mapping.

A tap shorter than a frame appears as a press followed by a release. Event times share a clock with `ctx.input.sample_time()`, so a game can place events between its own ticks; only differences between times are meaningful. Hosts that poll stamp changes with the sample time: browser gamepads use the pad's own timestamp, and libretro uses frame time. A stick crossing the deadzone moves a player direction without a raw button event.

A frame keeps at most `MAX_INPUT_EVENTS` events. Past that the list is cut short, `events_overflowed()` is true, and snapshots stay correct.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: input_event -->

```rust
/// Player 1's presses since the previous frame, oldest first, including taps
/// shorter than a frame.
pub fn p1_presses(ctx: &FrameContext<'_>, history: &mut Vec<PlayerButton>) {
    for event in ctx.input.events() {
        if let InputEventKind::Player {
            player: PlayerId::P1,
            button,
            down: true,
        } = event.kind
        {
            history.push(button);
        }
    }
}
```
<!-- END COMPILED: input_event -->

<a id="api-engine-3a-3aInputEvent"></a>

## API: `engine::InputEvent`

```rust
struct InputEvent
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L19)

Available in the checked configurations: libretro, native, wasm.

One input transition, in the order the host observed it.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::InputEvent::field::kind](#api-engine-3a-3aInputEvent-3a-3afield-3a-3akind) | <code>kind: engine::InputEventKind</code> | What changed. |
| [engine::InputEvent::field::sequence](#api-engine-3a-3aInputEvent-3a-3afield-3a-3asequence) | <code>sequence: u64</code> | Increases by one per event for the whole run, so events from several frames can be merged and still sorted. |
| [engine::InputEvent::field::time](#api-engine-3a-3aInputEvent-3a-3afield-3a-3atime) | <code>time: core::time::Duration</code> | When the host observed it, on the same clock as `ctx.input.sample_time()`. Browser gamepads use the pad's own timestamp and libretro uses frame time, so their changes within one frame share a time. |

<a id="api-engine-3a-3aInputEvent-3a-3afield-3a-3akind"></a>

#### `engine::InputEvent::field::kind`

```rust
kind: engine::InputEventKind
```

What changed.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L29)

<a id="api-engine-3a-3aInputEvent-3a-3afield-3a-3asequence"></a>

#### `engine::InputEvent::field::sequence`

```rust
sequence: u64
```

Increases by one per event for the whole run, so events from several
frames can be merged and still sorted.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L22)

<a id="api-engine-3a-3aInputEvent-3a-3afield-3a-3atime"></a>

#### `engine::InputEvent::field::time`

```rust
time: core::time::Duration
```

When the host observed it, on the same clock as
`ctx.input.sample_time()`. Browser gamepads use the pad's own
timestamp and libretro uses frame time, so their changes within one
frame share a time.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L27)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::InputEvent
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::InputEvent
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::InputEvent
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::InputEvent
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::InputEvent
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::InputEvent
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::InputEvent
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::InputEvent
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::InputEvent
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



<a id="api-engine-3a-3aInputEventKind"></a>

## API: `engine::InputEventKind`

```rust
enum InputEventKind
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L35)

Available in the checked configurations: libretro, native, wasm.

What changed. Raw device events come first; a `Player` or `System` event
follows when the change moves a mapped control.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::InputEventKind::ControllerButton](#api-engine-3a-3aInputEventKind-3a-3aControllerButton) | <code>ControllerButton { slot: engine::ControllerSlot, button: engine::ControllerButton, down: bool }</code> | A controller button went down or up. |
| [engine::InputEventKind::ControllerButton::field::button](#api-engine-3a-3aInputEventKind-3a-3aControllerButton-3a-3afield-3a-3abutton) | <code>button: engine::ControllerButton</code> | The button. |
| [engine::InputEventKind::ControllerButton::field::down](#api-engine-3a-3aInputEventKind-3a-3aControllerButton-3a-3afield-3a-3adown) | <code>down: bool</code> | True when it went down. |
| [engine::InputEventKind::ControllerButton::field::slot](#api-engine-3a-3aInputEventKind-3a-3aControllerButton-3a-3afield-3a-3aslot) | <code>slot: engine::ControllerSlot</code> | The pad's slot. |
| [engine::InputEventKind::ControllerConnected](#api-engine-3a-3aInputEventKind-3a-3aControllerConnected) | <code>ControllerConnected { slot: engine::ControllerSlot, connected: bool }</code> | A pad connected to or left a slot. Its held buttons are released first when it leaves. |
| [engine::InputEventKind::ControllerConnected::field::connected](#api-engine-3a-3aInputEventKind-3a-3aControllerConnected-3a-3afield-3a-3aconnected) | <code>connected: bool</code> | True when a pad arrived. |
| [engine::InputEventKind::ControllerConnected::field::slot](#api-engine-3a-3aInputEventKind-3a-3aControllerConnected-3a-3afield-3a-3aslot) | <code>slot: engine::ControllerSlot</code> | The slot. |
| [engine::InputEventKind::Key](#api-engine-3a-3aInputEventKind-3a-3aKey) | <code>Key { key: engine::KeyboardKey, down: bool }</code> | A physical key went down or up. Auto-repeat is not reported. |
| [engine::InputEventKind::Key::field::down](#api-engine-3a-3aInputEventKind-3a-3aKey-3a-3afield-3a-3adown) | <code>down: bool</code> | True when it went down. |
| [engine::InputEventKind::Key::field::key](#api-engine-3a-3aInputEventKind-3a-3aKey-3a-3afield-3a-3akey) | <code>key: engine::KeyboardKey</code> | The key. |
| [engine::InputEventKind::Player](#api-engine-3a-3aInputEventKind-3a-3aPlayer) | <code>Player { player: engine::PlayerId, button: engine::PlayerButton, down: bool }</code> | A player button changed after keyboard bindings, controller assignment, and the default controller mapping. |
| [engine::InputEventKind::Player::field::button](#api-engine-3a-3aInputEventKind-3a-3aPlayer-3a-3afield-3a-3abutton) | <code>button: engine::PlayerButton</code> | The button. |
| [engine::InputEventKind::Player::field::down](#api-engine-3a-3aInputEventKind-3a-3aPlayer-3a-3afield-3a-3adown) | <code>down: bool</code> | True when it went down. |
| [engine::InputEventKind::Player::field::player](#api-engine-3a-3aInputEventKind-3a-3aPlayer-3a-3afield-3a-3aplayer) | <code>player: engine::PlayerId</code> | The player. |
| [engine::InputEventKind::System](#api-engine-3a-3aInputEventKind-3a-3aSystem) | <code>System { button: engine::SystemButton, down: bool }</code> | A system button changed, from a bound key or a host key such as Android's Back. |
| [engine::InputEventKind::System::field::button](#api-engine-3a-3aInputEventKind-3a-3aSystem-3a-3afield-3a-3abutton) | <code>button: engine::SystemButton</code> | The button. |
| [engine::InputEventKind::System::field::down](#api-engine-3a-3aInputEventKind-3a-3aSystem-3a-3afield-3a-3adown) | <code>down: bool</code> | True when it went down. |

<a id="api-engine-3a-3aInputEventKind-3a-3aControllerButton"></a>

#### `engine::InputEventKind::ControllerButton`

```rust
ControllerButton { slot: engine::ControllerSlot, button: engine::ControllerButton, down: bool }
```

A controller button went down or up.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L44)

<a id="api-engine-3a-3aInputEventKind-3a-3aControllerButton-3a-3afield-3a-3abutton"></a>

#### `engine::InputEventKind::ControllerButton::field::button`

```rust
button: engine::ControllerButton
```

The button.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L48)

<a id="api-engine-3a-3aInputEventKind-3a-3aControllerButton-3a-3afield-3a-3adown"></a>

#### `engine::InputEventKind::ControllerButton::field::down`

```rust
down: bool
```

True when it went down.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L50)

<a id="api-engine-3a-3aInputEventKind-3a-3aControllerButton-3a-3afield-3a-3aslot"></a>

#### `engine::InputEventKind::ControllerButton::field::slot`

```rust
slot: engine::ControllerSlot
```

The pad's slot.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L46)

<a id="api-engine-3a-3aInputEventKind-3a-3aControllerConnected"></a>

#### `engine::InputEventKind::ControllerConnected`

```rust
ControllerConnected { slot: engine::ControllerSlot, connected: bool }
```

A pad connected to or left a slot. Its held buttons are released
first when it leaves.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L54)

<a id="api-engine-3a-3aInputEventKind-3a-3aControllerConnected-3a-3afield-3a-3aconnected"></a>

#### `engine::InputEventKind::ControllerConnected::field::connected`

```rust
connected: bool
```

True when a pad arrived.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L58)

<a id="api-engine-3a-3aInputEventKind-3a-3aControllerConnected-3a-3afield-3a-3aslot"></a>

#### `engine::InputEventKind::ControllerConnected::field::slot`

```rust
slot: engine::ControllerSlot
```

The slot.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L56)

<a id="api-engine-3a-3aInputEventKind-3a-3aKey"></a>

#### `engine::InputEventKind::Key`

```rust
Key { key: engine::KeyboardKey, down: bool }
```

A physical key went down or up. Auto-repeat is not reported.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L37)

<a id="api-engine-3a-3aInputEventKind-3a-3aKey-3a-3afield-3a-3adown"></a>

#### `engine::InputEventKind::Key::field::down`

```rust
down: bool
```

True when it went down.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L41)

<a id="api-engine-3a-3aInputEventKind-3a-3aKey-3a-3afield-3a-3akey"></a>

#### `engine::InputEventKind::Key::field::key`

```rust
key: engine::KeyboardKey
```

The key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L39)

<a id="api-engine-3a-3aInputEventKind-3a-3aPlayer"></a>

#### `engine::InputEventKind::Player`

```rust
Player { player: engine::PlayerId, button: engine::PlayerButton, down: bool }
```

A player button changed after keyboard bindings, controller
assignment, and the default controller mapping.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L62)

<a id="api-engine-3a-3aInputEventKind-3a-3aPlayer-3a-3afield-3a-3abutton"></a>

#### `engine::InputEventKind::Player::field::button`

```rust
button: engine::PlayerButton
```

The button.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L66)

<a id="api-engine-3a-3aInputEventKind-3a-3aPlayer-3a-3afield-3a-3adown"></a>

#### `engine::InputEventKind::Player::field::down`

```rust
down: bool
```

True when it went down.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L68)

<a id="api-engine-3a-3aInputEventKind-3a-3aPlayer-3a-3afield-3a-3aplayer"></a>

#### `engine::InputEventKind::Player::field::player`

```rust
player: engine::PlayerId
```

The player.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L64)

<a id="api-engine-3a-3aInputEventKind-3a-3aSystem"></a>

#### `engine::InputEventKind::System`

```rust
System { button: engine::SystemButton, down: bool }
```

A system button changed, from a bound key or a host key such as
Android's Back.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L72)

<a id="api-engine-3a-3aInputEventKind-3a-3aSystem-3a-3afield-3a-3abutton"></a>

#### `engine::InputEventKind::System::field::button`

```rust
button: engine::SystemButton
```

The button.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L74)

<a id="api-engine-3a-3aInputEventKind-3a-3aSystem-3a-3afield-3a-3adown"></a>

#### `engine::InputEventKind::System::field::down`

```rust
down: bool
```

True when it went down.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L76)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::InputEventKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::InputEventKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::InputEventKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::InputEventKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::InputEventKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::InputEventKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::InputEventKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::InputEventKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::InputEventKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::InputEventKind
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



<a id="api-engine-3a-3aMAX-5fINPUT-5fEVENTS"></a>

## API: `engine::MAX_INPUT_EVENTS`

```rust
const MAX_INPUT_EVENTS: usize = 512
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L15)

Available in the checked configurations: libretro, native, wasm.

Most events kept for one frame. Past it the frame's list is cut short
and `ctx.input.events_overflowed()` is true; snapshots stay correct.



## Learn More

Read the [input guide](/concepts/input/) for fixed-rate simulation advice.
