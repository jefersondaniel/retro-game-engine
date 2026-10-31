+++
title = "PlaybackStatus"
[extra]
generated_by = "docs-generator"
+++

`PlaybackStatus` tells where one playback is in its life: queued while its sound loads, playing, paused, or stopped. Query it with `Audio::playback_status` whenever the game needs to know whether a voice is still sounding, for example to sequence music or to keep a sound from interrupting itself.

The status is current as of the host's last audio preparation, which runs before every frame. A non-looping voice becomes `Stopped` once it has played to its end on every host; so does a voice that was stopped, failed, or suppressed. A stopped handle stays stopped: `play` returns a new handle.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: playback_status -->

```rust
/// A voice slot that never cuts its own sound short: a new request waits
/// until the previous voice has finished.
pub fn play_unless_busy(
    ctx: &mut FrameContext<'_>,
    slot: &mut Option<PlaybackHandle>,
    sound: Sound,
) -> anyhow::Result<()> {
    if slot.is_some_and(|voice| ctx.audio.playback_status(voice).is_alive()) {
        return Ok(());
    }
    *slot = Some(ctx.audio.play(sound, PlayParams::default())?);
    Ok(())
}
```
<!-- END COMPILED: playback_status -->

<a id="api-engine-3a-3aPlaybackStatus"></a>

## API: `engine::PlaybackStatus`

```rust
enum PlaybackStatus
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L227)

Available in the checked configurations: libretro, native, wasm.

The lifecycle of one playback (`Audio::playback_status`).

### Owner operations

| Operation | Signature | Description |
| --- | --- | --- |
| [`engine::Audio::playback_status`](/reference/audio/#api-engine-3a-3aAudio-3a-3aplayback-5fstatus) | <code>fn playback_status(&amp;self, handle: engine::PlaybackHandle) -&gt; engine::PlaybackStatus</code> | Where a playback is in its life, as of the last `prepare` (which the host runs before every frame). A non-looping voice becomes [`PlaybackStatus::Stopped`] on every backend once it has played to its end; so does a stopped, failed, or suppressed voice, and a handle from another `Audio`. Use it to sequence music, keep a sound from interrupting itself, or reuse a limited set of voices. |

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::PlaybackStatus::Paused](#api-engine-3a-3aPlaybackStatus-3a-3aPaused) | <code>Paused</code> | Paused with its position kept; `resume` continues it. |
| [engine::PlaybackStatus::Playing](#api-engine-3a-3aPlaybackStatus-3a-3aPlaying) | <code>Playing</code> | Producing sound, or resuming. |
| [engine::PlaybackStatus::Queued](#api-engine-3a-3aPlaybackStatus-3a-3aQueued) | <code>Queued</code> | Accepted while its sound is still loading; starts when it is ready. |
| [engine::PlaybackStatus::Stopped](#api-engine-3a-3aPlaybackStatus-3a-3aStopped) | <code>Stopped</code> | Finished, stopped, failed, or never started. The handle is dead: a later `play` returns a new one. |
| [engine::PlaybackStatus::is_alive](#api-engine-3a-3aPlaybackStatus-3a-3ais-5falive) | <code>const fn is_alive(self) -&gt; bool</code> | Queued, playing, or paused: the voice still holds its place. |

<a id="api-engine-3a-3aPlaybackStatus-3a-3aPaused"></a>

#### `engine::PlaybackStatus::Paused`

```rust
Paused
```

Paused with its position kept; `resume` continues it.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L233)

<a id="api-engine-3a-3aPlaybackStatus-3a-3aPlaying"></a>

#### `engine::PlaybackStatus::Playing`

```rust
Playing
```

Producing sound, or resuming.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L231)

<a id="api-engine-3a-3aPlaybackStatus-3a-3aQueued"></a>

#### `engine::PlaybackStatus::Queued`

```rust
Queued
```

Accepted while its sound is still loading; starts when it is ready.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L229)

<a id="api-engine-3a-3aPlaybackStatus-3a-3aStopped"></a>

#### `engine::PlaybackStatus::Stopped`

```rust
Stopped
```

Finished, stopped, failed, or never started. The handle is dead: a
later `play` returns a new one.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L236)

<a id="api-engine-3a-3aPlaybackStatus-3a-3ais-5falive"></a>

#### `engine::PlaybackStatus::is_alive`

```rust
const fn is_alive(self) -> bool
```

Implementation bounds:

```rust
impl engine::PlaybackStatus
```

Queued, playing, or paused: the voice still holds its place.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L241)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::PlaybackStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::PlaybackStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::PlaybackStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::PlaybackStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::PlaybackStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::PlaybackStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::PlaybackStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::PlaybackStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::PlaybackStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::PlaybackStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::PlaybackStatus
```

```rust
impl<Q, K> equivalent::Equivalent<K> for Q where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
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

[PlaybackHandle](/reference/playback-handle/) controls the voice. Read the [audio guide](/concepts/audio/) for the complete workflow.
