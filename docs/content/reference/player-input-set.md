+++
title = "PlayerInputSet"
[extra]
generated_by = "docs-generator"
+++

Access the snapshots for every player declared by the game. This is a set of logical slots, not a list of currently connected devices. Keeping those slots stable avoids silently turning player two into player one when a controller disconnects.

Player one always exists for a valid configuration, so `p1` returns a reference directly. `p2`, `p3`, `p4`, and arbitrary `player` lookup return `Option`. Iteration yields the slot ID together with its snapshot; an inactive or unavailable slot still has an empty snapshot.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: player_input_set -->

```rust
pub fn player_input_set(ctx: &FrameContext<'_>) -> usize {
    ctx.input
        .players()
        .iter()
        .filter(|(_, player)| player.start().pressed())
        .count()
}
```
<!-- END COMPILED: player_input_set -->

Configure the intended player count at startup. Do not infer controller connection status from whether a logical player slot exists.

<a id="api-engine-3a-3aPlayerInputSet"></a>

## API: `engine::PlayerInputSet`

```rust
struct PlayerInputSet
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L158)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::PlayerInputSet::iter](#api-engine-3a-3aPlayerInputSet-3a-3aiter) | <code>fn iter(&amp;self) -&gt; impl core::iter::Iterator&lt;Item = (engine::PlayerId, &amp;engine::PlayerInputSnapshot)&gt;</code> | Iterate slots in zero-based player order with both PlayerId and snapshot. Use this when the same gameplay rule applies to several players. |
| [engine::PlayerInputSet::len](#api-engine-3a-3aPlayerInputSet-3a-3alen) | <code>fn len(&amp;self) -&gt; usize</code> | Return the number of configured logical slots, including slots with no active device. |
| [engine::PlayerInputSet::p1](#api-engine-3a-3aPlayerInputSet-3a-3ap1) | <code>fn p1(&amp;self) -&gt; &amp;engine::PlayerInputSnapshot</code> | Borrow player one, which exists in every valid input configuration. This does not assert that a device is connected. |
| [engine::PlayerInputSet::p2](#api-engine-3a-3aPlayerInputSet-3a-3ap2) | <code>fn p2(&amp;self) -&gt; core::option::Option&lt;&amp;engine::PlayerInputSnapshot&gt;</code> | Borrow player two when at least two slots were configured; otherwise return None. |
| [engine::PlayerInputSet::p3](#api-engine-3a-3aPlayerInputSet-3a-3ap3) | <code>fn p3(&amp;self) -&gt; core::option::Option&lt;&amp;engine::PlayerInputSnapshot&gt;</code> | Borrow player three when at least three slots were configured; otherwise return None. |
| [engine::PlayerInputSet::p4](#api-engine-3a-3aPlayerInputSet-3a-3ap4) | <code>fn p4(&amp;self) -&gt; core::option::Option&lt;&amp;engine::PlayerInputSnapshot&gt;</code> | Borrow player four when at least four slots were configured; otherwise return None. |
| [engine::PlayerInputSet::player](#api-engine-3a-3aPlayerInputSet-3a-3aplayer) | <code>fn player(&amp;self, player: engine::PlayerId) -&gt; core::option::Option&lt;&amp;engine::PlayerInputSnapshot&gt;</code> | Look up a logical slot, returning None when its index is outside the configured count. A present but unavailable device slot still returns an empty snapshot. |

<a id="api-engine-3a-3aPlayerInputSet-3a-3aiter"></a>

#### `engine::PlayerInputSet::iter`

```rust
fn iter(&self) -> impl core::iter::Iterator<Item = (engine::PlayerId, &engine::PlayerInputSnapshot)>
```

Implementation bounds:

```rust
impl engine::PlayerInputSet
```

Iterate slots in zero-based player order with both PlayerId and snapshot. Use this when the same gameplay rule applies to several players.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L203)

<a id="api-engine-3a-3aPlayerInputSet-3a-3alen"></a>

#### `engine::PlayerInputSet::len`

```rust
fn len(&self) -> usize
```

Implementation bounds:

```rust
impl engine::PlayerInputSet
```

Return the number of configured logical slots, including slots with no active device.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L199)

<a id="api-engine-3a-3aPlayerInputSet-3a-3ap1"></a>

#### `engine::PlayerInputSet::p1`

```rust
fn p1(&self) -> &engine::PlayerInputSnapshot
```

Implementation bounds:

```rust
impl engine::PlayerInputSet
```

Borrow player one, which exists in every valid input configuration. This does not assert that a device is connected.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L183)

<a id="api-engine-3a-3aPlayerInputSet-3a-3ap2"></a>

#### `engine::PlayerInputSet::p2`

```rust
fn p2(&self) -> core::option::Option<&engine::PlayerInputSnapshot>
```

Implementation bounds:

```rust
impl engine::PlayerInputSet
```

Borrow player two when at least two slots were configured; otherwise return None.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L187)

<a id="api-engine-3a-3aPlayerInputSet-3a-3ap3"></a>

#### `engine::PlayerInputSet::p3`

```rust
fn p3(&self) -> core::option::Option<&engine::PlayerInputSnapshot>
```

Implementation bounds:

```rust
impl engine::PlayerInputSet
```

Borrow player three when at least three slots were configured; otherwise return None.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L191)

<a id="api-engine-3a-3aPlayerInputSet-3a-3ap4"></a>

#### `engine::PlayerInputSet::p4`

```rust
fn p4(&self) -> core::option::Option<&engine::PlayerInputSnapshot>
```

Implementation bounds:

```rust
impl engine::PlayerInputSet
```

Borrow player four when at least four slots were configured; otherwise return None.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L195)

<a id="api-engine-3a-3aPlayerInputSet-3a-3aplayer"></a>

#### `engine::PlayerInputSet::player`

```rust
fn player(&self, player: engine::PlayerId) -> core::option::Option<&engine::PlayerInputSnapshot>
```

Implementation bounds:

```rust
impl engine::PlayerInputSet
```

Look up a logical slot, returning None when its index is outside the configured count. A present but unavailable device slot still returns an empty snapshot.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L179)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::PlayerInputSet::impl::core::default::Default::default](#api-engine-3a-3aPlayerInputSet-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault) | <code>fn default() -&gt; Self</code> | Implementation of [core::default::Default](https://doc.rust-lang.org/stable/core/default/trait.Default.html). |

<a id="api-engine-3a-3aPlayerInputSet-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault"></a>

#### `engine::PlayerInputSet::impl::core::default::Default::default`

```rust
fn default() -> Self
```

Implementation bounds:

```rust
impl core::default::Default for engine::PlayerInputSet
```



[Trait documentation: `core::default::Default`](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L163)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::PlayerInputSet
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::PlayerInputSet
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::PlayerInputSet
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::PlayerInputSet
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::PlayerInputSet
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::PlayerInputSet
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::PlayerInputSet
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::PlayerInputSet
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::PlayerInputSet
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::PlayerInputSet
```

```rust
impl<Q, K> equivalent::Equivalent<K> for engine::PlayerInputSet where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::PlayerInputSet where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::PlayerInputSet where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::PlayerInputSet where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::PlayerInputSet where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::PlayerInputSet where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::PlayerInputSet where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::PlayerInputSet where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::PlayerInputSet
```

</details>



## Learn More

Read the [input guide](/concepts/input/) for the complete workflow. Follow [Move a sprite](/tutorials/move-a-sprite/) to connect input to retained graphics.
