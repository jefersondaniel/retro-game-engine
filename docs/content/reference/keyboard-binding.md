+++
title = "KeyboardBinding"
[extra]
generated_by = "docs-generator"
+++

Map a physical keyboard position onto a portable control. This lets keyboard input reach the same player, system, or pointer vocabulary as other host input sources. Declare the mapping in `InputConfig`, then read the resulting snapshot during a frame.

For example, Space can mean player one’s action A, and Escape can mean Back. These are game defaults, not localized text-entry mappings. The player slot must exist in the configured player count; invalid declarations are rejected during startup validation.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: keyboard_binding -->

```rust
pub fn keyboard_binding() -> KeyboardBinding {
    KeyboardBinding::player(KeyboardKey::Space, PlayerId::P1, PlayerButton::A)
}
```
<!-- END COMPILED: keyboard_binding -->

Put the binding in `InputConfig::with_keyboard`. Read `ctx.input.players().p1().a()` directly or map that portable control to a named `ActionBinding`.

<a id="api-engine-3a-3aKeyboardBinding"></a>

## API: `engine::KeyboardBinding`

```rust
struct KeyboardBinding
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L192)

Available in the checked configurations: android, libretro, native, wasm.

Static mapping from a physical keyboard key to a portable control.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::KeyboardBinding::field::control](#api-engine-3a-3aKeyboardBinding-3a-3afield-3a-3acontrol) | <code>control: engine::PortableControl</code> | Portable destination control. Player destinations include a logical slot that must exist in InputConfig. |
| [engine::KeyboardBinding::field::key](#api-engine-3a-3aKeyboardBinding-3a-3afield-3a-3akey) | <code>key: engine::KeyboardKey</code> | Physical keyboard position to map, independent of the typed character or active text layout. |
| [engine::KeyboardBinding::new](#api-engine-3a-3aKeyboardBinding-3a-3anew) | <code>const fn new(key: engine::KeyboardKey, control: engine::PortableControl) -&gt; Self</code> | Bind the physical key to an explicitly constructed PortableControl. Startup validation checks the target player slot. |
| [engine::KeyboardBinding::player](#api-engine-3a-3aKeyboardBinding-3a-3aplayer) | <code>const fn player(key: engine::KeyboardKey, player: engine::PlayerId, button: engine::PlayerButton) -&gt; Self</code> | Create a mapping to a particular logical player slot and button. Use engine arcade-style action names rather than assuming physical gamepad face labels. |
| [engine::KeyboardBinding::system](#api-engine-3a-3aKeyboardBinding-3a-3asystem) | <code>const fn system(key: engine::KeyboardKey, button: engine::SystemButton) -&gt; Self</code> | Create a mapping to Back or Menu without assigning a player slot. The game decides what the sampled system request does. |

<a id="api-engine-3a-3aKeyboardBinding-3a-3afield-3a-3acontrol"></a>

#### `engine::KeyboardBinding::field::control`

```rust
control: engine::PortableControl
```

Portable destination control. Player destinations include a logical slot that must exist in InputConfig.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L194)

<a id="api-engine-3a-3aKeyboardBinding-3a-3afield-3a-3akey"></a>

#### `engine::KeyboardBinding::field::key`

```rust
key: engine::KeyboardKey
```

Physical keyboard position to map, independent of the typed character or active text layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L193)

<a id="api-engine-3a-3aKeyboardBinding-3a-3anew"></a>

#### `engine::KeyboardBinding::new`

```rust
const fn new(key: engine::KeyboardKey, control: engine::PortableControl) -> Self
```

Implementation bounds:

```rust
impl engine::KeyboardBinding
```

Bind the physical key to an explicitly constructed PortableControl. Startup validation checks the target player slot.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L198)

<a id="api-engine-3a-3aKeyboardBinding-3a-3aplayer"></a>

#### `engine::KeyboardBinding::player`

```rust
const fn player(key: engine::KeyboardKey, player: engine::PlayerId, button: engine::PlayerButton) -> Self
```

Implementation bounds:

```rust
impl engine::KeyboardBinding
```

Create a mapping to a particular logical player slot and button. Use engine arcade-style action names rather than assuming physical gamepad face labels.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L202)

<a id="api-engine-3a-3aKeyboardBinding-3a-3asystem"></a>

#### `engine::KeyboardBinding::system`

```rust
const fn system(key: engine::KeyboardKey, button: engine::SystemButton) -> Self
```

Implementation bounds:

```rust
impl engine::KeyboardBinding
```

Create a mapping to Back or Menu without assigning a player slot. The game decides what the sampled system request does.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L206)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::KeyboardBinding
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::KeyboardBinding
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::KeyboardBinding
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::KeyboardBinding
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::KeyboardBinding
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::KeyboardBinding
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::KeyboardBinding
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::KeyboardBinding
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::KeyboardBinding
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::KeyboardBinding
```

```rust
impl<Q, K> equivalent::Equivalent<K> for engine::KeyboardBinding where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::KeyboardBinding where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::KeyboardBinding where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::KeyboardBinding where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::KeyboardBinding where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::KeyboardBinding where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::KeyboardBinding where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::KeyboardBinding where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::KeyboardBinding
```

</details>



## Learn More

Read the [input guide](/concepts/input/) for the complete workflow. Follow [Move a sprite](/tutorials/move-a-sprite/) to connect input to retained graphics.
