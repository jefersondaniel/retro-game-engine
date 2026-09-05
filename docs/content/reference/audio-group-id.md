+++
title = "AudioGroupId"
[extra]
generated_by = "docs-generator"
+++

Use an audio group to stop a related set of voices together, such as dialogue belonging to the current scene. `AudioGroupId` identifies the group inside its owning `Audio` service. Assign each voice to the group with `PlayParams::group` when starting playback.

A group is a membership bucket, not a mixer bus with its own volume or effects. `stop_group` stops current members and leaves the group available for later plays. `destroy_group` stops its members and releases the group; later non-cleanup uses are stale errors.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: audio_group -->

```rust
pub fn audio_group(ctx: &mut FrameContext<'_>, sound: Sound) -> anyhow::Result<AudioGroupId> {
    let group = ctx.audio.create_group()?;
    ctx.audio.play(sound, PlayParams::default().group(group))?;
    Ok(group)
}
```
<!-- END COMPILED: audio_group -->

Keep the returned group in your scene. Call `ctx.audio.stop_group(group)?` to silence its current voices, or `ctx.audio.destroy_group(group)?` during teardown. The group does not own the sound asset, so unload scene-owned sounds separately.

<a id="api-engine-3a-3aAudioGroupId"></a>

## API: `engine::AudioGroupId`

```rust
struct AudioGroupId
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L67)

Available in the checked configurations: android, libretro, native, wasm.

### Owner operations

| Operation | Signature | Description |
| --- | --- | --- |
| [`engine::Audio::create_group`](/reference/audio/#api-engine-3a-3aAudio-3a-3acreate-5fgroup) | <code>fn create_group(&amp;mut self) -&gt; engine::Result&lt;engine::AudioGroupId&gt;</code> | Create an empty playback-membership group. Assign voices with PlayParams::group. A group does not supply volume, panning, effects, or ownership of its source sound assets. |
| [`engine::Audio::stop_group`](/reference/audio/#api-engine-3a-3aAudio-3a-3astop-5fgroup) | <code>fn stop_group(&amp;mut self, group: engine::AudioGroupId) -&gt; engine::Result&lt;()&gt;</code> | Stop every current playback assigned to a live group while retaining the group for later voices. A stale or foreign group returns StaleHandle; use destroy_group when the group itself is no longer needed. |
| [`engine::Audio::destroy_group`](/reference/audio/#api-engine-3a-3aAudio-3a-3adestroy-5fgroup) | <code>fn destroy_group(&amp;mut self, group: engine::AudioGroupId) -&gt; engine::Result&lt;()&gt;</code> | Stop this group’s current members and release the group. Repeated destruction and foreign groups are accepted no-ops; later non-cleanup operations on the released group return StaleHandle. |

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::AudioGroupId::raw](#api-engine-3a-3aAudioGroupId-3a-3araw) | <code>fn raw(self) -&gt; u64</code> | Return the group’s local diagnostic number. It omits owner identity, is not globally unique, and must not be persisted as a resource identity. |

<a id="api-engine-3a-3aAudioGroupId-3a-3araw"></a>

#### `engine::AudioGroupId::raw`

```rust
fn raw(self) -> u64
```

Implementation bounds:

```rust
impl engine::AudioGroupId
```

Return the group’s local diagnostic number. It omits owner identity, is not globally unique, and must not be persisted as a resource identity.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L70)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::AudioGroupId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::AudioGroupId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::AudioGroupId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::AudioGroupId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::AudioGroupId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::AudioGroupId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::AudioGroupId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::AudioGroupId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::AudioGroupId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::AudioGroupId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::AudioGroupId
```

```rust
impl<Q, K> equivalent::Equivalent<K> for engine::AudioGroupId where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::AudioGroupId where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::AudioGroupId where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::AudioGroupId where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::AudioGroupId where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::AudioGroupId where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::AudioGroupId where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::AudioGroupId where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::AudioGroupId
```

</details>



## Learn More

Read the [audio guide](/concepts/audio/) for the complete workflow. Follow [Add text and sound](/tutorials/add-text-and-sound/) to connect playback to game input.
