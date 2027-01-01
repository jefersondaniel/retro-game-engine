+++
title = "Sound"
[extra]
generated_by = "docs-generator"
+++

Keep a `Sound` handle when several events should reuse the same audio content. The handle identifies a resource owned by `Audio`; it is not the samples themselves and it is not a currently playing voice. Loading the sound once lets your game play it many times.

A sound handle can be returned before loading has finished. Query `Audio::sound_status` and `sound_error` when readiness matters, such as a precisely timed music cue. Ordinary effects may use play-on-loading instead. Copying a handle neither copies the samples nor extends their lifetime.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: sound -->

```rust
/// Whether the sound has loaded. A failed load is an error, so a loading
/// screen does not wait for it forever.
pub fn sound_ready(ctx: &mut FrameContext<'_>, sound: Sound) -> anyhow::Result<bool> {
    if let Some(error) = ctx.audio.sound_error(sound)? {
        anyhow::bail!("sound failed to load: {error}");
    }
    Ok(ctx.audio.sound_status(sound)? == ResourceStatus::Ready)
}
```
<!-- END COMPILED: sound -->

The helper receives a handle saved from `Assets::load_audio` or `Audio::create_sound`. Unload through the same owning audio service when your game no longer needs it. All aliases then become stale, and queued or active playback of that sound is stopped.

<a id="api-engine-3a-3aSound"></a>

## API: `engine::Sound`

```rust
struct Sound
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/sound.rs#L17)

Available in the checked configurations: libretro, native, wasm.

### Owner operations

| Operation | Signature | Description |
| --- | --- | --- |
| [`engine::Audio::play`](@/reference/audio.md#api-engine-3a-3aAudio-3a-3aplay) | <code>fn play(&amp;mut self, sound: engine::Sound, params: engine::PlayParams) -&gt; engine::Result&lt;engine::PlaybackHandle&gt;</code> | Start an independent voice, or queue it while its sound is loading when the host permits starts. Returns a separate playback handle for each call. Before browser audio unlock, one-shot effects are dropped. Looping voices and game-fed PCM streams wait for unlock. Stale sounds/groups and synchronous backend rejection return errors; later loading failure removes a queued voice. A loop region is captured only by this original request. A successful call does not guarantee audible playback. Check sound_status and sound_error for load failure. A locked looping request can remain queued until unlock. |
| [`engine::Audio::sound_status`](@/reference/audio.md#api-engine-3a-3aAudio-3a-3asound-5fstatus) | <code>fn sound_status(&amp;self, sound: engine::Sound) -&gt; engine::Result&lt;engine::ResourceStatus&gt;</code> | Inspect Loading, Installing, Ready, or Failed through the owning audio service. A stale or foreign sound returns StaleHandle. Ready means the payload is installed; browser permission to start playback is a separate condition. |
| [`engine::Audio::sound_error`](@/reference/audio.md#api-engine-3a-3aAudio-3a-3asound-5ferror) | <code>fn sound_error(&amp;self, sound: engine::Sound) -&gt; engine::Result&lt;core::option::Option&lt;alloc::string::String&gt;&gt;</code> | Return the stored failure description for a failed sound, or None while loading, installing, or ready. A stale or foreign sound is an error rather than a failed resource state. |
| [`engine::Audio::unload_sound`](@/reference/audio.md#api-engine-3a-3aAudio-3a-3aunload-5fsound) | <code>fn unload_sound(&amp;mut self, sound: engine::Sound) -&gt; engine::Result&lt;()&gt;</code> | Release the sound and its backend data, stop queued and active playbacks, and invalidate copied aliases. Repeated or foreign unloads are accepted no-ops. Stop an individual PlaybackHandle instead when the asset will be reused. |

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::Sound::debug_id](#api-engine-3a-3aSound-3a-3adebug-5fid) | <code>fn debug_id(self) -&gt; u64</code> | Return the store key’s diagnostic bits. The opaque Sound also carries runtime ownership; equal debug numbers do not make handles from different runtimes interchangeable. |
| [engine::Sound::id](#api-engine-3a-3aSound-3a-3aid) | <code>fn id(&amp;self) -&gt; u64</code> | Deprecated diagnostic alias for debug_id. Use debug_id for logging; neither number is a stable or persistable sound identity. |

<a id="api-engine-3a-3aSound-3a-3adebug-5fid"></a>

#### `engine::Sound::debug_id`

```rust
fn debug_id(self) -> u64
```

Implementation bounds:

```rust
impl engine::Sound
```

Return the store key’s diagnostic bits. The opaque Sound also carries runtime ownership; equal debug numbers do not make handles from different runtimes interchangeable.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/sound.rs#L27)

<a id="api-engine-3a-3aSound-3a-3aid"></a>

#### `engine::Sound::id`

```rust
fn id(&self) -> u64
```

Implementation bounds:

```rust
impl engine::Sound
```

Deprecated diagnostic alias for debug_id. Use debug_id for logging; neither number is a stable or persistable sound identity.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/sound.rs#L23)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::Sound::impl::core::fmt::Debug::fmt](#api-engine-3a-3aSound-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt) | <code>fn fmt(&amp;self, f: &amp;mut core::fmt::Formatter&lt;'_&gt;) -&gt; core::fmt::Result</code> | Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership. |

<a id="api-engine-3a-3aSound-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt"></a>

#### `engine::Sound::impl::core::fmt::Debug::fmt`

```rust
fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result
```

Implementation bounds:

```rust
impl core::fmt::Debug for engine::Sound
```

Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership.

[Trait documentation: `core::fmt::Debug`](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/sound.rs#L37)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::Sound
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::Sound
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::Sound
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::Sound
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::Sound
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::Sound
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::Sound
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::Sound
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::Sound
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::Sound
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::Sound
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
