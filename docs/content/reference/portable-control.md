+++
title = "PortableControl"
[extra]
generated_by = "docs-generator"
+++

Select a system, player, or pointer control using one value. Keyboard bindings map into this enum, and named action bindings refer to the same enum. It connects physical input declarations to the game’s portable control vocabulary.

The `Player` variant includes a `PlayerId` because a button name alone cannot identify whose input it is. System and pointer variants are shared controls without a player slot. Use the dedicated binding constructors for common cases, or construct this enum when assembling bindings from your own static configuration.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: portable_control -->

```rust
pub fn portable_control() -> ActionBinding {
    ActionBinding::new(
        "jump",
        PortableControl::Player {
            player: PlayerId::P1,
            button: PlayerButton::A,
        },
    )
}
```
<!-- END COMPILED: portable_control -->

This selects a control; it does not report whether the control is pressed. Read the resulting snapshot after the host has sampled and resolved input.

<a id="api-engine-3a-3aPortableControl"></a>

## API: `engine::PortableControl`

```rust
enum PortableControl
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L75)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::PortableControl::Player](#api-engine-3a-3aPortableControl-3a-3aPlayer) | <code>Player { player: engine::PlayerId, button: engine::PlayerButton }</code> | A logical player slot paired with one of its portable directional/action buttons. |
| [engine::PortableControl::Player::field::button](#api-engine-3a-3aPortableControl-3a-3aPlayer-3a-3afield-3a-3abutton) | <code>button: engine::PlayerButton</code> | Directional or arcade-style action button belonging to that slot. |
| [engine::PortableControl::Player::field::player](#api-engine-3a-3aPortableControl-3a-3aPlayer-3a-3afield-3a-3aplayer) | <code>player: engine::PlayerId</code> | Logical player slot, which must fall inside the configured player count. |
| [engine::PortableControl::Pointer](#api-engine-3a-3aPortableControl-3a-3aPointer) | <code>Pointer(engine::PointerButton)</code> | A primary pointer control without a player slot; query pointer position separately. |
| [engine::PortableControl::Pointer::field::0](#api-engine-3a-3aPortableControl-3a-3aPointer-3a-3afield-3a-3a0) | <code>0: engine::PointerButton</code> | The portable primary pointer button to bind. |
| [engine::PortableControl::System](#api-engine-3a-3aPortableControl-3a-3aSystem) | <code>System(engine::SystemButton)</code> | A system-wide Back or Menu control without a player slot. |
| [engine::PortableControl::System::field::0](#api-engine-3a-3aPortableControl-3a-3aSystem-3a-3afield-3a-3a0) | <code>0: engine::SystemButton</code> | The portable Back/Menu control to bind. |

<a id="api-engine-3a-3aPortableControl-3a-3aPlayer"></a>

#### `engine::PortableControl::Player`

```rust
Player { player: engine::PlayerId, button: engine::PlayerButton }
```

A logical player slot paired with one of its portable directional/action buttons.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L77)

<a id="api-engine-3a-3aPortableControl-3a-3aPlayer-3a-3afield-3a-3abutton"></a>

#### `engine::PortableControl::Player::field::button`

```rust
button: engine::PlayerButton
```

Directional or arcade-style action button belonging to that slot.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L79)

<a id="api-engine-3a-3aPortableControl-3a-3aPlayer-3a-3afield-3a-3aplayer"></a>

#### `engine::PortableControl::Player::field::player`

```rust
player: engine::PlayerId
```

Logical player slot, which must fall inside the configured player count.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L78)

<a id="api-engine-3a-3aPortableControl-3a-3aPointer"></a>

#### `engine::PortableControl::Pointer`

```rust
Pointer(engine::PointerButton)
```

A primary pointer control without a player slot; query pointer position separately.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L81)

<a id="api-engine-3a-3aPortableControl-3a-3aPointer-3a-3afield-3a-3a0"></a>

#### `engine::PortableControl::Pointer::field::0`

```rust
0: engine::PointerButton
```

The portable primary pointer button to bind.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L81)

<a id="api-engine-3a-3aPortableControl-3a-3aSystem"></a>

#### `engine::PortableControl::System`

```rust
System(engine::SystemButton)
```

A system-wide Back or Menu control without a player slot.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L76)

<a id="api-engine-3a-3aPortableControl-3a-3aSystem-3a-3afield-3a-3a0"></a>

#### `engine::PortableControl::System::field::0`

```rust
0: engine::SystemButton
```

The portable Back/Menu control to bind.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L76)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::PortableControl
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::PortableControl
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::PortableControl
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::PortableControl
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::PortableControl
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::PortableControl
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::PortableControl
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::PortableControl
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::PortableControl
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::PortableControl
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::PortableControl
```

```rust
impl<Q, K> equivalent::Equivalent<K> for engine::PortableControl where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::PortableControl where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::PortableControl where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::PortableControl where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::PortableControl where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::PortableControl where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::PortableControl where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::PortableControl where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::PortableControl
```

</details>



## Learn More

Read the [input guide](/concepts/input/) for the complete workflow. Follow [Move a sprite](/tutorials/move-a-sprite/) to connect input to retained graphics.
