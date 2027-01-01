+++
title = "Controller snapshots"
[extra]
generated_by = "docs-generator"
+++

`ctx.input.controllers()` reports every controller slot for the current frame: whether a pad is connected, the name the host gives it, each physical `ControllerButton`, and both sticks. Use it to build a "press a button" prompt, to show which pads are present, or to map pads to your own controls instead of the default `PlayerButton` mapping.

A `ControllerSlot` is a desktop, Android or iOS pad, a browser gamepad index, or a libretro port. A pad keeps its slot while it stays connected, and slots are never compacted when another pad leaves; a disconnected pad's slot can be reused by the next pad. There are at most `MAX_CONTROLLERS` slots. Names identify a model, not one physical pad, and may be empty.

What each host reports:

- Desktop: every pad gilrs sees, with its driver name.
- Browser: every pad the browser lists. Pads with the W3C standard mapping use it. On Android other pads use it too when they have its 16 or 17 buttons and 4 or more axes: this is a guess based on the number of buttons and axes. On desktop systems others use their layout from SDL's mapping databases when the browser's id names a vendor and product they know on that system; any other pad uses a generic layout: buttons 0-3 as West, South, East, North, then the standard order through the stick buttons, axes 0 and 1 as the left stick, and a hat axis as the D-pad. The console says which one each pad gets.
- Android: each pad in its own slot, with its name and sticks, within a second of connecting or leaving. A device with only a D-pad and a center key uses a slot until a real pad connects.
- Libretro: one RetroPad per enabled player port.
- iOS: the host scans for `GCController` pads with an extended gamepad profile about every quarter second. The adapter has been type-checked only. It has not been linked or tried in the Simulator or on a device.

When the host observes both a press and a release between frames, the button reads as pressed and released but not down. Polling can miss a short tap. Sticks have no deadzone here.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: controller_snapshot -->

```rust
/// "Press a button" capture over every connected pad.
pub fn captured_button(ctx: &FrameContext<'_>) -> Option<(ControllerSlot, ControllerButton)> {
    ctx.input
        .controllers()
        .connected()
        .find_map(|(slot, pad)| pad.first_pressed().map(|button| (slot, button)))
}
```
<!-- END COMPILED: controller_snapshot -->

<a id="api-engine-3a-3aControllerSet"></a>

## API: `engine::ControllerSet`

```rust
struct ControllerSet
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L192)

Available in the checked configurations: libretro, native, wasm.

Every controller slot, connected or not.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::ControllerSet::connected](#api-engine-3a-3aControllerSet-3a-3aconnected) | <code>fn connected(&amp;self) -&gt; impl core::iter::Iterator&lt;Item = (engine::ControllerSlot, &amp;engine::ControllerSnapshot)&gt;</code> | Connected slots in slot order. |
| [engine::ControllerSet::slot](#api-engine-3a-3aControllerSet-3a-3aslot) | <code>fn slot(&amp;self, slot: engine::ControllerSlot) -&gt; &amp;engine::ControllerSnapshot</code> | The slot's snapshot; slots past [`MAX_CONTROLLERS`](@/reference/controller-snapshot.md#api-engine-3a-3aMAX-5fCONTROLLERS) read as disconnected. |

<a id="api-engine-3a-3aControllerSet-3a-3aconnected"></a>

#### `engine::ControllerSet::connected`

```rust
fn connected(&self) -> impl core::iter::Iterator<Item = (engine::ControllerSlot, &engine::ControllerSnapshot)>
```

Implementation bounds:

```rust
impl engine::ControllerSet
```

Connected slots in slot order.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L221)

<a id="api-engine-3a-3aControllerSet-3a-3aslot"></a>

#### `engine::ControllerSet::slot`

```rust
fn slot(&self, slot: engine::ControllerSlot) -> &engine::ControllerSnapshot
```

Implementation bounds:

```rust
impl engine::ControllerSet
```

The slot's snapshot; slots past [`MAX_CONTROLLERS`](@/reference/controller-snapshot.md#api-engine-3a-3aMAX-5fCONTROLLERS) read as
disconnected.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L207)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::ControllerSet::impl::core::default::Default::default](#api-engine-3a-3aControllerSet-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault) | <code>fn default() -&gt; Self</code> | Implementation of [core::default::Default](https://doc.rust-lang.org/stable/core/default/trait.Default.html). |

<a id="api-engine-3a-3aControllerSet-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault"></a>

#### `engine::ControllerSet::impl::core::default::Default::default`

```rust
fn default() -> Self
```

Implementation bounds:

```rust
impl core::default::Default for engine::ControllerSet
```



[Trait documentation: `core::default::Default`](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L197)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::ControllerSet
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::ControllerSet
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::ControllerSet
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::ControllerSet
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::ControllerSet
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::ControllerSet
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::ControllerSet
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::ControllerSet
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::ControllerSet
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



<a id="api-engine-3a-3aControllerSnapshot"></a>

## API: `engine::ControllerSnapshot`

```rust
struct ControllerSnapshot
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L131)

Available in the checked configurations: libretro, native, wasm.

One controller slot as sampled for this frame.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::ControllerSnapshot::axis](#api-engine-3a-3aControllerSnapshot-3a-3aaxis) | <code>fn axis(&amp;self, axis: engine::ControllerAxis) -&gt; f32</code> | The stick axis in `-1.0..=1.0` with no deadzone applied. |
| [engine::ControllerSnapshot::button](#api-engine-3a-3aControllerSnapshot-3a-3abutton) | <code>fn button(&amp;self, button: engine::ControllerButton) -&gt; engine::ButtonState</code> | The button's state this frame. If the host observes both ends of a tap, it reads as pressed and released but not down. Polling can miss a tap between samples. |
| [engine::ControllerSnapshot::first_pressed](#api-engine-3a-3aControllerSnapshot-3a-3afirst-5fpressed) | <code>fn first_pressed(&amp;self) -&gt; core::option::Option&lt;engine::ControllerButton&gt;</code> | The first button pressed this frame, in [`ControllerButton::ALL`](@/reference/controller-button.md#api-engine-3a-3aControllerButton-3a-3aALL) order. Useful for &quot;press a button&quot; capture. |
| [engine::ControllerSnapshot::has_rumble](#api-engine-3a-3aControllerSnapshot-3a-3ahas-5frumble) | <code>fn has_rumble(&amp;self) -&gt; bool</code> | True when the host can rumble this pad through `ctx.rumble`. False for pads without motors, on hosts without rumble (iOS, macOS, browsers without the Gamepad haptics API), and for empty slots. Libretro reports true for every connected port when the frontend offers rumble, because it cannot tell which pads have motors. |
| [engine::ControllerSnapshot::is_connected](#api-engine-3a-3aControllerSnapshot-3a-3ais-5fconnected) | <code>fn is_connected(&amp;self) -&gt; bool</code> | True while a pad occupies this slot. |
| [engine::ControllerSnapshot::name](#api-engine-3a-3aControllerSnapshot-3a-3aname) | <code>fn name(&amp;self) -&gt; &amp;str</code> | The name the host reports, such as the browser's `Gamepad.id` or the desktop driver's product name. Empty when the host has none. Names identify a model, not one physical pad. |

<a id="api-engine-3a-3aControllerSnapshot-3a-3aaxis"></a>

#### `engine::ControllerSnapshot::axis`

```rust
fn axis(&self, axis: engine::ControllerAxis) -> f32
```

Implementation bounds:

```rust
impl engine::ControllerSnapshot
```

The stick axis in `-1.0..=1.0` with no deadzone applied.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L176)

<a id="api-engine-3a-3aControllerSnapshot-3a-3abutton"></a>

#### `engine::ControllerSnapshot::button`

```rust
fn button(&self, button: engine::ControllerButton) -> engine::ButtonState
```

Implementation bounds:

```rust
impl engine::ControllerSnapshot
```

The button's state this frame. If the host observes both ends of a
tap, it reads as pressed and released but not down. Polling can
miss a tap between samples.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L166)

<a id="api-engine-3a-3aControllerSnapshot-3a-3afirst-5fpressed"></a>

#### `engine::ControllerSnapshot::first_pressed`

```rust
fn first_pressed(&self) -> core::option::Option<engine::ControllerButton>
```

Implementation bounds:

```rust
impl engine::ControllerSnapshot
```

The first button pressed this frame, in [`ControllerButton::ALL`](@/reference/controller-button.md#api-engine-3a-3aControllerButton-3a-3aALL)
order. Useful for "press a button" capture.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L182)

<a id="api-engine-3a-3aControllerSnapshot-3a-3ahas-5frumble"></a>

#### `engine::ControllerSnapshot::has_rumble`

```rust
fn has_rumble(&self) -> bool
```

Implementation bounds:

```rust
impl engine::ControllerSnapshot
```

True when the host can rumble this pad through `ctx.rumble`. False
for pads without motors, on hosts without rumble (iOS, macOS,
browsers without the Gamepad haptics API), and for empty slots.
Libretro reports true for every connected port when the frontend
offers rumble, because it cannot tell which pads have motors.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L159)

<a id="api-engine-3a-3aControllerSnapshot-3a-3ais-5fconnected"></a>

#### `engine::ControllerSnapshot::is_connected`

```rust
fn is_connected(&self) -> bool
```

Implementation bounds:

```rust
impl engine::ControllerSnapshot
```

True while a pad occupies this slot.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L143)

<a id="api-engine-3a-3aControllerSnapshot-3a-3aname"></a>

#### `engine::ControllerSnapshot::name`

```rust
fn name(&self) -> &str
```

Implementation bounds:

```rust
impl engine::ControllerSnapshot
```

The name the host reports, such as the browser's `Gamepad.id` or the
desktop driver's product name. Empty when the host has none. Names
identify a model, not one physical pad.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L150)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::ControllerSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::ControllerSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::ControllerSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::ControllerSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::ControllerSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::ControllerSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::ControllerSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::ControllerSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::ControllerSnapshot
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



<a id="api-engine-3a-3aControllerSlot"></a>

## API: `engine::ControllerSlot`

```rust
struct ControllerSlot
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L21)

Available in the checked configurations: libretro, native, wasm.

A host controller slot: a desktop, Android or iOS pad, a browser gamepad
index, or a libretro port. Slots are stable while a pad stays connected and are never
compacted when another pad disconnects.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::ControllerSlot::from_index](#api-engine-3a-3aControllerSlot-3a-3afrom-5findex) | <code>const fn from_index(index: usize) -&gt; Self</code> | The slot with this zero-based index. Indices at or above [`MAX_CONTROLLERS`](@/reference/controller-snapshot.md#api-engine-3a-3aMAX-5fCONTROLLERS) are never connected. |
| [engine::ControllerSlot::index](#api-engine-3a-3aControllerSlot-3a-3aindex) | <code>const fn index(self) -&gt; usize</code> | The slot's zero-based index. |

<a id="api-engine-3a-3aControllerSlot-3a-3afrom-5findex"></a>

#### `engine::ControllerSlot::from_index`

```rust
const fn from_index(index: usize) -> Self
```

Implementation bounds:

```rust
impl engine::ControllerSlot
```

The slot with this zero-based index. Indices at or above
[`MAX_CONTROLLERS`](@/reference/controller-snapshot.md#api-engine-3a-3aMAX-5fCONTROLLERS) are never connected.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L26)

<a id="api-engine-3a-3aControllerSlot-3a-3aindex"></a>

#### `engine::ControllerSlot::index`

```rust
const fn index(self) -> usize
```

Implementation bounds:

```rust
impl engine::ControllerSlot
```

The slot's zero-based index.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L31)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::ControllerSlot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::ControllerSlot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Ord.html)

```rust
impl core::cmp::Ord for engine::ControllerSlot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::ControllerSlot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialOrd.html)

```rust
impl core::cmp::PartialOrd for engine::ControllerSlot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::ControllerSlot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::ControllerSlot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::ControllerSlot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::ControllerSlot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::ControllerSlot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::ControllerSlot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::ControllerSlot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::ControllerSlot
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



<a id="api-engine-3a-3aMAX-5fCONTROLLERS"></a>

## API: `engine::MAX_CONTROLLERS`

```rust
const MAX_CONTROLLERS: usize = 16
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L15)

Available in the checked configurations: libretro, native, wasm.

Most controller slots a host reports.



## Learn More

[ControllerButton](@/reference/controller-button.md) names the buttons and sticks. Choose which player each slot drives with [InputBindings](@/reference/input-bindings.md).
