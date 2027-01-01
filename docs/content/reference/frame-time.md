+++
title = "FrameTime and FramePacing"
[extra]
generated_by = "docs-generator"
+++

The host samples `ctx.time` for the callback. Two reads inside the
same call see the same value. For a load spanning several frames,
compare `elapsed()` on the request and ready frames. The difference
can include time the game spent paused. Use `unix_time()` for a
timestamp that can be saved. It can jump if the system clock changes.

For movement use `ctx.dt`, capped at 250 ms. Check
[`pacing()` and focus](@/concepts/frame-context.md#time-dates-and-frame-pacing)
before choosing how to count game steps.

## Example

With `use engine::prelude::*;`, call `run_ticks` once in `frame`.
Keep the accumulator in your game, starting at
`std::time::Duration::ZERO`. Run your rules as many times as the
helper returns. For libretro that is one step per game frame at
60 Hz. On variable-rate hosts the leftover time carries over to
the next call. The separate seed helper uses both clocks.

<!-- BEGIN COMPILED: frame_time -->

```rust
const TICK: std::time::Duration = std::time::Duration::from_micros(16_667);

/// Count the steps due for a game running at about 60 ticks per second.
pub fn run_ticks(ctx: &FrameContext<'_>, accumulator: &mut std::time::Duration) -> u32 {
    if !ctx.focused {
        return 0; // pause while the window is in the background
    }
    match ctx.time.pacing() {
        FramePacing::Fixed { .. } => 1,
        FramePacing::Variable => {
            *accumulator += ctx.dt;
            let mut ticks = 0;
            while *accumulator >= TICK {
                *accumulator -= TICK;
                ticks += 1;
            }
            ticks
        }
    }
}

/// A possible seed for a game. Two starts can give the same value.
pub fn random_seed(ctx: &FrameContext<'_>) -> u64 {
    ctx.time.unix_time().as_nanos() as u64 ^ ctx.time.elapsed().as_nanos() as u64
}
```
<!-- END COMPILED: frame_time -->

<a id="api-engine-3a-3aFrameTime"></a>

## API: `engine::FrameTime`

```rust
struct FrameTime
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/time.rs#L31)

Available in the checked configurations: libretro, native, wasm.

Time as seen at the start of this frame.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::FrameTime::elapsed](#api-engine-3a-3aFrameTime-3a-3aelapsed) | <code>const fn elapsed(&amp;self) -&gt; core::time::Duration</code> | Time since the game started, on a monotonic host clock. Unlike the sum of `dt`, it is not capped and keeps counting while the game is hidden or paused by the host. Use it to measure, not to simulate. |
| [engine::FrameTime::pacing](#api-engine-3a-3aFrameTime-3a-3apacing) | <code>const fn pacing(&amp;self) -&gt; engine::FramePacing</code> | How the host delivers frames. |
| [engine::FrameTime::unix_time](#api-engine-3a-3aFrameTime-3a-3aunix-5ftime) | <code>const fn unix_time(&amp;self) -&gt; core::time::Duration</code> | Wall-clock time since 1970-01-01 UTC, as the host's clock reports it. It can jump when the user changes the clock; use it for seeds and timestamps, not for durations. |

<a id="api-engine-3a-3aFrameTime-3a-3aelapsed"></a>

#### `engine::FrameTime::elapsed`

```rust
const fn elapsed(&self) -> core::time::Duration
```

Implementation bounds:

```rust
impl engine::FrameTime
```

Time since the game started, on a monotonic host clock. Unlike the
sum of `dt`, it is not capped and keeps counting while the game is
hidden or paused by the host. Use it to measure, not to simulate.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/time.rs#L51)

<a id="api-engine-3a-3aFrameTime-3a-3apacing"></a>

#### `engine::FrameTime::pacing`

```rust
const fn pacing(&self) -> engine::FramePacing
```

Implementation bounds:

```rust
impl engine::FrameTime
```

How the host delivers frames.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/time.rs#L63)

<a id="api-engine-3a-3aFrameTime-3a-3aunix-5ftime"></a>

#### `engine::FrameTime::unix_time`

```rust
const fn unix_time(&self) -> core::time::Duration
```

Implementation bounds:

```rust
impl engine::FrameTime
```

Wall-clock time since 1970-01-01 UTC, as the host's clock reports
it. It can jump when the user changes the clock; use it for seeds and
timestamps, not for durations.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/time.rs#L58)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::FrameTime
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::FrameTime
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::FrameTime
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::FrameTime
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::FrameTime
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::FrameTime
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::FrameTime
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::FrameTime
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::FrameTime
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::FrameTime
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::FrameTime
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



<a id="api-engine-3a-3aFramePacing"></a>

## API: `engine::FramePacing`

```rust
enum FramePacing
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/time.rs#L15)

Available in the checked configurations: libretro, native, wasm.

How the host delivers frames.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::FramePacing::Fixed](#api-engine-3a-3aFramePacing-3a-3aFixed) | <code>Fixed { hz: u32 }</code> | The host calls the game exactly `hz` times per emulated second, and `dt` is always `1 / hz`. Libretro: frontends fast-forward, pause, and step frames by calling more or less often, so a game that runs one tick per frame stays in step with them and with audio. |
| [engine::FramePacing::Fixed::field::hz](#api-engine-3a-3aFramePacing-3a-3aFixed-3a-3afield-3a-3ahz) | <code>hz: u32</code> | Frames per emulated second. |
| [engine::FramePacing::Variable](#api-engine-3a-3aFramePacing-3a-3aVariable) | <code>Variable</code> | Frames follow the display or the browser, so `dt` varies. Desktop, mobile, and browser hosts. |

<a id="api-engine-3a-3aFramePacing-3a-3aFixed"></a>

#### `engine::FramePacing::Fixed`

```rust
Fixed { hz: u32 }
```

The host calls the game exactly `hz` times per emulated second, and
`dt` is always `1 / hz`. Libretro: frontends fast-forward, pause, and
step frames by calling more or less often, so a game that runs one
tick per frame stays in step with them and with audio.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/time.rs#L23)

<a id="api-engine-3a-3aFramePacing-3a-3aFixed-3a-3afield-3a-3ahz"></a>

#### `engine::FramePacing::Fixed::field::hz`

```rust
hz: u32
```

Frames per emulated second.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/time.rs#L25)

<a id="api-engine-3a-3aFramePacing-3a-3aVariable"></a>

#### `engine::FramePacing::Variable`

```rust
Variable
```

Frames follow the display or the browser, so `dt` varies. Desktop,
mobile, and browser hosts.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/time.rs#L18)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::FramePacing
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::FramePacing
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::FramePacing
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::FramePacing
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::FramePacing
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::FramePacing
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::FramePacing
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::FramePacing
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::FramePacing
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::FramePacing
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

Read [FrameContext](@/concepts/frame-context.md) for the rest of the frame's fields.
