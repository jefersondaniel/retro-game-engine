+++
title = "PlaybackHandle"
[extra]
generated_by = "docs-generator"
+++

Control one occurrence of a sound. Each call to `Audio::play` returns a playback handle, so overlapping plays of the same `Sound` can be paused or stopped independently. Keep it in game state when a sound must follow a screen or interaction.

A playback handle is not a sound resource and cannot start playback by itself. Stopping the voice does not unload the sound. Once a voice has stopped, finished, failed, or been suppressed by the host, transport calls are accepted no-ops; resuming it does not start a new voice. `Audio::playback_status` reports `Stopped` for all these cases. Check the sound's load error separately ([PlaybackStatus](@/reference/playback-status.md)).

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: playback_handle -->

```rust
pub fn pause_voice(ctx: &mut FrameContext<'_>, voice: PlaybackHandle) -> anyhow::Result<()> {
    ctx.audio.pause(voice)?;
    Ok(())
}
```
<!-- END COMPILED: playback_handle -->

Call `resume` when the game should continue this voice, or `stop` to end it. An already-ready sound can begin immediately, so `play` followed by `pause` is not a guaranteed initially-paused constructor. The raw number is diagnostic only, not a save-file identity.

<a id="api-engine-3a-3aPlaybackHandle"></a>

## API: `engine::PlaybackHandle`

```rust
struct PlaybackHandle
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L63)

Available in the checked configurations: libretro, native, wasm.

### Owner operations

| Operation | Signature | Description |
| --- | --- | --- |
| [`engine::Audio::play`](@/reference/audio.md#api-engine-3a-3aAudio-3a-3aplay) | <code>fn play(&amp;mut self, sound: engine::Sound, params: engine::PlayParams) -&gt; engine::Result&lt;engine::PlaybackHandle&gt;</code> | Start an independent voice, or queue it while its sound is loading when the host permits starts. Returns a separate playback handle for each call. Before browser audio unlock, one-shot effects are dropped. Looping voices and game-fed PCM streams wait for unlock. Stale sounds/groups and synchronous backend rejection return errors; later loading failure removes a queued voice. A loop region is captured only by this original request. A successful call does not guarantee audible playback. Check sound_status and sound_error for load failure. A locked looping request can remain queued until unlock. |
| [`engine::Audio::stop`](@/reference/audio.md#api-engine-3a-3aAudio-3a-3astop) | <code>fn stop(&amp;mut self, handle: engine::PlaybackHandle)</code> | End one queued or active playback without unloading its Sound. Stopped, completed, failed, suppressed, or foreign handles are accepted no-ops. Resume does not resurrect a stopped voice; call play to start again. |
| [`engine::Audio::pause`](@/reference/audio.md#api-engine-3a-3aAudio-3a-3apause) | <code>fn pause(&amp;mut self, handle: engine::PlaybackHandle) -&gt; engine::Result&lt;()&gt;</code> | Pauses a playback handle without destroying its playback position. |
| [`engine::Audio::resume`](@/reference/audio.md#api-engine-3a-3aAudio-3a-3aresume) | <code>fn resume(&amp;mut self, handle: engine::PlaybackHandle) -&gt; engine::Result&lt;()&gt;</code> | Resumes a paused playback handle from its preserved playback position. |
| [`engine::Audio::set_params`](@/reference/audio.md#api-engine-3a-3aAudio-3a-3aset-5fparams) | <code>fn set_params(&amp;mut self, handle: engine::PlaybackHandle, params: engine::PlayParams) -&gt; engine::Result&lt;()&gt;</code> | Replace the live playback parameters, including group membership, after backend acceptance. Retain your PlayParams and change only intended values before calling. A captured loop region cannot be added, replaced, cleared, or disabled. Stopped or foreign playbacks are no-ops; invalid groups or backend rejection leave the previous parameters in place. |
| [`engine::Audio::playback_status`](@/reference/audio.md#api-engine-3a-3aAudio-3a-3aplayback-5fstatus) | <code>fn playback_status(&amp;self, handle: engine::PlaybackHandle) -&gt; engine::PlaybackStatus</code> | Where a playback is in its life, as of the last `prepare` (which the host runs before every frame). A non-looping voice becomes [`PlaybackStatus::Stopped`](@/reference/playback-status.md#api-engine-3a-3aPlaybackStatus-3a-3aStopped) on every backend once it has played to its end; so does a stopped, failed, or suppressed voice, and a handle from another `Audio`. Use it to sequence music, keep a sound from interrupting itself, or reuse a limited set of voices. |

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::PlaybackHandle::raw](#api-engine-3a-3aPlaybackHandle-3a-3araw) | <code>fn raw(self) -&gt; u64</code> | Return the playback’s local diagnostic number. The opaque handle also carries an owner identity; this raw value is not a cross-runtime or save-file identifier. |

<a id="api-engine-3a-3aPlaybackHandle-3a-3araw"></a>

#### `engine::PlaybackHandle::raw`

```rust
fn raw(self) -> u64
```

Implementation bounds:

```rust
impl engine::PlaybackHandle
```

Return the playback’s local diagnostic number. The opaque handle also carries an owner identity; this raw value is not a cross-runtime or save-file identifier.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L66)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::PlaybackHandle
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::PlaybackHandle
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::PlaybackHandle
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::PlaybackHandle
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::PlaybackHandle
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::PlaybackHandle
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::PlaybackHandle
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::PlaybackHandle
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::PlaybackHandle
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::PlaybackHandle
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::PlaybackHandle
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

Read the [audio guide](@/concepts/audio.md) for the complete workflow. Follow [Add text and sound](@/tutorials/add-text-and-sound.md) to connect playback to game input.
