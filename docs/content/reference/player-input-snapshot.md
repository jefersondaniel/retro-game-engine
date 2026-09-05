+++
title = "PlayerInputSnapshot"
[extra]
generated_by = "docs-generator"
+++

Read one player’s portable directional and action buttons. The six action names A, B, C, X, Y, and Z describe the engine’s arcade-style layout; they are not literal labels printed on a particular gamepad.

The host maps physical devices into this vocabulary before the callback. Named queries such as `left` and `a` and the enum-based `button` query return the same `ButtonState`. Use direct queries for simple games or named actions when you want gameplay names such as `"attack"`.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: player_input_snapshot -->

```rust
pub fn player_input_snapshot(ctx: &FrameContext<'_>) -> f32 {
    let player = ctx.input.players().p1();
    f32::from(player.right().is_down()) - f32::from(player.left().is_down())
}
```
<!-- END COMPILED: player_input_snapshot -->

This gives a horizontal input direction. Multiply by speed and elapsed seconds in your game’s movement code; the snapshot itself does not apply movement, normalize diagonals, or define collision rules.

<a id="api-engine-3a-3aPlayerInputSnapshot"></a>

## API: `engine::PlayerInputSnapshot`

```rust
struct PlayerInputSnapshot
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L227)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::PlayerInputSnapshot::a](#api-engine-3a-3aPlayerInputSnapshot-3a-3aa) | <code>fn a(&amp;self) -&gt; engine::ButtonState</code> | Read the sampled arcade action A for this logical player. Inspect is_down for a hold or pressed/released for transition edges. |
| [engine::PlayerInputSnapshot::b](#api-engine-3a-3aPlayerInputSnapshot-3a-3ab) | <code>fn b(&amp;self) -&gt; engine::ButtonState</code> | Read the sampled arcade action B for this logical player. Inspect is_down for a hold or pressed/released for transition edges. |
| [engine::PlayerInputSnapshot::button](#api-engine-3a-3aPlayerInputSnapshot-3a-3abutton) | <code>fn button(&amp;self, button: engine::PlayerButton) -&gt; engine::ButtonState</code> | Query a portable button chosen at runtime. Returns the same ButtonState as the corresponding named accessor and does not consume edges. |
| [engine::PlayerInputSnapshot::c](#api-engine-3a-3aPlayerInputSnapshot-3a-3ac) | <code>fn c(&amp;self) -&gt; engine::ButtonState</code> | Read the sampled arcade action C for this logical player. Inspect is_down for a hold or pressed/released for transition edges. |
| [engine::PlayerInputSnapshot::down](#api-engine-3a-3aPlayerInputSnapshot-3a-3adown) | <code>fn down(&amp;self) -&gt; engine::ButtonState</code> | Read the sampled direction down for this logical player. Inspect is_down for a hold or pressed/released for transition edges. |
| [engine::PlayerInputSnapshot::left](#api-engine-3a-3aPlayerInputSnapshot-3a-3aleft) | <code>fn left(&amp;self) -&gt; engine::ButtonState</code> | Read the sampled direction left for this logical player. Inspect is_down for a hold or pressed/released for transition edges. |
| [engine::PlayerInputSnapshot::right](#api-engine-3a-3aPlayerInputSnapshot-3a-3aright) | <code>fn right(&amp;self) -&gt; engine::ButtonState</code> | Read the sampled direction right for this logical player. Inspect is_down for a hold or pressed/released for transition edges. |
| [engine::PlayerInputSnapshot::select](#api-engine-3a-3aPlayerInputSnapshot-3a-3aselect) | <code>fn select(&amp;self) -&gt; engine::ButtonState</code> | Read the sampled Select control for this logical player. Inspect is_down for a hold or pressed/released for transition edges. |
| [engine::PlayerInputSnapshot::start](#api-engine-3a-3aPlayerInputSnapshot-3a-3astart) | <code>fn start(&amp;self) -&gt; engine::ButtonState</code> | Read the sampled Start control for this logical player. Inspect is_down for a hold or pressed/released for transition edges. |
| [engine::PlayerInputSnapshot::up](#api-engine-3a-3aPlayerInputSnapshot-3a-3aup) | <code>fn up(&amp;self) -&gt; engine::ButtonState</code> | Read the sampled direction up for this logical player. Inspect is_down for a hold or pressed/released for transition edges. |
| [engine::PlayerInputSnapshot::x](#api-engine-3a-3aPlayerInputSnapshot-3a-3ax) | <code>fn x(&amp;self) -&gt; engine::ButtonState</code> | Read the sampled arcade action X for this logical player. Inspect is_down for a hold or pressed/released for transition edges. |
| [engine::PlayerInputSnapshot::y](#api-engine-3a-3aPlayerInputSnapshot-3a-3ay) | <code>fn y(&amp;self) -&gt; engine::ButtonState</code> | Read the sampled arcade action Y for this logical player. Inspect is_down for a hold or pressed/released for transition edges. |
| [engine::PlayerInputSnapshot::z](#api-engine-3a-3aPlayerInputSnapshot-3a-3az) | <code>fn z(&amp;self) -&gt; engine::ButtonState</code> | Read the sampled arcade action Z for this logical player. Inspect is_down for a hold or pressed/released for transition edges. |

<a id="api-engine-3a-3aPlayerInputSnapshot-3a-3aa"></a>

#### `engine::PlayerInputSnapshot::a`

```rust
fn a(&self) -> engine::ButtonState
```

Implementation bounds:

```rust
impl engine::PlayerInputSnapshot
```

Read the sampled arcade action A for this logical player. Inspect is_down for a hold or pressed/released for transition edges.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L294)

<a id="api-engine-3a-3aPlayerInputSnapshot-3a-3ab"></a>

#### `engine::PlayerInputSnapshot::b`

```rust
fn b(&self) -> engine::ButtonState
```

Implementation bounds:

```rust
impl engine::PlayerInputSnapshot
```

Read the sampled arcade action B for this logical player. Inspect is_down for a hold or pressed/released for transition edges.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L297)

<a id="api-engine-3a-3aPlayerInputSnapshot-3a-3abutton"></a>

#### `engine::PlayerInputSnapshot::button`

```rust
fn button(&self, button: engine::PlayerButton) -> engine::ButtonState
```

Implementation bounds:

```rust
impl engine::PlayerInputSnapshot
```

Query a portable button chosen at runtime. Returns the same ButtonState as the corresponding named accessor and does not consume edges.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L265)

<a id="api-engine-3a-3aPlayerInputSnapshot-3a-3ac"></a>

#### `engine::PlayerInputSnapshot::c`

```rust
fn c(&self) -> engine::ButtonState
```

Implementation bounds:

```rust
impl engine::PlayerInputSnapshot
```

Read the sampled arcade action C for this logical player. Inspect is_down for a hold or pressed/released for transition edges.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L300)

<a id="api-engine-3a-3aPlayerInputSnapshot-3a-3adown"></a>

#### `engine::PlayerInputSnapshot::down`

```rust
fn down(&self) -> engine::ButtonState
```

Implementation bounds:

```rust
impl engine::PlayerInputSnapshot
```

Read the sampled direction down for this logical player. Inspect is_down for a hold or pressed/released for transition edges.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L285)

<a id="api-engine-3a-3aPlayerInputSnapshot-3a-3aleft"></a>

#### `engine::PlayerInputSnapshot::left`

```rust
fn left(&self) -> engine::ButtonState
```

Implementation bounds:

```rust
impl engine::PlayerInputSnapshot
```

Read the sampled direction left for this logical player. Inspect is_down for a hold or pressed/released for transition edges.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L288)

<a id="api-engine-3a-3aPlayerInputSnapshot-3a-3aright"></a>

#### `engine::PlayerInputSnapshot::right`

```rust
fn right(&self) -> engine::ButtonState
```

Implementation bounds:

```rust
impl engine::PlayerInputSnapshot
```

Read the sampled direction right for this logical player. Inspect is_down for a hold or pressed/released for transition edges.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L291)

<a id="api-engine-3a-3aPlayerInputSnapshot-3a-3aselect"></a>

#### `engine::PlayerInputSnapshot::select`

```rust
fn select(&self) -> engine::ButtonState
```

Implementation bounds:

```rust
impl engine::PlayerInputSnapshot
```

Read the sampled Select control for this logical player. Inspect is_down for a hold or pressed/released for transition edges.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L315)

<a id="api-engine-3a-3aPlayerInputSnapshot-3a-3astart"></a>

#### `engine::PlayerInputSnapshot::start`

```rust
fn start(&self) -> engine::ButtonState
```

Implementation bounds:

```rust
impl engine::PlayerInputSnapshot
```

Read the sampled Start control for this logical player. Inspect is_down for a hold or pressed/released for transition edges.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L312)

<a id="api-engine-3a-3aPlayerInputSnapshot-3a-3aup"></a>

#### `engine::PlayerInputSnapshot::up`

```rust
fn up(&self) -> engine::ButtonState
```

Implementation bounds:

```rust
impl engine::PlayerInputSnapshot
```

Read the sampled direction up for this logical player. Inspect is_down for a hold or pressed/released for transition edges.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L282)

<a id="api-engine-3a-3aPlayerInputSnapshot-3a-3ax"></a>

#### `engine::PlayerInputSnapshot::x`

```rust
fn x(&self) -> engine::ButtonState
```

Implementation bounds:

```rust
impl engine::PlayerInputSnapshot
```

Read the sampled arcade action X for this logical player. Inspect is_down for a hold or pressed/released for transition edges.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L303)

<a id="api-engine-3a-3aPlayerInputSnapshot-3a-3ay"></a>

#### `engine::PlayerInputSnapshot::y`

```rust
fn y(&self) -> engine::ButtonState
```

Implementation bounds:

```rust
impl engine::PlayerInputSnapshot
```

Read the sampled arcade action Y for this logical player. Inspect is_down for a hold or pressed/released for transition edges.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L306)

<a id="api-engine-3a-3aPlayerInputSnapshot-3a-3az"></a>

#### `engine::PlayerInputSnapshot::z`

```rust
fn z(&self) -> engine::ButtonState
```

Implementation bounds:

```rust
impl engine::PlayerInputSnapshot
```

Read the sampled arcade action Z for this logical player. Inspect is_down for a hold or pressed/released for transition edges.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/snapshot.rs#L309)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::PlayerInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::PlayerInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::PlayerInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::PlayerInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::PlayerInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::PlayerInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::PlayerInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::PlayerInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::PlayerInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::PlayerInputSnapshot
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::PlayerInputSnapshot
```

```rust
impl<Q, K> equivalent::Equivalent<K> for engine::PlayerInputSnapshot where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::PlayerInputSnapshot where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::PlayerInputSnapshot where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::PlayerInputSnapshot where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::PlayerInputSnapshot where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::PlayerInputSnapshot where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::PlayerInputSnapshot where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::PlayerInputSnapshot where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::PlayerInputSnapshot
```

</details>



## Learn More

Read the [input guide](/concepts/input/) for the complete workflow. Follow [Move a sprite](/tutorials/move-a-sprite/) to connect input to retained graphics.
