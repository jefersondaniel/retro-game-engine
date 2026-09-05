+++
title = "ActionBinding"
[extra]
generated_by = "docs-generator"
+++

Give gameplay meaning to a portable control without scattering button choices throughout game logic. An action such as `"confirm"` or `"jump"` can be read by name from `SampledInputs`, while its binding stays in startup configuration.

Several bindings may share an action name; the action is held while any bound control is down. Its pressed and released edges follow the combined state, so releasing one of two held controls does not release the action. This layer is optional: direct player and system queries remain available.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: action_binding -->

```rust
pub fn action_binding() -> ActionBinding {
    ActionBinding::player("jump", PlayerId::P1, PlayerButton::A)
}
```
<!-- END COMPILED: action_binding -->

Add the result to `InputConfig::with_actions` and configure the underlying keyboard mapping if needed. An undeclared name queried with `ctx.input.action(name)` returns an empty button state.

<a id="api-engine-3a-3aActionBinding"></a>

## API: `engine::ActionBinding`

```rust
struct ActionBinding
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L213)

Available in the checked configurations: android, libretro, native, wasm.

Static mapping from a named game action to a portable control.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::ActionBinding::field::action](#api-engine-3a-3aActionBinding-3a-3afield-3a-3aaction) | <code>action: &amp;'static str</code> | Static game-facing action name, such as jump. Several bindings may share a name and combine their held state. |
| [engine::ActionBinding::field::control](#api-engine-3a-3aActionBinding-3a-3afield-3a-3acontrol) | <code>control: engine::PortableControl</code> | Portable destination control. Player destinations include a logical slot that must exist in InputConfig. |
| [engine::ActionBinding::new](#api-engine-3a-3aActionBinding-3a-3anew) | <code>const fn new(action: &amp;'static str, control: engine::PortableControl) -&gt; Self</code> | Bind a static action name to an explicitly constructed PortableControl. This does not assign a keyboard key by itself. |
| [engine::ActionBinding::player](#api-engine-3a-3aActionBinding-3a-3aplayer) | <code>const fn player(action: &amp;'static str, player: engine::PlayerId, button: engine::PlayerButton) -&gt; Self</code> | Create a mapping to a particular logical player slot and button. Use engine arcade-style action names rather than assuming physical gamepad face labels. |
| [engine::ActionBinding::pointer](#api-engine-3a-3aActionBinding-3a-3apointer) | <code>const fn pointer(action: &amp;'static str, button: engine::PointerButton) -&gt; Self</code> | Bind a named action to the primary portable pointer button. Query pointer position separately when the action needs a hit-test location. |
| [engine::ActionBinding::system](#api-engine-3a-3aActionBinding-3a-3asystem) | <code>const fn system(action: &amp;'static str, button: engine::SystemButton) -&gt; Self</code> | Create a mapping to Back or Menu without assigning a player slot. The game decides what the sampled system request does. |

<a id="api-engine-3a-3aActionBinding-3a-3afield-3a-3aaction"></a>

#### `engine::ActionBinding::field::action`

```rust
action: &'static str
```

Static game-facing action name, such as jump. Several bindings may share a name and combine their held state.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L214)

<a id="api-engine-3a-3aActionBinding-3a-3afield-3a-3acontrol"></a>

#### `engine::ActionBinding::field::control`

```rust
control: engine::PortableControl
```

Portable destination control. Player destinations include a logical slot that must exist in InputConfig.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L215)

<a id="api-engine-3a-3aActionBinding-3a-3anew"></a>

#### `engine::ActionBinding::new`

```rust
const fn new(action: &'static str, control: engine::PortableControl) -> Self
```

Implementation bounds:

```rust
impl engine::ActionBinding
```

Bind a static action name to an explicitly constructed PortableControl. This does not assign a keyboard key by itself.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L219)

<a id="api-engine-3a-3aActionBinding-3a-3aplayer"></a>

#### `engine::ActionBinding::player`

```rust
const fn player(action: &'static str, player: engine::PlayerId, button: engine::PlayerButton) -> Self
```

Implementation bounds:

```rust
impl engine::ActionBinding
```

Create a mapping to a particular logical player slot and button. Use engine arcade-style action names rather than assuming physical gamepad face labels.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L227)

<a id="api-engine-3a-3aActionBinding-3a-3apointer"></a>

#### `engine::ActionBinding::pointer`

```rust
const fn pointer(action: &'static str, button: engine::PointerButton) -> Self
```

Implementation bounds:

```rust
impl engine::ActionBinding
```

Bind a named action to the primary portable pointer button. Query pointer position separately when the action needs a hit-test location.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L231)

<a id="api-engine-3a-3aActionBinding-3a-3asystem"></a>

#### `engine::ActionBinding::system`

```rust
const fn system(action: &'static str, button: engine::SystemButton) -> Self
```

Implementation bounds:

```rust
impl engine::ActionBinding
```

Create a mapping to Back or Menu without assigning a player slot. The game decides what the sampled system request does.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L223)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::ActionBinding
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::ActionBinding
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::ActionBinding
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::ActionBinding
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::ActionBinding
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::ActionBinding
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::ActionBinding
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::ActionBinding
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::ActionBinding
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::ActionBinding
```

```rust
impl<Q, K> equivalent::Equivalent<K> for engine::ActionBinding where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::ActionBinding where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::ActionBinding where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::ActionBinding where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::ActionBinding where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::ActionBinding where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::ActionBinding where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::ActionBinding where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::ActionBinding
```

</details>



## Learn More

Read the [input guide](/concepts/input/) for the complete workflow. Follow [Move a sprite](/tutorials/move-a-sprite/) to connect input to retained graphics.
