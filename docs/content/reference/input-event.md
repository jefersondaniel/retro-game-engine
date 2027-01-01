+++
title = "Input events"
[extra]
generated_by = "docs-generator"
+++

Input events list what changed since the previous frame, oldest first. Snapshots say what is held now; events say what happened and in which order. Read them when a game runs its own fixed tick at a different rate from the display, or matches button sequences where order and short taps matter, such as fighting-game commands.

There are two lists, at the same two levels as snapshots:

- `ctx.input.control_events()` returns `ControlEvent`s: `Player` and `System` button changes after keyboard bindings, controller assignment, and the default controller mapping. Gameplay and menus read these; they do not depend on which key or pad moved the button.
- `ctx.input.device_events()` returns `DeviceEvent`s: `Key`, `ControllerButton`, and `ControllerConnected` changes before any binding. Controls screens ("press a key for Jump") and developer shortcuts read these.

Each event has a `sequence` number, a host `time`, and a `kind`. Both lists draw `sequence` from one counter that grows for the whole run. Merge the lists by `sequence` to recover the reported order. A device event precedes any control events it causes. Other device events can come between them because a controller poll reports all changed buttons before updating controls.

A tap appears as a press followed by a release when the host observes both. A polled device can miss a tap between samples. Event times share a clock with `ctx.input.sample_time()`, so a game can place events between its own ticks; only differences between times are meaningful. Hosts that poll stamp changes with the sample time: browser gamepads use the pad's own timestamp, and libretro uses frame time. A stick crossing the deadzone moves a player direction without a raw button event.

Each list keeps at most `MAX_INPUT_EVENTS` events per frame. Past that the list is cut short, its flag (`control_events_overflowed()` or `device_events_overflowed()`) is true, and snapshots stay correct.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: input_event -->

```rust
/// Player 1's observed presses since the previous frame, oldest first.
/// A polled device can miss a tap between samples.
pub fn p1_presses(ctx: &FrameContext<'_>, history: &mut Vec<PlayerButton>) {
    for event in ctx.input.control_events() {
        if let ControlEventKind::Player {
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

<!-- BEGIN COMPILED: device_event -->

```rust
/// The first key pressed since the previous frame, bound or not, for a
/// "press a key for Jump" controls screen.
pub fn first_key_pressed(ctx: &FrameContext<'_>) -> Option<KeyboardKey> {
    ctx.input
        .device_events()
        .iter()
        .find_map(|event| match event.kind {
            DeviceEventKind::Key { key, down: true } => Some(key),
            _ => None,
        })
}
```
<!-- END COMPILED: device_event -->

<a id="api-engine-3a-3aControlEvent"></a>

## API: `engine::ControlEvent`

```rust
struct ControlEvent
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L33)

Available in the checked configurations: libretro, native, wasm.

A player or system button change, in the order the host observed it.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::ControlEvent::field::kind](#api-engine-3a-3aControlEvent-3a-3afield-3a-3akind) | <code>kind: engine::ControlEventKind</code> | What changed. |
| [engine::ControlEvent::field::sequence](#api-engine-3a-3aControlEvent-3a-3afield-3a-3asequence) | <code>sequence: u64</code> | Increases by one per event, shared with [`DeviceEvent::sequence`](@/reference/input-event.md#api-engine-3a-3aDeviceEvent-3a-3afield-3a-3asequence), for the whole run, so events from both lists and several frames can be merged and still sorted. |
| [engine::ControlEvent::field::time](#api-engine-3a-3aControlEvent-3a-3afield-3a-3atime) | <code>time: core::time::Duration</code> | When the host observed it, on the same clock as `ctx.input.sample_time()`. Browser gamepads use the pad's own timestamp and libretro uses frame time, so their changes within one frame share a time. |

<a id="api-engine-3a-3aControlEvent-3a-3afield-3a-3akind"></a>

#### `engine::ControlEvent::field::kind`

```rust
kind: engine::ControlEventKind
```

What changed.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L44)

<a id="api-engine-3a-3aControlEvent-3a-3afield-3a-3asequence"></a>

#### `engine::ControlEvent::field::sequence`

```rust
sequence: u64
```

Increases by one per event, shared with [`DeviceEvent::sequence`](@/reference/input-event.md#api-engine-3a-3aDeviceEvent-3a-3afield-3a-3asequence),
for the whole run, so events from both lists and several frames can
be merged and still sorted.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L37)

<a id="api-engine-3a-3aControlEvent-3a-3afield-3a-3atime"></a>

#### `engine::ControlEvent::field::time`

```rust
time: core::time::Duration
```

When the host observed it, on the same clock as
`ctx.input.sample_time()`. Browser gamepads use the pad's own
timestamp and libretro uses frame time, so their changes within one
frame share a time.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L42)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::ControlEvent
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::ControlEvent
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::ControlEvent
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::ControlEvent
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::ControlEvent
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::ControlEvent
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::ControlEvent
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::ControlEvent
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::ControlEvent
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



<a id="api-engine-3a-3aControlEventKind"></a>

## API: `engine::ControlEventKind`

```rust
enum ControlEventKind
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L50)

Available in the checked configurations: libretro, native, wasm.

A player or system button that went down or up, after keyboard
bindings, controller assignment, and the default controller mapping.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::ControlEventKind::Player](#api-engine-3a-3aControlEventKind-3a-3aPlayer) | <code>Player { player: engine::PlayerId, button: engine::PlayerButton, down: bool }</code> | A player button changed. |
| [engine::ControlEventKind::Player::field::button](#api-engine-3a-3aControlEventKind-3a-3aPlayer-3a-3afield-3a-3abutton) | <code>button: engine::PlayerButton</code> | The button. |
| [engine::ControlEventKind::Player::field::down](#api-engine-3a-3aControlEventKind-3a-3aPlayer-3a-3afield-3a-3adown) | <code>down: bool</code> | True when it went down. |
| [engine::ControlEventKind::Player::field::player](#api-engine-3a-3aControlEventKind-3a-3aPlayer-3a-3afield-3a-3aplayer) | <code>player: engine::PlayerId</code> | The player. |
| [engine::ControlEventKind::System](#api-engine-3a-3aControlEventKind-3a-3aSystem) | <code>System { button: engine::SystemButton, down: bool }</code> | A system button changed, from a bound key or a host key such as Android's Back. |
| [engine::ControlEventKind::System::field::button](#api-engine-3a-3aControlEventKind-3a-3aSystem-3a-3afield-3a-3abutton) | <code>button: engine::SystemButton</code> | The button. |
| [engine::ControlEventKind::System::field::down](#api-engine-3a-3aControlEventKind-3a-3aSystem-3a-3afield-3a-3adown) | <code>down: bool</code> | True when it went down. |

<a id="api-engine-3a-3aControlEventKind-3a-3aPlayer"></a>

#### `engine::ControlEventKind::Player`

```rust
Player { player: engine::PlayerId, button: engine::PlayerButton, down: bool }
```

A player button changed.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L52)

<a id="api-engine-3a-3aControlEventKind-3a-3aPlayer-3a-3afield-3a-3abutton"></a>

#### `engine::ControlEventKind::Player::field::button`

```rust
button: engine::PlayerButton
```

The button.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L56)

<a id="api-engine-3a-3aControlEventKind-3a-3aPlayer-3a-3afield-3a-3adown"></a>

#### `engine::ControlEventKind::Player::field::down`

```rust
down: bool
```

True when it went down.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L58)

<a id="api-engine-3a-3aControlEventKind-3a-3aPlayer-3a-3afield-3a-3aplayer"></a>

#### `engine::ControlEventKind::Player::field::player`

```rust
player: engine::PlayerId
```

The player.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L54)

<a id="api-engine-3a-3aControlEventKind-3a-3aSystem"></a>

#### `engine::ControlEventKind::System`

```rust
System { button: engine::SystemButton, down: bool }
```

A system button changed, from a bound key or a host key such as
Android's Back.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L62)

<a id="api-engine-3a-3aControlEventKind-3a-3aSystem-3a-3afield-3a-3abutton"></a>

#### `engine::ControlEventKind::System::field::button`

```rust
button: engine::SystemButton
```

The button.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L64)

<a id="api-engine-3a-3aControlEventKind-3a-3aSystem-3a-3afield-3a-3adown"></a>

#### `engine::ControlEventKind::System::field::down`

```rust
down: bool
```

True when it went down.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L66)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::ControlEventKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::ControlEventKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::ControlEventKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::ControlEventKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::ControlEventKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::ControlEventKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::ControlEventKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::ControlEventKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::ControlEventKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::ControlEventKind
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



<a id="api-engine-3a-3aDeviceEvent"></a>

## API: `engine::DeviceEvent`

```rust
struct DeviceEvent
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L73)

Available in the checked configurations: libretro, native, wasm.

A physical keyboard or controller change, in the order the host
observed it.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::DeviceEvent::field::kind](#api-engine-3a-3aDeviceEvent-3a-3afield-3a-3akind) | <code>kind: engine::DeviceEventKind</code> | What changed. |
| [engine::DeviceEvent::field::sequence](#api-engine-3a-3aDeviceEvent-3a-3afield-3a-3asequence) | <code>sequence: u64</code> | Increases by one per event, shared with [`ControlEvent::sequence`](@/reference/input-event.md#api-engine-3a-3aControlEvent-3a-3afield-3a-3asequence). |
| [engine::DeviceEvent::field::time](#api-engine-3a-3aDeviceEvent-3a-3afield-3a-3atime) | <code>time: core::time::Duration</code> | When the host observed it, on the same clock as `ctx.input.sample_time()` (see [`ControlEvent::time`](@/reference/input-event.md#api-engine-3a-3aControlEvent-3a-3afield-3a-3atime)). |

<a id="api-engine-3a-3aDeviceEvent-3a-3afield-3a-3akind"></a>

#### `engine::DeviceEvent::field::kind`

```rust
kind: engine::DeviceEventKind
```

What changed.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L80)

<a id="api-engine-3a-3aDeviceEvent-3a-3afield-3a-3asequence"></a>

#### `engine::DeviceEvent::field::sequence`

```rust
sequence: u64
```

Increases by one per event, shared with [`ControlEvent::sequence`](@/reference/input-event.md#api-engine-3a-3aControlEvent-3a-3afield-3a-3asequence).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L75)

<a id="api-engine-3a-3aDeviceEvent-3a-3afield-3a-3atime"></a>

#### `engine::DeviceEvent::field::time`

```rust
time: core::time::Duration
```

When the host observed it, on the same clock as
`ctx.input.sample_time()` (see [`ControlEvent::time`](@/reference/input-event.md#api-engine-3a-3aControlEvent-3a-3afield-3a-3atime)).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L78)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::DeviceEvent
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::DeviceEvent
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::DeviceEvent
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::DeviceEvent
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::DeviceEvent
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::DeviceEvent
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::DeviceEvent
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::DeviceEvent
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::DeviceEvent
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



<a id="api-engine-3a-3aDeviceEventKind"></a>

## API: `engine::DeviceEventKind`

```rust
enum DeviceEventKind
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L85)

Available in the checked configurations: libretro, native, wasm.

What a keyboard or controller did, before any binding.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::DeviceEventKind::ControllerButton](#api-engine-3a-3aDeviceEventKind-3a-3aControllerButton) | <code>ControllerButton { slot: engine::ControllerSlot, button: engine::ControllerButton, down: bool }</code> | A controller button went down or up. |
| [engine::DeviceEventKind::ControllerButton::field::button](#api-engine-3a-3aDeviceEventKind-3a-3aControllerButton-3a-3afield-3a-3abutton) | <code>button: engine::ControllerButton</code> | The button. |
| [engine::DeviceEventKind::ControllerButton::field::down](#api-engine-3a-3aDeviceEventKind-3a-3aControllerButton-3a-3afield-3a-3adown) | <code>down: bool</code> | True when it went down. |
| [engine::DeviceEventKind::ControllerButton::field::slot](#api-engine-3a-3aDeviceEventKind-3a-3aControllerButton-3a-3afield-3a-3aslot) | <code>slot: engine::ControllerSlot</code> | The pad's slot. |
| [engine::DeviceEventKind::ControllerConnected](#api-engine-3a-3aDeviceEventKind-3a-3aControllerConnected) | <code>ControllerConnected { slot: engine::ControllerSlot, connected: bool }</code> | A pad connected to or left a slot. Its held buttons are released first when it leaves. |
| [engine::DeviceEventKind::ControllerConnected::field::connected](#api-engine-3a-3aDeviceEventKind-3a-3aControllerConnected-3a-3afield-3a-3aconnected) | <code>connected: bool</code> | True when a pad arrived. |
| [engine::DeviceEventKind::ControllerConnected::field::slot](#api-engine-3a-3aDeviceEventKind-3a-3aControllerConnected-3a-3afield-3a-3aslot) | <code>slot: engine::ControllerSlot</code> | The slot. |
| [engine::DeviceEventKind::Key](#api-engine-3a-3aDeviceEventKind-3a-3aKey) | <code>Key { key: engine::KeyboardKey, down: bool }</code> | A physical key went down or up. Auto-repeat is not reported. |
| [engine::DeviceEventKind::Key::field::down](#api-engine-3a-3aDeviceEventKind-3a-3aKey-3a-3afield-3a-3adown) | <code>down: bool</code> | True when it went down. |
| [engine::DeviceEventKind::Key::field::key](#api-engine-3a-3aDeviceEventKind-3a-3aKey-3a-3afield-3a-3akey) | <code>key: engine::KeyboardKey</code> | The key. |

<a id="api-engine-3a-3aDeviceEventKind-3a-3aControllerButton"></a>

#### `engine::DeviceEventKind::ControllerButton`

```rust
ControllerButton { slot: engine::ControllerSlot, button: engine::ControllerButton, down: bool }
```

A controller button went down or up.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L94)

<a id="api-engine-3a-3aDeviceEventKind-3a-3aControllerButton-3a-3afield-3a-3abutton"></a>

#### `engine::DeviceEventKind::ControllerButton::field::button`

```rust
button: engine::ControllerButton
```

The button.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L98)

<a id="api-engine-3a-3aDeviceEventKind-3a-3aControllerButton-3a-3afield-3a-3adown"></a>

#### `engine::DeviceEventKind::ControllerButton::field::down`

```rust
down: bool
```

True when it went down.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L100)

<a id="api-engine-3a-3aDeviceEventKind-3a-3aControllerButton-3a-3afield-3a-3aslot"></a>

#### `engine::DeviceEventKind::ControllerButton::field::slot`

```rust
slot: engine::ControllerSlot
```

The pad's slot.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L96)

<a id="api-engine-3a-3aDeviceEventKind-3a-3aControllerConnected"></a>

#### `engine::DeviceEventKind::ControllerConnected`

```rust
ControllerConnected { slot: engine::ControllerSlot, connected: bool }
```

A pad connected to or left a slot. Its held buttons are released
first when it leaves.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L104)

<a id="api-engine-3a-3aDeviceEventKind-3a-3aControllerConnected-3a-3afield-3a-3aconnected"></a>

#### `engine::DeviceEventKind::ControllerConnected::field::connected`

```rust
connected: bool
```

True when a pad arrived.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L108)

<a id="api-engine-3a-3aDeviceEventKind-3a-3aControllerConnected-3a-3afield-3a-3aslot"></a>

#### `engine::DeviceEventKind::ControllerConnected::field::slot`

```rust
slot: engine::ControllerSlot
```

The slot.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L106)

<a id="api-engine-3a-3aDeviceEventKind-3a-3aKey"></a>

#### `engine::DeviceEventKind::Key`

```rust
Key { key: engine::KeyboardKey, down: bool }
```

A physical key went down or up. Auto-repeat is not reported.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L87)

<a id="api-engine-3a-3aDeviceEventKind-3a-3aKey-3a-3afield-3a-3adown"></a>

#### `engine::DeviceEventKind::Key::field::down`

```rust
down: bool
```

True when it went down.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L91)

<a id="api-engine-3a-3aDeviceEventKind-3a-3aKey-3a-3afield-3a-3akey"></a>

#### `engine::DeviceEventKind::Key::field::key`

```rust
key: engine::KeyboardKey
```

The key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L89)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::DeviceEventKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::DeviceEventKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::DeviceEventKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::DeviceEventKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::DeviceEventKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::DeviceEventKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::DeviceEventKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::DeviceEventKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::DeviceEventKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::DeviceEventKind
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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/events.rs#L29)

Available in the checked configurations: libretro, native, wasm.

Most events kept per list for one frame. Past it that list is cut short
and its overflow flag (`ctx.input.control_events_overflowed()` or
`device_events_overflowed()`) is true; snapshots stay correct.



## Learn More

Read the [input guide](@/concepts/input.md) for fixed-rate simulation advice.
