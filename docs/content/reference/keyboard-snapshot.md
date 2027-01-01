+++
title = "KeyboardSnapshot"
[extra]
generated_by = "docs-generator"
+++

`ctx.input.keyboard()` reports every `KeyboardKey` for the current frame, whether or not a binding uses it. Use it for screens that read keys directly, such as a "press a key" prompt on a controls screen, debug keys, or a game that maps keys to its own controls instead of `PlayerButton`s.

Each key is a `ButtonState`. `pressed` and `released` report the changes the host observed since the previous frame. If it saw both ends of a tap, the key shows as pressed and released even though it is no longer down. `pressed_keys` lists this frame's presses in `KeyboardKey::ALL` order; when the order between keys matters, read `ctx.input.device_events()` instead.

Libretro reports no keyboard, so the snapshot is always empty there. In a browser the canvas must have focus, and some shortcuts never reach the page (see [KeyboardKey](@/reference/keyboard-key.md)).

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: keyboard_snapshot -->

```rust
/// "Press a key" capture: the first key pressed this frame, bound or not.
pub fn captured_key(ctx: &FrameContext<'_>) -> Option<KeyboardKey> {
    ctx.input.keyboard().pressed_keys().next()
}
```
<!-- END COMPILED: keyboard_snapshot -->

<a id="api-engine-3a-3aKeyboardSnapshot"></a>

## API: `engine::KeyboardSnapshot`

```rust
struct KeyboardSnapshot
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard.rs#L51)

Available in the checked configurations: libretro, native, wasm.

Every keyboard key's state this frame, whether or not a binding uses it.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::KeyboardSnapshot::down_keys](#api-engine-3a-3aKeyboardSnapshot-3a-3adown-5fkeys) | <code>fn down_keys(&amp;self) -&gt; impl core::iter::Iterator&lt;Item = engine::KeyboardKey&gt;</code> | Keys held down at this frame's sample, in [`KeyboardKey::ALL`](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aALL) order. |
| [engine::KeyboardSnapshot::key](#api-engine-3a-3aKeyboardSnapshot-3a-3akey) | <code>fn key(&amp;self, key: engine::KeyboardKey) -&gt; engine::ButtonState</code> | The key's state this frame. If the host observes a press followed by a release between frames, it reads as pressed and released but not down. |
| [engine::KeyboardSnapshot::pressed_keys](#api-engine-3a-3aKeyboardSnapshot-3a-3apressed-5fkeys) | <code>fn pressed_keys(&amp;self) -&gt; impl core::iter::Iterator&lt;Item = engine::KeyboardKey&gt;</code> | Keys pressed this frame, in [`KeyboardKey::ALL`](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aALL) order. Use `ctx.input.device_events()` when the order of presses matters. |

<a id="api-engine-3a-3aKeyboardSnapshot-3a-3adown-5fkeys"></a>

#### `engine::KeyboardSnapshot::down_keys`

```rust
fn down_keys(&self) -> impl core::iter::Iterator<Item = engine::KeyboardKey>
```

Implementation bounds:

```rust
impl engine::KeyboardSnapshot
```

Keys held down at this frame's sample, in [`KeyboardKey::ALL`](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aALL) order.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard.rs#L76)

<a id="api-engine-3a-3aKeyboardSnapshot-3a-3akey"></a>

#### `engine::KeyboardSnapshot::key`

```rust
fn key(&self, key: engine::KeyboardKey) -> engine::ButtonState
```

Implementation bounds:

```rust
impl engine::KeyboardSnapshot
```

The key's state this frame. If the host observes a press followed
by a release between frames, it reads as pressed and released
but not down.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard.rs#L61)

<a id="api-engine-3a-3aKeyboardSnapshot-3a-3apressed-5fkeys"></a>

#### `engine::KeyboardSnapshot::pressed_keys`

```rust
fn pressed_keys(&self) -> impl core::iter::Iterator<Item = engine::KeyboardKey>
```

Implementation bounds:

```rust
impl engine::KeyboardSnapshot
```

Keys pressed this frame, in [`KeyboardKey::ALL`](@/reference/keyboard-key.md#api-engine-3a-3aKeyboardKey-3a-3aALL) order. Use
`ctx.input.device_events()` when the order of presses matters.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/keyboard.rs#L71)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::KeyboardSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::KeyboardSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::KeyboardSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::KeyboardSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::KeyboardSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::KeyboardSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::KeyboardSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::KeyboardSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::KeyboardSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::KeyboardSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::KeyboardSnapshot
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

Change which keys drive players with [InputBindings](@/reference/input-bindings.md). Read the [input guide](@/concepts/input.md) for the complete workflow.
