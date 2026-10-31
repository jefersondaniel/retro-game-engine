+++
title = "SystemButton"
[extra]
generated_by = "docs-generator"
+++

Name a system-level navigation control such as Back or Menu. These controls do not belong to a particular player slot, which makes them convenient for application-level navigation and pause-menu behavior.

The enum describes intent, not a built-in action. Pressing Back does not automatically quit, and Menu does not automatically pause simulation. Your game handles their sampled states and may issue a `HostEffect` when an actual host action is appropriate.

Where they come from: keys you bind with `KeyboardBinding::system`, Android's Back and Menu keys, and on libretro the RetroPad's L3 (Back) and R3 (Menu) on any port, which players can remap in the frontend.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: system_button -->

```rust
pub fn system_button() -> KeyboardBinding {
    KeyboardBinding::system(KeyboardKey::Escape, SystemButton::Back)
}
```
<!-- END COMPILED: system_button -->

Include this mapping in startup input configuration, then read `ctx.input.system().back().pressed()` from a frame callback.

<a id="api-engine-3a-3aSystemButton"></a>

## API: `engine::SystemButton`

```rust
enum SystemButton
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L45)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::SystemButton::ALL](#api-engine-3a-3aSystemButton-3a-3aALL) | <code>const ALL: &amp;'static [Self]</code> | Every system button, in index order. |
| [engine::SystemButton::Back](#api-engine-3a-3aSystemButton-3a-3aBack) | <code>Back</code> | Portable navigation-back intent. The game decides whether it leaves a screen, closes a menu, or requests host quit. |
| [engine::SystemButton::Menu](#api-engine-3a-3aSystemButton-3a-3aMenu) | <code>Menu</code> | Portable menu intent. The game owns menu visibility and any resulting pause policy. |
| [engine::SystemButton::index](#api-engine-3a-3aSystemButton-3a-3aindex) | <code>const fn index(self) -&gt; usize</code> | Dense zero-based position in [`SystemButton::ALL`]. |

<a id="api-engine-3a-3aSystemButton-3a-3aALL"></a>

#### `engine::SystemButton::ALL`

```rust
const ALL: &'static [Self]
```

Implementation bounds:

```rust
impl engine::SystemButton
```

Every system button, in index order.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L52)

<a id="api-engine-3a-3aSystemButton-3a-3aBack"></a>

#### `engine::SystemButton::Back`

```rust
Back
```

Portable navigation-back intent. The game decides whether it leaves a screen, closes a menu, or requests host quit.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L46)

<a id="api-engine-3a-3aSystemButton-3a-3aMenu"></a>

#### `engine::SystemButton::Menu`

```rust
Menu
```

Portable menu intent. The game owns menu visibility and any resulting pause policy.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L47)

<a id="api-engine-3a-3aSystemButton-3a-3aindex"></a>

#### `engine::SystemButton::index`

```rust
const fn index(self) -> usize
```

Implementation bounds:

```rust
impl engine::SystemButton
```

Dense zero-based position in [`SystemButton::ALL`](/reference/system-button/#api-engine-3a-3aSystemButton-3a-3aALL).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L55)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::SystemButton
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::SystemButton
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::SystemButton
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::SystemButton
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::SystemButton
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::SystemButton
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::SystemButton
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::SystemButton
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::SystemButton
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::SystemButton
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::SystemButton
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
