+++
title = "InputConfig"
[extra]
generated_by = "docs-generator"
+++

Declare the controls your game understands before it starts. `InputConfig` chooses player slots, keyboard-to-control bindings, and optional names such as `"jump"`. Return it in `GameConfig::input` so the host can sample devices into the same portable vocabulary.

The default declares one player and no keyboard or named-action bindings. Bindings are static slices; they are startup declarations rather than a runtime rebinding system. Multiple controls may contribute to one named action. Keyboard bindings map physical positions, not typed characters.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: input_config -->

```rust
pub fn input_config() -> InputConfig {
    const KEYS: &[KeyboardBinding] = &[KeyboardBinding::player(
        KeyboardKey::Space,
        PlayerId::P1,
        PlayerButton::A,
    )];
    const ACTIONS: &[ActionBinding] =
        &[ActionBinding::player("jump", PlayerId::P1, PlayerButton::A)];
    InputConfig::default()
        .with_keyboard(KEYS)
        .with_actions(ACTIONS)
}
```
<!-- END COMPILED: input_config -->

Use `ctx.input.action("jump").pressed()` for an edge, or `.is_down()` for a held control. The host validates player counts and binding limits at startup. Keyboard controls must be declared; naming an action alone does not assign a keyboard key.

<a id="api-engine-3a-3aInputConfig"></a>

## API: `engine::InputConfig`

```rust
struct InputConfig
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L238)

Available in the checked configurations: android, libretro, native, wasm.

Static input configuration returned from `Game::config()`.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::InputConfig::action_bindings](#api-engine-3a-3aInputConfig-3a-3aaction-5fbindings) | <code>const fn action_bindings(self) -&gt; &amp;'static [engine::ActionBinding]</code> | Return the static action-name-to-control mappings. This inspects declarations rather than sampled button state. |
| [engine::InputConfig::field::action_bindings](#api-engine-3a-3aInputConfig-3a-3afield-3a-3aaction-5fbindings) | <code>action_bindings: &amp;'static [engine::ActionBinding]</code> | Static named-action mappings, empty by default. Action names must be declared here before snapshot queries can return a nonempty resolved state. |
| [engine::InputConfig::field::keyboard_bindings](#api-engine-3a-3aInputConfig-3a-3afield-3a-3akeyboard-5fbindings) | <code>keyboard_bindings: &amp;'static [engine::KeyboardBinding]</code> | Static physical-key mappings, empty by default. The host uses these declarations before delivering input snapshots. |
| [engine::InputConfig::keyboard_bindings](#api-engine-3a-3aInputConfig-3a-3akeyboard-5fbindings) | <code>const fn keyboard_bindings(self) -&gt; &amp;'static [engine::KeyboardBinding]</code> | Return the configured static keyboard mappings for inspection. Empty by default. |
| [engine::InputConfig::player_count](#api-engine-3a-3aInputConfig-3a-3aplayer-5fcount) | <code>const fn player_count(self) -&gt; usize</code> | Return the declared logical player count. It is not the number of currently connected controllers. |
| [engine::InputConfig::validate](#api-engine-3a-3aInputConfig-3a-3avalidate) | <code>fn validate(self) -&gt; anyhow::Result&lt;engine::ValidatedInputConfig&gt;</code> | Check player count, binding counts, unique-action count and referenced player slots. Returns the validated configuration used during host startup, or an actionable error. This does not sample hardware. |
| [engine::InputConfig::with_actions](#api-engine-3a-3aInputConfig-3a-3awith-5factions) | <code>const fn with_actions(self, bindings: &amp;'static [engine::ActionBinding]) -&gt; Self</code> | Replace the static named-action declarations. Multiple controls may contribute to one action name; their held states are combined. |
| [engine::InputConfig::with_keyboard](#api-engine-3a-3aInputConfig-3a-3awith-5fkeyboard) | <code>const fn with_keyboard(self, bindings: &amp;'static [engine::KeyboardBinding]) -&gt; Self</code> | Replace the static keyboard-to-portable-control declarations. These are startup defaults, not a runtime rebinding operation. |
| [engine::InputConfig::with_player_count](#api-engine-3a-3aInputConfig-3a-3awith-5fplayer-5fcount) | <code>const fn with_player_count(self, count: usize) -&gt; Self</code> | Return configuration with the requested logical slot count. Validation requires 1 through MAX_PLAYERS; this builder does not connect controllers or validate immediately. |

<a id="api-engine-3a-3aInputConfig-3a-3aaction-5fbindings"></a>

#### `engine::InputConfig::action_bindings`

```rust
const fn action_bindings(self) -> &'static [engine::ActionBinding]
```

Implementation bounds:

```rust
impl engine::InputConfig
```

Return the static action-name-to-control mappings. This inspects declarations rather than sampled button state.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L268)

<a id="api-engine-3a-3aInputConfig-3a-3afield-3a-3aaction-5fbindings"></a>

#### `engine::InputConfig::field::action_bindings`

```rust
action_bindings: &'static [engine::ActionBinding]
```

Static named-action mappings, empty by default. Action names must be declared here before snapshot queries can return a nonempty resolved state.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L240)

<a id="api-engine-3a-3aInputConfig-3a-3afield-3a-3akeyboard-5fbindings"></a>

#### `engine::InputConfig::field::keyboard_bindings`

```rust
keyboard_bindings: &'static [engine::KeyboardBinding]
```

Static physical-key mappings, empty by default. The host uses these declarations before delivering input snapshots.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L239)

<a id="api-engine-3a-3aInputConfig-3a-3akeyboard-5fbindings"></a>

#### `engine::InputConfig::keyboard_bindings`

```rust
const fn keyboard_bindings(self) -> &'static [engine::KeyboardBinding]
```

Implementation bounds:

```rust
impl engine::InputConfig
```

Return the configured static keyboard mappings for inspection. Empty by default.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L259)

<a id="api-engine-3a-3aInputConfig-3a-3aplayer-5fcount"></a>

#### `engine::InputConfig::player_count`

```rust
const fn player_count(self) -> usize
```

Implementation bounds:

```rust
impl engine::InputConfig
```

Return the declared logical player count. It is not the number of currently connected controllers.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L250)

<a id="api-engine-3a-3aInputConfig-3a-3avalidate"></a>

#### `engine::InputConfig::validate`

```rust
fn validate(self) -> anyhow::Result<engine::ValidatedInputConfig>
```

Implementation bounds:

```rust
impl engine::InputConfig
```

Check player count, binding counts, unique-action count and referenced player slots. Returns the validated configuration used during host startup, or an actionable error. This does not sample hardware.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L272)

<a id="api-engine-3a-3aInputConfig-3a-3awith-5factions"></a>

#### `engine::InputConfig::with_actions`

```rust
const fn with_actions(self, bindings: &'static [engine::ActionBinding]) -> Self
```

Implementation bounds:

```rust
impl engine::InputConfig
```

Replace the static named-action declarations. Multiple controls may contribute to one action name; their held states are combined.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L263)

<a id="api-engine-3a-3aInputConfig-3a-3awith-5fkeyboard"></a>

#### `engine::InputConfig::with_keyboard`

```rust
const fn with_keyboard(self, bindings: &'static [engine::KeyboardBinding]) -> Self
```

Implementation bounds:

```rust
impl engine::InputConfig
```

Replace the static keyboard-to-portable-control declarations. These are startup defaults, not a runtime rebinding operation.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L254)

<a id="api-engine-3a-3aInputConfig-3a-3awith-5fplayer-5fcount"></a>

#### `engine::InputConfig::with_player_count`

```rust
const fn with_player_count(self, count: usize) -> Self
```

Implementation bounds:

```rust
impl engine::InputConfig
```

Return configuration with the requested logical slot count. Validation requires 1 through MAX_PLAYERS; this builder does not connect controllers or validate immediately.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L245)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::InputConfig::impl::core::default::Default::default](#api-engine-3a-3aInputConfig-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault) | <code>fn default() -&gt; Self</code> | Implementation of [core::default::Default](https://doc.rust-lang.org/stable/core/default/trait.Default.html). |

<a id="api-engine-3a-3aInputConfig-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault"></a>

#### `engine::InputConfig::impl::core::default::Default::default`

```rust
fn default() -> Self
```

Implementation bounds:

```rust
impl core::default::Default for engine::InputConfig
```



[Trait documentation: `core::default::Default`](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L328)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::InputConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::InputConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::InputConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::InputConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::InputConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::InputConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::InputConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::InputConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::InputConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::InputConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::InputConfig
```

```rust
impl<Q, K> equivalent::Equivalent<K> for engine::InputConfig where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::InputConfig where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::InputConfig where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::InputConfig where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::InputConfig where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::InputConfig where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::InputConfig where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::InputConfig where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::InputConfig
```

</details>



## Learn More

Read the [input guide](/concepts/input/) for the complete workflow. Follow [Move a sprite](/tutorials/move-a-sprite/) to connect input to retained graphics.
