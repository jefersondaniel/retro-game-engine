+++
title = "InputBindings"
[extra]
generated_by = "docs-generator"
+++

`ctx.input_bindings` holds the keyboard bindings and controller assignment in use. It starts from the keyboard bindings in `InputConfig`, with slot 0 driving P1, slot 1 driving P2, and so on up to the player count. Extra slots start unassigned. Change it from a controls screen, or when loading the player's saved settings. Changes take effect from the next frame's input.

`set_keyboard` replaces the whole binding list and checks it like `InputConfig` does: at most `MAX_KEYBOARD_BINDINGS` entries, and only declared players. `reset_keyboard` restores the declared defaults. `set_controller_player` makes a slot drive another player, or none; several slots may drive one player. Keys and pads held when a change takes effect drive nothing until they are released, so a held button does not jump to its new control.

Saving bindings is up to the game. `KeyboardKey::code` gives a stable name per key; store your list with `ctx.storage` and apply it at startup. On libretro the frontend remaps the RetroPad itself, so a pad configuration screen is usually not needed there.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: input_bindings -->

```rust
/// Bind the key the player just pressed to P1's A button, keeping the rest.
pub fn rebind_p1_a(ctx: &mut FrameContext<'_>, key: KeyboardKey) -> anyhow::Result<()> {
    let mut bindings: Vec<KeyboardBinding> = ctx
        .input_bindings
        .keyboard()
        .iter()
        .copied()
        .filter(|binding| {
            binding.control
                != PortableControl::Player {
                    player: PlayerId::P1,
                    button: PlayerButton::A,
                }
        })
        .collect();
    bindings.push(KeyboardBinding::player(key, PlayerId::P1, PlayerButton::A));
    ctx.input_bindings.set_keyboard(&bindings)
}

/// Let the second pad drive player 1 as well.
pub fn share_p1(ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
    ctx.input_bindings
        .set_controller_player(ControllerSlot::from_index(1), Some(PlayerId::P1))
}
```
<!-- END COMPILED: input_bindings -->

<a id="api-engine-3a-3aInputBindings"></a>

## API: `engine::InputBindings`

```rust
struct InputBindings
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/bindings.rs#L20)

Available in the checked configurations: libretro, native, wasm.

Keyboard bindings and controller-to-player assignment the game can change
while it runs.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::InputBindings::controller_player](#api-engine-3a-3aInputBindings-3a-3acontroller-5fplayer) | <code>fn controller_player(&amp;self, slot: engine::ControllerSlot) -&gt; core::option::Option&lt;engine::PlayerId&gt;</code> | The player a controller slot drives through the default controller mapping, if any. |
| [engine::InputBindings::for_host_config](#api-engine-3a-3aInputBindings-3a-3afor-5fhost-5fconfig) | <code>fn for_host_config(config: &amp;engine::ValidatedInputConfig) -&gt; Self</code> | The bindings a game starts with: `InputConfig`'s keyboard bindings and slot 0 driving P1, slot 1 P2, and so on up to the declared players. |
| [engine::InputBindings::keyboard](#api-engine-3a-3aInputBindings-3a-3akeyboard) | <code>fn keyboard(&amp;self) -&gt; &amp;[engine::KeyboardBinding]</code> | The keyboard bindings in use. |
| [engine::InputBindings::reset_controller_players](#api-engine-3a-3aInputBindings-3a-3areset-5fcontroller-5fplayers) | <code>fn reset_controller_players(&amp;mut self)</code> | Restore slot 0 driving P1, slot 1 driving P2, and so on up to the declared player count. Leave extra slots unassigned. |
| [engine::InputBindings::reset_keyboard](#api-engine-3a-3aInputBindings-3a-3areset-5fkeyboard) | <code>fn reset_keyboard(&amp;mut self)</code> | Restore the keyboard bindings declared in `InputConfig`. |
| [engine::InputBindings::set_controller_player](#api-engine-3a-3aInputBindings-3a-3aset-5fcontroller-5fplayer) | <code>fn set_controller_player(&amp;mut self, slot: engine::ControllerSlot, player: core::option::Option&lt;engine::PlayerId&gt;) -&gt; anyhow::Result&lt;()&gt;</code> | Make a controller slot drive another player, or none. Several slots may drive one player. The slot drives nothing until its buttons and sticks are released. |
| [engine::InputBindings::set_keyboard](#api-engine-3a-3aInputBindings-3a-3aset-5fkeyboard) | <code>fn set_keyboard(&amp;mut self, bindings: &amp;[engine::KeyboardBinding]) -&gt; anyhow::Result&lt;()&gt;</code> | Replace the keyboard bindings, validated like `InputConfig`. Keys held when the change takes effect drive no control until released. |

<a id="api-engine-3a-3aInputBindings-3a-3acontroller-5fplayer"></a>

#### `engine::InputBindings::controller_player`

```rust
fn controller_player(&self, slot: engine::ControllerSlot) -> core::option::Option<engine::PlayerId>
```

Implementation bounds:

```rust
impl engine::InputBindings
```

The player a controller slot drives through the default controller
mapping, if any.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/bindings.rs#L70)

<a id="api-engine-3a-3aInputBindings-3a-3afor-5fhost-5fconfig"></a>

#### `engine::InputBindings::for_host_config`

```rust
fn for_host_config(config: &engine::ValidatedInputConfig) -> Self
```

Implementation bounds:

```rust
impl engine::InputBindings
```

The bindings a game starts with: `InputConfig`'s keyboard bindings and
slot 0 driving P1, slot 1 P2, and so on up to the declared players.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/bindings.rs#L33)

<a id="api-engine-3a-3aInputBindings-3a-3akeyboard"></a>

#### `engine::InputBindings::keyboard`

```rust
fn keyboard(&self) -> &[engine::KeyboardBinding]
```

Implementation bounds:

```rust
impl engine::InputBindings
```

The keyboard bindings in use.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/bindings.rs#L47)

<a id="api-engine-3a-3aInputBindings-3a-3areset-5fcontroller-5fplayers"></a>

#### `engine::InputBindings::reset_controller_players`

```rust
fn reset_controller_players(&mut self)
```

Implementation bounds:

```rust
impl engine::InputBindings
```

Restore slot 0 driving P1, slot 1 driving P2, and so on up to
the declared player count. Leave extra slots unassigned.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/bindings.rs#L102)

<a id="api-engine-3a-3aInputBindings-3a-3areset-5fkeyboard"></a>

#### `engine::InputBindings::reset_keyboard`

```rust
fn reset_keyboard(&mut self)
```

Implementation bounds:

```rust
impl engine::InputBindings
```

Restore the keyboard bindings declared in `InputConfig`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/bindings.rs#L62)

<a id="api-engine-3a-3aInputBindings-3a-3aset-5fcontroller-5fplayer"></a>

#### `engine::InputBindings::set_controller_player`

```rust
fn set_controller_player(&mut self, slot: engine::ControllerSlot, player: core::option::Option<engine::PlayerId>) -> anyhow::Result<()>
```

Implementation bounds:

```rust
impl engine::InputBindings
```

Make a controller slot drive another player, or none. Several slots
may drive one player. The slot drives nothing until its buttons and
sticks are released.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/bindings.rs#L77)

<a id="api-engine-3a-3aInputBindings-3a-3aset-5fkeyboard"></a>

#### `engine::InputBindings::set_keyboard`

```rust
fn set_keyboard(&mut self, bindings: &[engine::KeyboardBinding]) -> anyhow::Result<()>
```

Implementation bounds:

```rust
impl engine::InputBindings
```

Replace the keyboard bindings, validated like `InputConfig`. Keys
held when the change takes effect drive no control until released.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/bindings.rs#L53)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::InputBindings
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::InputBindings
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::InputBindings
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::InputBindings
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::InputBindings
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::InputBindings
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::InputBindings
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::InputBindings
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::InputBindings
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

Capture keys with [KeyboardSnapshot](@/reference/keyboard-snapshot.md) and buttons with [controller snapshots](@/reference/controller-snapshot.md). Read the [input guide](@/concepts/input.md) for the complete workflow.
