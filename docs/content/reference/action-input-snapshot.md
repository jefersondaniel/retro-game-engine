+++
title = "ActionInputSnapshot"
[extra]
generated_by = "docs-generator"
+++

Store the resolved button states of named actions. The host combines each action’s configured portable controls and calculates edges for their combined state. Game code normally reaches those values through `ctx.input.action(name)`.

The public snapshot type also supports querying an existing value directly. Its default is empty and querying an unknown name returns the default empty `ButtonState`. It has no public game-side setter and does not create bindings when you query it.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: action_input_snapshot -->

```rust
pub fn action_input_snapshot(actions: &engine::ActionInputSnapshot) -> bool {
    actions.action("confirm").pressed()
}
```
<!-- END COMPILED: action_input_snapshot -->

This helper demonstrates the snapshot query itself. In an ordinary `Game::frame`, query `ctx.input.action("confirm")`; declare that name through `ActionBinding` in your input configuration.

<a id="api-engine-3a-3aActionInputSnapshot"></a>

## API: `engine::ActionInputSnapshot`

```rust
struct ActionInputSnapshot
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L380)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::ActionInputSnapshot::action](#api-engine-3a-3aActionInputSnapshot-3a-3aaction) | <code>fn action(&amp;self, name: &amp;str) -&gt; engine::ButtonState</code> | Return the resolved state for the named action, or an empty ButtonState for an unknown name. Ordinary game code accesses the current host-resolved value through FrameContext.input.action. |

<a id="api-engine-3a-3aActionInputSnapshot-3a-3aaction"></a>

#### `engine::ActionInputSnapshot::action`

```rust
fn action(&self, name: &str) -> engine::ButtonState
```

Implementation bounds:

```rust
impl engine::ActionInputSnapshot
```

Return the resolved state for the named action, or an empty ButtonState for an unknown name. Ordinary game code accesses the current host-resolved value through FrameContext.input.action.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L391)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::ActionInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::ActionInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::ActionInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::ActionInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::ActionInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::ActionInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::ActionInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::ActionInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::ActionInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::ActionInputSnapshot where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::ActionInputSnapshot where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::ActionInputSnapshot where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::ActionInputSnapshot where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::ActionInputSnapshot where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::ActionInputSnapshot where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::ActionInputSnapshot where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::ActionInputSnapshot
```

</details>



## Learn More

Read the [input guide](/concepts/input/) for the complete workflow. Follow [Move a sprite](/tutorials/move-a-sprite/) to connect input to retained graphics.
