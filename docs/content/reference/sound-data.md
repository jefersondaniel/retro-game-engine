+++
title = "SoundData"
[extra]
generated_by = "docs-generator"
+++

Return `SoundData` from a custom loader when the result is a pure audio payload. It wraps `SoundPayload` so parsing stays independent of the host audio backend. A loader should describe the content, not start voices or allocate device objects.

A generic `Assets::load::<SoundData>` gives you a generic data handle. It does not automatically become the installed `Sound` returned by `load_audio`; those two paths have different ownership and readiness. To install generated data from game code, pass its payload to `Audio::create_sound`.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: sound_data -->

```rust
pub fn sound_data() -> anyhow::Result<engine::SoundData> {
    let pcm = DecodedPcm::new(48_000, 1, vec![0; 4_800])?;
    Ok(engine::SoundData::pcm(pcm))
}
```
<!-- END COMPILED: sound_data -->

`encoded` accepts nonempty encoded bytes with a MIME type, but a successful wrapper construction does not prove that every host supports the codec. Prefer PCM for custom cross-host decoding; consult the audio concept page for implemented codec paths.

<a id="api-engine-3a-3aSoundData"></a>

## API: `engine::SoundData`

```rust
struct SoundData
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/sound.rs#L214)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::SoundData::encoded](#api-engine-3a-3aSoundData-3a-3aencoded) | <code>fn encoded(bytes: alloc::vec::Vec&lt;u8&gt;, mime: &amp;'static str) -&gt; engine::Result&lt;Self&gt;</code> | Wrap nonempty encoded bytes and a MIME hint as a pure loader output. Empty bytes return an error. Construction does not decode the bytes or guarantee that every backend supports the codec. |
| [engine::SoundData::field::payload](#api-engine-3a-3aSoundData-3a-3afield-3a-3apayload) | <code>payload: engine::SoundPayload</code> | Pure sample or encoded content to install later. Loader outputs hold no backend-native audio handle. |
| [engine::SoundData::pcm](#api-engine-3a-3aSoundData-3a-3apcm) | <code>fn pcm(pcm: engine::DecodedPcm) -&gt; Self</code> | Wrap decoded sample data as a pure loader output. This does not install a Sound or start playback; use the dedicated audio loading route or Audio::create_sound for installation. |

<a id="api-engine-3a-3aSoundData-3a-3aencoded"></a>

#### `engine::SoundData::encoded`

```rust
fn encoded(bytes: alloc::vec::Vec<u8>, mime: &'static str) -> engine::Result<Self>
```

Implementation bounds:

```rust
impl engine::SoundData
```

Wrap nonempty encoded bytes and a MIME hint as a pure loader output. Empty bytes return an error. Construction does not decode the bytes or guarantee that every backend supports the codec.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/sound.rs#L219)

<a id="api-engine-3a-3aSoundData-3a-3afield-3a-3apayload"></a>

#### `engine::SoundData::field::payload`

```rust
payload: engine::SoundPayload
```

Pure sample or encoded content to install later. Loader outputs hold no backend-native audio handle.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/sound.rs#L215)

<a id="api-engine-3a-3aSoundData-3a-3apcm"></a>

#### `engine::SoundData::pcm`

```rust
fn pcm(pcm: engine::DecodedPcm) -> Self
```

Implementation bounds:

```rust
impl engine::SoundData
```

Wrap decoded sample data as a pure loader output. This does not install a Sound or start playback; use the dedicated audio loading route or Audio::create_sound for installation.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/sound.rs#L228)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::SoundData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::SoundData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::SoundData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::SoundData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::SoundData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::SoundData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::SoundData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::SoundData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::SoundData
```

[Trait documentation](/reference/asset/#api-engine-3a-3aAsset)

```rust
impl engine::Asset for engine::SoundData
```

```rust
impl<Q, K> equivalent::Equivalent<K> for engine::SoundData where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::SoundData where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::SoundData where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::SoundData where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::SoundData where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::SoundData where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::SoundData where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::SoundData where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::SoundData
```

</details>



## Learn More

Read the [audio guide](/concepts/audio/) for the complete workflow. Follow [Add text and sound](/tutorials/add-text-and-sound/) to connect playback to game input.
