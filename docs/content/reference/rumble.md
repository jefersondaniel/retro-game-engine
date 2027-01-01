+++
title = "Rumble"
[extra]
generated_by = "docs-generator"
+++

`ctx.rumble` shakes a controller. A `RumbleEffect` gives a strength from `0.0` to `1.0` for each motor (the strong, low-frequency one and the weak, high-frequency one) and a duration; `RumbleEffect::uniform` drives both at one strength. `play` starts it at the end of the frame, replacing what the slot was playing, and `stop` or `stop_all` turns the motors off.

Requests are fire-and-forget and cheap: each slot keeps only the last request made in a frame, and nothing allocates. A game that replays several simulation steps in one frame can ask again freely. Each request that reaches the host starts its effect over, so ask once when the event happens rather than every frame. Durations are a `Duration`; a game that counts in steps converts them itself, for example `Duration::from_secs_f64(frames as f64 / 60.0)`. One request plays at most `MAX_RUMBLE_DURATION`; play again before it ends for a longer rumble.

Rumble goes to a controller slot, not a player. Find a player's pads with `ctx.input_bindings.controller_player(slot)`. `ControllerSnapshot::has_rumble` says whether the host can rumble a slot; requests for other slots do nothing.

What each host does:

- Desktop: gilrs force feedback on Linux and Windows, in 50 ms steps. macOS pads do not rumble.
- Browser: the Gamepad API's `vibrationActuator`, in browsers that offer it, such as Chromium browsers. Firefox pads do not rumble.
- Android: the pad's own vibrator, at one strength for both motors. Android 12 and later use the strength; earlier versions play the pad's motors at a level the system chooses. Pads without a vibrator do not rumble, and the phone itself never vibrates.
- Libretro: the frontend's rumble interface, on every enabled port when the frontend offers it.
- iOS: extended-profile controller input is implemented, but the host drops rumble requests.

The rumble code has been compiled and unit-tested. Physical vibration
has not yet been checked with a pad on any host.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: rumble -->

```rust
/// Shakes every pad that drives `player` when it takes a hit: a short, heavy
/// jolt on the strong motor with a lighter buzz on the weak one.
pub fn rumble_on_hit(ctx: &mut FrameContext<'_>, player: PlayerId) {
    let hit = RumbleEffect::dual(0.8, 0.3, std::time::Duration::from_millis(250));
    for (slot, pad) in ctx.input.controllers().connected() {
        if pad.has_rumble() && ctx.input_bindings.controller_player(slot) == Some(player) {
            ctx.rumble.play(slot, hit);
        }
    }
}

/// Stops every pad, for example when the game pauses.
pub fn stop_rumble(ctx: &mut FrameContext<'_>) {
    ctx.rumble.stop_all();
}
```
<!-- END COMPILED: rumble -->

<a id="api-engine-3a-3aRumble"></a>

## API: `engine::Rumble`

```rust
struct Rumble
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/rumble.rs#L103)

Available in the checked configurations: libretro, native, wasm.

Rumble requests for this frame: `ctx.rumble`.

Requests apply after the frame, in no particular order between slots. The
last request for a slot in a frame wins, so a game that replays ticks may
ask again freely. Each request that reaches the host starts its effect
over, so ask once when the event happens: asking every frame restarts it
every frame.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::Rumble::play](#api-engine-3a-3aRumble-3a-3aplay) | <code>fn play(&amp;mut self, slot: engine::ControllerSlot, effect: engine::RumbleEffect)</code> | Rumble the slot with `effect` from the end of this frame, replacing what it plays. A silent effect stops it. Slots past [`MAX_CONTROLLERS`](@/reference/controller-snapshot.md#api-engine-3a-3aMAX-5fCONTROLLERS), empty slots, and pads without motors ignore it. |
| [engine::Rumble::stop](#api-engine-3a-3aRumble-3a-3astop) | <code>fn stop(&amp;mut self, slot: engine::ControllerSlot)</code> | Stop the slot's rumble at the end of this frame. |
| [engine::Rumble::stop_all](#api-engine-3a-3aRumble-3a-3astop-5fall) | <code>fn stop_all(&amp;mut self)</code> | Stop every slot's rumble at the end of this frame, for example when the game pauses. |

<a id="api-engine-3a-3aRumble-3a-3aplay"></a>

#### `engine::Rumble::play`

```rust
fn play(&mut self, slot: engine::ControllerSlot, effect: engine::RumbleEffect)
```

Implementation bounds:

```rust
impl engine::Rumble
```

Rumble the slot with `effect` from the end of this frame, replacing
what it plays. A silent effect stops it. Slots past
[`MAX_CONTROLLERS`](@/reference/controller-snapshot.md#api-engine-3a-3aMAX-5fCONTROLLERS), empty slots, and pads without motors ignore it.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/rumble.rs#L119)

<a id="api-engine-3a-3aRumble-3a-3astop"></a>

#### `engine::Rumble::stop`

```rust
fn stop(&mut self, slot: engine::ControllerSlot)
```

Implementation bounds:

```rust
impl engine::Rumble
```

Stop the slot's rumble at the end of this frame.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/rumble.rs#L129)

<a id="api-engine-3a-3aRumble-3a-3astop-5fall"></a>

#### `engine::Rumble::stop_all`

```rust
fn stop_all(&mut self)
```

Implementation bounds:

```rust
impl engine::Rumble
```

Stop every slot's rumble at the end of this frame, for example when
the game pauses.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/rumble.rs#L135)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::Rumble::impl::core::default::Default::default](#api-engine-3a-3aRumble-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault) | <code>fn default() -&gt; Self</code> | Implementation of [core::default::Default](https://doc.rust-lang.org/stable/core/default/trait.Default.html). |

<a id="api-engine-3a-3aRumble-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault"></a>

#### `engine::Rumble::impl::core::default::Default::default`

```rust
fn default() -> Self
```

Implementation bounds:

```rust
impl core::default::Default for engine::Rumble
```



[Trait documentation: `core::default::Default`](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/rumble.rs#L108)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::Rumble
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::Rumble
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::Rumble
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::Rumble
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::Rumble
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::Rumble
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::Rumble
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::Rumble
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::Rumble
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



<a id="api-engine-3a-3aRumbleEffect"></a>

## API: `engine::RumbleEffect`

```rust
struct RumbleEffect
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/rumble.rs#L34)

Available in the checked configurations: libretro, native, wasm.

How hard each motor of a pad shakes, and for how long.

Strengths run from `0.0` (off) to `1.0` (full); values outside that range
are clamped and NaN reads as `0.0`. Durations above
[`MAX_RUMBLE_DURATION`] are shortened to it. An effect with no strength or
no duration stops the slot when played.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::RumbleEffect::dual](#api-engine-3a-3aRumbleEffect-3a-3adual) | <code>fn dual(strong: f32, weak: f32, duration: core::time::Duration) -&gt; Self</code> | Each motor at its own strength: `strong` for the heavy, low-frequency motor (usually the left grip) and `weak` for the light, high-frequency one (usually the right grip). |
| [engine::RumbleEffect::duration](#api-engine-3a-3aRumbleEffect-3a-3aduration) | <code>fn duration(self) -&gt; core::time::Duration</code> | How long the effect plays, at most [`MAX_RUMBLE_DURATION`](@/reference/rumble.md#api-engine-3a-3aMAX-5fRUMBLE-5fDURATION). |
| [engine::RumbleEffect::is_silent](#api-engine-3a-3aRumbleEffect-3a-3ais-5fsilent) | <code>fn is_silent(self) -&gt; bool</code> | True when playing this effect would leave the motors off. |
| [engine::RumbleEffect::strong](#api-engine-3a-3aRumbleEffect-3a-3astrong) | <code>fn strong(self) -&gt; f32</code> | The strong, low-frequency motor's strength, in `0.0..=1.0`. |
| [engine::RumbleEffect::uniform](#api-engine-3a-3aRumbleEffect-3a-3auniform) | <code>fn uniform(strength: f32, duration: core::time::Duration) -&gt; Self</code> | Both motors at the same strength. |
| [engine::RumbleEffect::weak](#api-engine-3a-3aRumbleEffect-3a-3aweak) | <code>fn weak(self) -&gt; f32</code> | The weak, high-frequency motor's strength, in `0.0..=1.0`. |

<a id="api-engine-3a-3aRumbleEffect-3a-3adual"></a>

#### `engine::RumbleEffect::dual`

```rust
fn dual(strong: f32, weak: f32, duration: core::time::Duration) -> Self
```

Implementation bounds:

```rust
impl engine::RumbleEffect
```

Each motor at its own strength: `strong` for the heavy, low-frequency
motor (usually the left grip) and `weak` for the light, high-frequency
one (usually the right grip).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/rumble.rs#L44)

<a id="api-engine-3a-3aRumbleEffect-3a-3aduration"></a>

#### `engine::RumbleEffect::duration`

```rust
fn duration(self) -> core::time::Duration
```

Implementation bounds:

```rust
impl engine::RumbleEffect
```

How long the effect plays, at most [`MAX_RUMBLE_DURATION`](@/reference/rumble.md#api-engine-3a-3aMAX-5fRUMBLE-5fDURATION).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/rumble.rs#L68)

<a id="api-engine-3a-3aRumbleEffect-3a-3ais-5fsilent"></a>

#### `engine::RumbleEffect::is_silent`

```rust
fn is_silent(self) -> bool
```

Implementation bounds:

```rust
impl engine::RumbleEffect
```

True when playing this effect would leave the motors off.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/rumble.rs#L73)

<a id="api-engine-3a-3aRumbleEffect-3a-3astrong"></a>

#### `engine::RumbleEffect::strong`

```rust
fn strong(self) -> f32
```

Implementation bounds:

```rust
impl engine::RumbleEffect
```

The strong, low-frequency motor's strength, in `0.0..=1.0`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/rumble.rs#L58)

<a id="api-engine-3a-3aRumbleEffect-3a-3auniform"></a>

#### `engine::RumbleEffect::uniform`

```rust
fn uniform(strength: f32, duration: core::time::Duration) -> Self
```

Implementation bounds:

```rust
impl engine::RumbleEffect
```

Both motors at the same strength.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/rumble.rs#L53)

<a id="api-engine-3a-3aRumbleEffect-3a-3aweak"></a>

#### `engine::RumbleEffect::weak`

```rust
fn weak(self) -> f32
```

Implementation bounds:

```rust
impl engine::RumbleEffect
```

The weak, high-frequency motor's strength, in `0.0..=1.0`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/rumble.rs#L63)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::RumbleEffect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::RumbleEffect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::RumbleEffect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::RumbleEffect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::RumbleEffect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::RumbleEffect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::RumbleEffect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::RumbleEffect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::RumbleEffect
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



<a id="api-engine-3a-3aMAX-5fRUMBLE-5fDURATION"></a>

## API: `engine::MAX_RUMBLE_DURATION`

```rust
const MAX_RUMBLE_DURATION: core::time::Duration = _
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/input/rumble.rs#L25)

Available in the checked configurations: libretro, native, wasm.

Longest rumble one request plays. Longer durations are shortened to this;
to rumble for longer, play again before it ends. Browsers refuse effects
longer than this, so every host uses the same limit.



## Learn More

Find pads and their slots through [controller snapshots](@/reference/controller-snapshot.md), and which player a slot drives through [InputBindings](@/reference/input-bindings.md). Read the [input guide](@/concepts/input.md) for the complete workflow.
