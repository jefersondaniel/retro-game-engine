+++
title = "ControllerButton and ControllerAxis"
[extra]
generated_by = "docs-generator"
+++

Every host describes pads in one physical layout, the W3C standard gamepad, which also matches XInput pads, gilrs, and the RetroPad. Face buttons are named by position (`South` is the bottom one: Xbox A, PlayStation Cross, RetroPad B). There are two shoulders, two triggers read as buttons, Select and Start, the two stick clicks, and the d-pad. The pad's center (home) button is not included, because systems usually keep it.

`ControllerAxis` names the two sticks' axes, each in `-1.0..=1.0`. X grows to the right and Y grows downward on every host, so pushing a stick up gives a negative Y.

By default a slot drives its player like this: South→A, East→B, West→X, North→Y, left shoulder→C, right shoulder→Z, plus Start, Select, and the d-pad merged with the left stick beyond a 0.35 deadzone. Triggers, stick clicks, and the right stick drive no player button; read them from the controller snapshot.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: controller_button -->

```rust
pub fn right_stick_aim(ctx: &FrameContext<'_>) -> Vec2 {
    let pad = ctx.input.controllers().slot(ControllerSlot::from_index(0));
    if !pad.button(ControllerButton::RightTrigger).is_down() {
        return Vec2::ZERO;
    }
    vec2(
        pad.axis(ControllerAxis::RightX),
        pad.axis(ControllerAxis::RightY),
    )
}
```
<!-- END COMPILED: controller_button -->

<a id="api-engine-3a-3aControllerButton"></a>

## API: `engine::ControllerButton`

```rust
enum ControllerButton
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L54)

Available in the checked configurations: libretro, native, wasm.

A physical controller button, named by position on a standard pad.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::ControllerButton::ALL](#api-engine-3a-3aControllerButton-3a-3aALL) | <code>const ALL: &amp;'static [Self]</code> | Every button, in index order. |
| [engine::ControllerButton::COUNT](#api-engine-3a-3aControllerButton-3a-3aCOUNT) | <code>const COUNT: usize</code> | How many buttons there are. |
| [engine::ControllerButton::DpadDown](#api-engine-3a-3aControllerButton-3a-3aDpadDown) | <code>DpadDown</code> | D-pad down. |
| [engine::ControllerButton::DpadLeft](#api-engine-3a-3aControllerButton-3a-3aDpadLeft) | <code>DpadLeft</code> | D-pad left. |
| [engine::ControllerButton::DpadRight](#api-engine-3a-3aControllerButton-3a-3aDpadRight) | <code>DpadRight</code> | D-pad right. |
| [engine::ControllerButton::DpadUp](#api-engine-3a-3aControllerButton-3a-3aDpadUp) | <code>DpadUp</code> | D-pad up. |
| [engine::ControllerButton::East](#api-engine-3a-3aControllerButton-3a-3aEast) | <code>East</code> | Right face button (Xbox B, PlayStation Circle, RetroPad A). |
| [engine::ControllerButton::LeftShoulder](#api-engine-3a-3aControllerButton-3a-3aLeftShoulder) | <code>LeftShoulder</code> | Upper left shoulder button (L1, LB). |
| [engine::ControllerButton::LeftStick](#api-engine-3a-3aControllerButton-3a-3aLeftStick) | <code>LeftStick</code> | Pressing the left stick in. |
| [engine::ControllerButton::LeftTrigger](#api-engine-3a-3aControllerButton-3a-3aLeftTrigger) | <code>LeftTrigger</code> | Read as pressed past the host's trigger threshold. |
| [engine::ControllerButton::North](#api-engine-3a-3aControllerButton-3a-3aNorth) | <code>North</code> | Top face button (Xbox Y, PlayStation Triangle, RetroPad X). |
| [engine::ControllerButton::RightShoulder](#api-engine-3a-3aControllerButton-3a-3aRightShoulder) | <code>RightShoulder</code> | Upper right shoulder button (R1, RB). |
| [engine::ControllerButton::RightStick](#api-engine-3a-3aControllerButton-3a-3aRightStick) | <code>RightStick</code> | Pressing the right stick in. |
| [engine::ControllerButton::RightTrigger](#api-engine-3a-3aControllerButton-3a-3aRightTrigger) | <code>RightTrigger</code> | Read as pressed past the host's trigger threshold. |
| [engine::ControllerButton::Select](#api-engine-3a-3aControllerButton-3a-3aSelect) | <code>Select</code> | Left center button (Back, View, Share, Select). |
| [engine::ControllerButton::South](#api-engine-3a-3aControllerButton-3a-3aSouth) | <code>South</code> | Bottom face button (Xbox A, PlayStation Cross, RetroPad B). |
| [engine::ControllerButton::Start](#api-engine-3a-3aControllerButton-3a-3aStart) | <code>Start</code> | Right center button (Start, Menu, Options). |
| [engine::ControllerButton::West](#api-engine-3a-3aControllerButton-3a-3aWest) | <code>West</code> | Left face button (Xbox X, PlayStation Square, RetroPad Y). |
| [engine::ControllerButton::index](#api-engine-3a-3aControllerButton-3a-3aindex) | <code>const fn index(self) -&gt; usize</code> | Dense zero-based position in [`ControllerButton::ALL`]. |

<a id="api-engine-3a-3aControllerButton-3a-3aALL"></a>

#### `engine::ControllerButton::ALL`

```rust
const ALL: &'static [Self]
```

Implementation bounds:

```rust
impl engine::ControllerButton
```

Every button, in index order.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L54)

<a id="api-engine-3a-3aControllerButton-3a-3aCOUNT"></a>

#### `engine::ControllerButton::COUNT`

```rust
const COUNT: usize
```

Implementation bounds:

```rust
impl engine::ControllerButton
```

How many buttons there are.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L54)

<a id="api-engine-3a-3aControllerButton-3a-3aDpadDown"></a>

#### `engine::ControllerButton::DpadDown`

```rust
DpadDown
```

D-pad down.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L54)

<a id="api-engine-3a-3aControllerButton-3a-3aDpadLeft"></a>

#### `engine::ControllerButton::DpadLeft`

```rust
DpadLeft
```

D-pad left.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L54)

<a id="api-engine-3a-3aControllerButton-3a-3aDpadRight"></a>

#### `engine::ControllerButton::DpadRight`

```rust
DpadRight
```

D-pad right.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L54)

<a id="api-engine-3a-3aControllerButton-3a-3aDpadUp"></a>

#### `engine::ControllerButton::DpadUp`

```rust
DpadUp
```

D-pad up.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L54)

<a id="api-engine-3a-3aControllerButton-3a-3aEast"></a>

#### `engine::ControllerButton::East`

```rust
East
```

Right face button (Xbox B, PlayStation Circle, RetroPad A).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L54)

<a id="api-engine-3a-3aControllerButton-3a-3aLeftShoulder"></a>

#### `engine::ControllerButton::LeftShoulder`

```rust
LeftShoulder
```

Upper left shoulder button (L1, LB).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L54)

<a id="api-engine-3a-3aControllerButton-3a-3aLeftStick"></a>

#### `engine::ControllerButton::LeftStick`

```rust
LeftStick
```

Pressing the left stick in.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L54)

<a id="api-engine-3a-3aControllerButton-3a-3aLeftTrigger"></a>

#### `engine::ControllerButton::LeftTrigger`

```rust
LeftTrigger
```

Read as pressed past the host's trigger threshold.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L54)

<a id="api-engine-3a-3aControllerButton-3a-3aNorth"></a>

#### `engine::ControllerButton::North`

```rust
North
```

Top face button (Xbox Y, PlayStation Triangle, RetroPad X).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L54)

<a id="api-engine-3a-3aControllerButton-3a-3aRightShoulder"></a>

#### `engine::ControllerButton::RightShoulder`

```rust
RightShoulder
```

Upper right shoulder button (R1, RB).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L54)

<a id="api-engine-3a-3aControllerButton-3a-3aRightStick"></a>

#### `engine::ControllerButton::RightStick`

```rust
RightStick
```

Pressing the right stick in.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L54)

<a id="api-engine-3a-3aControllerButton-3a-3aRightTrigger"></a>

#### `engine::ControllerButton::RightTrigger`

```rust
RightTrigger
```

Read as pressed past the host's trigger threshold.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L54)

<a id="api-engine-3a-3aControllerButton-3a-3aSelect"></a>

#### `engine::ControllerButton::Select`

```rust
Select
```

Left center button (Back, View, Share, Select).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L54)

<a id="api-engine-3a-3aControllerButton-3a-3aSouth"></a>

#### `engine::ControllerButton::South`

```rust
South
```

Bottom face button (Xbox A, PlayStation Cross, RetroPad B).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L54)

<a id="api-engine-3a-3aControllerButton-3a-3aStart"></a>

#### `engine::ControllerButton::Start`

```rust
Start
```

Right center button (Start, Menu, Options).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L54)

<a id="api-engine-3a-3aControllerButton-3a-3aWest"></a>

#### `engine::ControllerButton::West`

```rust
West
```

Left face button (Xbox X, PlayStation Square, RetroPad Y).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L54)

<a id="api-engine-3a-3aControllerButton-3a-3aindex"></a>

#### `engine::ControllerButton::index`

```rust
const fn index(self) -> usize
```

Implementation bounds:

```rust
impl engine::ControllerButton
```

Dense zero-based position in [`ControllerButton::ALL`](/reference/controller-button/#api-engine-3a-3aControllerButton-3a-3aALL).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L91)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::ControllerButton
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::ControllerButton
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::ControllerButton
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::ControllerButton
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::ControllerButton
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::ControllerButton
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::ControllerButton
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::ControllerButton
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::ControllerButton
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::ControllerButton
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::ControllerButton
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



<a id="api-engine-3a-3aControllerAxis"></a>

## API: `engine::ControllerAxis`

```rust
enum ControllerAxis
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L106)

Available in the checked configurations: libretro, native, wasm.

A controller stick axis, normalized to `-1.0..=1.0`. X grows rightward
and Y grows downward on every host.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::ControllerAxis::ALL](#api-engine-3a-3aControllerAxis-3a-3aALL) | <code>const ALL: &amp;'static [Self]</code> | Every axis, in index order. |
| [engine::ControllerAxis::COUNT](#api-engine-3a-3aControllerAxis-3a-3aCOUNT) | <code>const COUNT: usize</code> | How many axes there are. |
| [engine::ControllerAxis::LeftX](#api-engine-3a-3aControllerAxis-3a-3aLeftX) | <code>LeftX</code> | Left stick, negative left and positive right. |
| [engine::ControllerAxis::LeftY](#api-engine-3a-3aControllerAxis-3a-3aLeftY) | <code>LeftY</code> | Left stick, negative up and positive down. |
| [engine::ControllerAxis::RightX](#api-engine-3a-3aControllerAxis-3a-3aRightX) | <code>RightX</code> | Right stick, negative left and positive right. |
| [engine::ControllerAxis::RightY](#api-engine-3a-3aControllerAxis-3a-3aRightY) | <code>RightY</code> | Right stick, negative up and positive down. |
| [engine::ControllerAxis::index](#api-engine-3a-3aControllerAxis-3a-3aindex) | <code>const fn index(self) -&gt; usize</code> | Dense zero-based position in [`ControllerAxis::ALL`]. |

<a id="api-engine-3a-3aControllerAxis-3a-3aALL"></a>

#### `engine::ControllerAxis::ALL`

```rust
const ALL: &'static [Self]
```

Implementation bounds:

```rust
impl engine::ControllerAxis
```

Every axis, in index order.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L119)

<a id="api-engine-3a-3aControllerAxis-3a-3aCOUNT"></a>

#### `engine::ControllerAxis::COUNT`

```rust
const COUNT: usize
```

Implementation bounds:

```rust
impl engine::ControllerAxis
```

How many axes there are.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L121)

<a id="api-engine-3a-3aControllerAxis-3a-3aLeftX"></a>

#### `engine::ControllerAxis::LeftX`

```rust
LeftX
```

Left stick, negative left and positive right.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L108)

<a id="api-engine-3a-3aControllerAxis-3a-3aLeftY"></a>

#### `engine::ControllerAxis::LeftY`

```rust
LeftY
```

Left stick, negative up and positive down.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L110)

<a id="api-engine-3a-3aControllerAxis-3a-3aRightX"></a>

#### `engine::ControllerAxis::RightX`

```rust
RightX
```

Right stick, negative left and positive right.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L112)

<a id="api-engine-3a-3aControllerAxis-3a-3aRightY"></a>

#### `engine::ControllerAxis::RightY`

```rust
RightY
```

Right stick, negative up and positive down.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L114)

<a id="api-engine-3a-3aControllerAxis-3a-3aindex"></a>

#### `engine::ControllerAxis::index`

```rust
const fn index(self) -> usize
```

Implementation bounds:

```rust
impl engine::ControllerAxis
```

Dense zero-based position in [`ControllerAxis::ALL`](/reference/controller-button/#api-engine-3a-3aControllerAxis-3a-3aALL).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/controller.rs#L124)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::ControllerAxis
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::ControllerAxis
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::ControllerAxis
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::ControllerAxis
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::ControllerAxis
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::ControllerAxis
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::ControllerAxis
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::ControllerAxis
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::ControllerAxis
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::ControllerAxis
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::ControllerAxis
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



## Learn More

Read pads through [controller snapshots](/reference/controller-snapshot/). Read the [input guide](/concepts/input/) for the complete workflow.
