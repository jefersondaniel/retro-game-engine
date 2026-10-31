+++
title = "PlayerButton"
[extra]
generated_by = "docs-generator"
+++

Name a portable control belonging to one player: four directions, six arcade-style action buttons, Start, and Select. Use this enum for data-driven bindings or generic queries when a named method such as `player.a()` would be less convenient.

The action letters are logical engine controls. A physical gamepad’s printed A button is not automatically `PlayerButton::A`; host mapping translates physical layouts into the portable contract. Keep gameplay meaning in an `ActionBinding` if names such as `"jump"` or `"heavy_attack"` are clearer.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: player_button -->

```rust
pub fn player_button(ctx: &FrameContext<'_>, button: PlayerButton) -> bool {
    ctx.input.players().p1().button(button).pressed()
}
```
<!-- END COMPILED: player_button -->

The same enum is used in `KeyboardBinding::player` and `ActionBinding::player`. Reading a button does not consume its edge.

<a id="api-engine-3a-3aPlayerButton"></a>

## API: `engine::PlayerButton`

```rust
enum PlayerButton
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L62)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::PlayerButton::A](#api-engine-3a-3aPlayerButton-3a-3aA) | <code>A</code> | Portable arcade/fighter action A; not a physical gamepad-face label. |
| [engine::PlayerButton::ALL](#api-engine-3a-3aPlayerButton-3a-3aALL) | <code>const ALL: &amp;'static [Self]</code> | Every player button, in index order. |
| [engine::PlayerButton::B](#api-engine-3a-3aPlayerButton-3a-3aB) | <code>B</code> | Portable arcade/fighter action B; not a physical gamepad-face label. |
| [engine::PlayerButton::C](#api-engine-3a-3aPlayerButton-3a-3aC) | <code>C</code> | Portable arcade/fighter action C; not a physical gamepad-face label. |
| [engine::PlayerButton::Down](#api-engine-3a-3aPlayerButton-3a-3aDown) | <code>Down</code> | Portable down direction for a logical player. |
| [engine::PlayerButton::Left](#api-engine-3a-3aPlayerButton-3a-3aLeft) | <code>Left</code> | Portable left direction for a logical player. |
| [engine::PlayerButton::Right](#api-engine-3a-3aPlayerButton-3a-3aRight) | <code>Right</code> | Portable right direction for a logical player. |
| [engine::PlayerButton::Select](#api-engine-3a-3aPlayerButton-3a-3aSelect) | <code>Select</code> | Portable Select control for a logical player; the game assigns its behavior. |
| [engine::PlayerButton::Start](#api-engine-3a-3aPlayerButton-3a-3aStart) | <code>Start</code> | Portable Start control for a logical player; the game assigns its behavior. |
| [engine::PlayerButton::Up](#api-engine-3a-3aPlayerButton-3a-3aUp) | <code>Up</code> | Portable up direction for a logical player. |
| [engine::PlayerButton::X](#api-engine-3a-3aPlayerButton-3a-3aX) | <code>X</code> | Portable arcade/fighter action X; not a physical gamepad-face label. |
| [engine::PlayerButton::Y](#api-engine-3a-3aPlayerButton-3a-3aY) | <code>Y</code> | Portable arcade/fighter action Y; not a physical gamepad-face label. |
| [engine::PlayerButton::Z](#api-engine-3a-3aPlayerButton-3a-3aZ) | <code>Z</code> | Portable arcade/fighter action Z; not a physical gamepad-face label. |
| [engine::PlayerButton::index](#api-engine-3a-3aPlayerButton-3a-3aindex) | <code>const fn index(self) -&gt; usize</code> | Dense zero-based position in [`PlayerButton::ALL`]. |

<a id="api-engine-3a-3aPlayerButton-3a-3aA"></a>

#### `engine::PlayerButton::A`

```rust
A
```

Portable arcade/fighter action A; not a physical gamepad-face label.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L68)

<a id="api-engine-3a-3aPlayerButton-3a-3aALL"></a>

#### `engine::PlayerButton::ALL`

```rust
const ALL: &'static [Self]
```

Implementation bounds:

```rust
impl engine::PlayerButton
```

Every player button, in index order.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L85)

<a id="api-engine-3a-3aPlayerButton-3a-3aB"></a>

#### `engine::PlayerButton::B`

```rust
B
```

Portable arcade/fighter action B; not a physical gamepad-face label.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L70)

<a id="api-engine-3a-3aPlayerButton-3a-3aC"></a>

#### `engine::PlayerButton::C`

```rust
C
```

Portable arcade/fighter action C; not a physical gamepad-face label.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L72)

<a id="api-engine-3a-3aPlayerButton-3a-3aDown"></a>

#### `engine::PlayerButton::Down`

```rust
Down
```

Portable down direction for a logical player.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L64)

<a id="api-engine-3a-3aPlayerButton-3a-3aLeft"></a>

#### `engine::PlayerButton::Left`

```rust
Left
```

Portable left direction for a logical player.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L65)

<a id="api-engine-3a-3aPlayerButton-3a-3aRight"></a>

#### `engine::PlayerButton::Right`

```rust
Right
```

Portable right direction for a logical player.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L66)

<a id="api-engine-3a-3aPlayerButton-3a-3aSelect"></a>

#### `engine::PlayerButton::Select`

```rust
Select
```

Portable Select control for a logical player; the game assigns its behavior.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L80)

<a id="api-engine-3a-3aPlayerButton-3a-3aStart"></a>

#### `engine::PlayerButton::Start`

```rust
Start
```

Portable Start control for a logical player; the game assigns its behavior.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L79)

<a id="api-engine-3a-3aPlayerButton-3a-3aUp"></a>

#### `engine::PlayerButton::Up`

```rust
Up
```

Portable up direction for a logical player.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L63)

<a id="api-engine-3a-3aPlayerButton-3a-3aX"></a>

#### `engine::PlayerButton::X`

```rust
X
```

Portable arcade/fighter action X; not a physical gamepad-face label.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L74)

<a id="api-engine-3a-3aPlayerButton-3a-3aY"></a>

#### `engine::PlayerButton::Y`

```rust
Y
```

Portable arcade/fighter action Y; not a physical gamepad-face label.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L76)

<a id="api-engine-3a-3aPlayerButton-3a-3aZ"></a>

#### `engine::PlayerButton::Z`

```rust
Z
```

Portable arcade/fighter action Z; not a physical gamepad-face label.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L78)

<a id="api-engine-3a-3aPlayerButton-3a-3aindex"></a>

#### `engine::PlayerButton::index`

```rust
const fn index(self) -> usize
```

Implementation bounds:

```rust
impl engine::PlayerButton
```

Dense zero-based position in [`PlayerButton::ALL`](/reference/player-button/#api-engine-3a-3aPlayerButton-3a-3aALL).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L101)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::PlayerButton
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::PlayerButton
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::PlayerButton
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::PlayerButton
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::PlayerButton
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::PlayerButton
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::PlayerButton
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::PlayerButton
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::PlayerButton
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::PlayerButton
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::PlayerButton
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

Read the [input guide](/concepts/input/) for the complete workflow. Follow [Move a sprite](/tutorials/move-a-sprite/) to connect input to retained graphics.
