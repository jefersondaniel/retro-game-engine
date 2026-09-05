+++
title = "SystemInputSnapshot"
[extra]
generated_by = "docs-generator"
+++

Read portable Back and Menu requests that are separate from an individual player’s action buttons. Keeping them in a system snapshot gives game code one place to handle navigation such as opening a pause menu.

The snapshot reports button state; it does not automatically pause the game or quit the host. Your game decides the response. Configure suitable keyboard defaults, and use the same queries when another host supplies these system controls.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: system_input_snapshot -->

```rust
pub fn system_input_snapshot(ctx: &FrameContext<'_>) -> bool {
    ctx.input.system().menu().pressed()
}
```
<!-- END COMPILED: system_input_snapshot -->

A game can toggle its own pause-menu state when this returns true. Use a held-state query only if the intended interaction should continue while the control remains down.

<a id="api-engine-3a-3aSystemInputSnapshot"></a>

## API: `engine::SystemInputSnapshot`

```rust
struct SystemInputSnapshot
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L131)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::SystemInputSnapshot::back](#api-engine-3a-3aSystemInputSnapshot-3a-3aback) | <code>fn back(&amp;self) -&gt; engine::ButtonState</code> | Read the portable Back button state. A pressed edge can navigate to a previous game screen without automatically quitting the host. |
| [engine::SystemInputSnapshot::button](#api-engine-3a-3aSystemInputSnapshot-3a-3abutton) | <code>fn button(&amp;self, button: engine::SystemButton) -&gt; engine::ButtonState</code> | Read Back or Menu by enum. The state does not perform the action; game code chooses the response. |
| [engine::SystemInputSnapshot::menu](#api-engine-3a-3aSystemInputSnapshot-3a-3amenu) | <code>fn menu(&amp;self) -&gt; engine::ButtonState</code> | Read the portable Menu button state. A pressed edge can toggle a game-owned pause menu. |

<a id="api-engine-3a-3aSystemInputSnapshot-3a-3aback"></a>

#### `engine::SystemInputSnapshot::back`

```rust
fn back(&self) -> engine::ButtonState
```

Implementation bounds:

```rust
impl engine::SystemInputSnapshot
```

Read the portable Back button state. A pressed edge can navigate to a previous game screen without automatically quitting the host.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L148)

<a id="api-engine-3a-3aSystemInputSnapshot-3a-3abutton"></a>

#### `engine::SystemInputSnapshot::button`

```rust
fn button(&self, button: engine::SystemButton) -> engine::ButtonState
```

Implementation bounds:

```rust
impl engine::SystemInputSnapshot
```

Read Back or Menu by enum. The state does not perform the action; game code chooses the response.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L141)

<a id="api-engine-3a-3aSystemInputSnapshot-3a-3amenu"></a>

#### `engine::SystemInputSnapshot::menu`

```rust
fn menu(&self) -> engine::ButtonState
```

Implementation bounds:

```rust
impl engine::SystemInputSnapshot
```

Read the portable Menu button state. A pressed edge can toggle a game-owned pause menu.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L152)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::SystemInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::SystemInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::SystemInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::SystemInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::SystemInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::SystemInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::SystemInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::SystemInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::SystemInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::SystemInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::SystemInputSnapshot
```

```rust
impl<Q, K> equivalent::Equivalent<K> for engine::SystemInputSnapshot where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::SystemInputSnapshot where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::SystemInputSnapshot where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::SystemInputSnapshot where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::SystemInputSnapshot where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::SystemInputSnapshot where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::SystemInputSnapshot where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::SystemInputSnapshot where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::SystemInputSnapshot
```

</details>



## Learn More

Read the [input guide](/concepts/input/) for the complete workflow. Follow [Move a sprite](/tutorials/move-a-sprite/) to connect input to retained graphics.
