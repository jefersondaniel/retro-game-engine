+++
title = "PlayerId"
[extra]
generated_by = "docs-generator"
+++

Identify a configured player slot, independent of the operating system’s device identifier. `P1` is slot zero, `P2` is slot one, and so on. Use the same ID in control declarations and snapshot lookup to keep multiplayer input consistent.

Creating a `PlayerId` does not allocate a player or validate that the slot exists. `InputConfig::with_player_count` declares available slots; `PlayerInputSet::player` returns `None` for a slot outside that set. Input bindings are validated against that count during startup.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: player_id -->

```rust
pub fn player_id(ctx: &FrameContext<'_>, slot: usize) -> bool {
    ctx.input
        .players()
        .player(PlayerId::from_index(slot))
        .is_some_and(|player| player.start().pressed())
}
```
<!-- END COMPILED: player_id -->

Use named constants for the first four slots when that improves readability. The arbitrary-index constructor supports the remaining slots up to the configured limit.

<a id="api-engine-3a-3aPlayerId"></a>

## API: `engine::PlayerId`

```rust
struct PlayerId
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L22)

Available in the checked configurations: android, libretro, native, wasm.

Zero-based portable player slot identifier.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::PlayerId::P1](#api-engine-3a-3aPlayerId-3a-3aP1) | <code>const P1: Self</code> | The first logical player slot, zero-based index 0. Every valid InputConfig includes this slot. |
| [engine::PlayerId::P2](#api-engine-3a-3aPlayerId-3a-3aP2) | <code>const P2: Self</code> | The second logical player slot, zero-based index 1. Configure at least two players before binding to it. |
| [engine::PlayerId::P3](#api-engine-3a-3aPlayerId-3a-3aP3) | <code>const P3: Self</code> | The third logical player slot, zero-based index 2. Configure at least three players before binding to it. |
| [engine::PlayerId::P4](#api-engine-3a-3aPlayerId-3a-3aP4) | <code>const P4: Self</code> | The fourth logical player slot, zero-based index 3. Configure at least four players before binding to it. |
| [engine::PlayerId::from_index](#api-engine-3a-3aPlayerId-3a-3afrom-5findex) | <code>const fn from_index(index: usize) -&gt; Self</code> | Creates a player id from a zero-based slot index. |
| [engine::PlayerId::index](#api-engine-3a-3aPlayerId-3a-3aindex) | <code>const fn index(self) -&gt; usize</code> | Returns this player id's zero-based slot index. |

<a id="api-engine-3a-3aPlayerId-3a-3aP1"></a>

#### `engine::PlayerId::P1`

```rust
const P1: Self
```

Implementation bounds:

```rust
impl engine::PlayerId
```

The first logical player slot, zero-based index 0. Every valid InputConfig includes this slot.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L25)

<a id="api-engine-3a-3aPlayerId-3a-3aP2"></a>

#### `engine::PlayerId::P2`

```rust
const P2: Self
```

Implementation bounds:

```rust
impl engine::PlayerId
```

The second logical player slot, zero-based index 1. Configure at least two players before binding to it.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L26)

<a id="api-engine-3a-3aPlayerId-3a-3aP3"></a>

#### `engine::PlayerId::P3`

```rust
const P3: Self
```

Implementation bounds:

```rust
impl engine::PlayerId
```

The third logical player slot, zero-based index 2. Configure at least three players before binding to it.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L27)

<a id="api-engine-3a-3aPlayerId-3a-3aP4"></a>

#### `engine::PlayerId::P4`

```rust
const P4: Self
```

Implementation bounds:

```rust
impl engine::PlayerId
```

The fourth logical player slot, zero-based index 3. Configure at least four players before binding to it.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L28)

<a id="api-engine-3a-3aPlayerId-3a-3afrom-5findex"></a>

#### `engine::PlayerId::from_index`

```rust
const fn from_index(index: usize) -> Self
```

Implementation bounds:

```rust
impl engine::PlayerId
```

Creates a player id from a zero-based slot index.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L31)

<a id="api-engine-3a-3aPlayerId-3a-3aindex"></a>

#### `engine::PlayerId::index`

```rust
const fn index(self) -> usize
```

Implementation bounds:

```rust
impl engine::PlayerId
```

Returns this player id's zero-based slot index.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/config.rs#L36)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::PlayerId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::PlayerId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Ord.html)

```rust
impl core::cmp::Ord for engine::PlayerId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::PlayerId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialOrd.html)

```rust
impl core::cmp::PartialOrd for engine::PlayerId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::PlayerId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::PlayerId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::PlayerId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::PlayerId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::PlayerId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::PlayerId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::PlayerId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::PlayerId
```

```rust
impl<Q, K> equivalent::Comparable<K> for engine::PlayerId where Q: core::cmp::Ord + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

```rust
impl<Q, K> equivalent::Equivalent<K> for engine::PlayerId where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::PlayerId where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::PlayerId where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::PlayerId where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::PlayerId where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::PlayerId where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::PlayerId where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::PlayerId where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::PlayerId
```

</details>



## Learn More

Read the [input guide](/concepts/input/) for the complete workflow. Follow [Move a sprite](/tutorials/move-a-sprite/) to connect input to retained graphics.
