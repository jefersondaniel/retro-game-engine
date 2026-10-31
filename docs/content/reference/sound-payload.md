+++
title = "SoundPayload"
[extra]
generated_by = "docs-generator"
+++

Choose how a sound carries its content before installation. `Pcm` contains decoded samples; `Encoded` contains compressed bytes and a MIME hint. Both are pure Rust data, keeping backend-native objects out of game assets and loader results.

Use `Pcm` when generating samples or implementing a portable decoder. Encoded-data support depends on the host backend and supported codec route; wrapping arbitrary bytes does not validate or decode them. File loading through `Assets::load_audio` normally chooses the appropriate route for you.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: sound_payload -->

```rust
pub fn sound_payload(ctx: &mut FrameContext<'_>) -> anyhow::Result<Sound> {
    let pcm = DecodedPcm::new(48_000, 1, vec![0; 4_800])?;
    ctx.audio.create_sound(SoundPayload::Pcm(pcm))
}
```
<!-- END COMPILED: sound_payload -->

This example installs a short silent sound. The returned handle is controlled through `Audio`, including explicit unload. Backend-managed streaming variants are implementation-facing and do not replace the ordinary game loading API.

<a id="api-engine-3a-3aSoundPayload"></a>

## API: `engine::SoundPayload`

```rust
enum SoundPayload
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/sound.rs#L264)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::SoundPayload::Encoded](#api-engine-3a-3aSoundPayload-3a-3aEncoded) | <code>Encoded { bytes: alloc::vec::Vec&lt;u8&gt;, mime: &amp;'static str }</code> | Compressed audio bytes with a MIME hint. Decoding support is backend-specific; prefer the standard Assets::load_audio route for supported files. |
| [engine::SoundPayload::Encoded::field::bytes](#api-engine-3a-3aSoundPayload-3a-3aEncoded-3a-3afield-3a-3abytes) | <code>bytes: alloc::vec::Vec&lt;u8&gt;</code> | Encoded file bytes retained until the backend has processed the sound. These must represent a codec accepted by that host. |
| [engine::SoundPayload::Encoded::field::mime](#api-engine-3a-3aSoundPayload-3a-3aEncoded-3a-3afield-3a-3amime) | <code>mime: &amp;'static str</code> | Static MIME hint describing the encoded content, such as audio/ogg. The hint does not validate the actual bytes. |
| [engine::SoundPayload::Pcm](#api-engine-3a-3aSoundPayload-3a-3aPcm) | <code>Pcm(engine::DecodedPcm)</code> | Decoded signed 16-bit interleaved audio with a declared source rate and channel count. Choose this for generated audio or a custom portable decoder. |
| [engine::SoundPayload::Pcm::field::0](#api-engine-3a-3aSoundPayload-3a-3aPcm-3a-3afield-3a-3a0) | <code>0: engine::DecodedPcm</code> | Decoded PCM data, including source sample rate, channel count and interleaved samples. |
| [engine::SoundPayload::PcmStream](#api-engine-3a-3aSoundPayload-3a-3aPcmStream) | <code>PcmStream(engine::PcmStreamConfig)</code> | A game-fed stream (`Audio::create_pcm_stream`): the backend keeps a buffer of this format that `AudioBackend::push_pcm` fills. |
| [engine::SoundPayload::PcmStream::field::0](#api-engine-3a-3aSoundPayload-3a-3aPcmStream-3a-3afield-3a-3a0) | <code>0: engine::PcmStreamConfig</code> | Format and buffer size of a game-fed stream created by Audio::create_pcm_stream; the backend keeps a buffer of this shape that push_pcm fills. |

<a id="api-engine-3a-3aSoundPayload-3a-3aEncoded"></a>

#### `engine::SoundPayload::Encoded`

```rust
Encoded { bytes: alloc::vec::Vec<u8>, mime: &'static str }
```

Compressed audio bytes with a MIME hint. Decoding support is backend-specific; prefer the standard Assets::load_audio route for supported files.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/sound.rs#L269)

<a id="api-engine-3a-3aSoundPayload-3a-3aEncoded-3a-3afield-3a-3abytes"></a>

#### `engine::SoundPayload::Encoded::field::bytes`

```rust
bytes: alloc::vec::Vec<u8>
```

Encoded file bytes retained until the backend has processed the sound. These must represent a codec accepted by that host.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/sound.rs#L270)

<a id="api-engine-3a-3aSoundPayload-3a-3aEncoded-3a-3afield-3a-3amime"></a>

#### `engine::SoundPayload::Encoded::field::mime`

```rust
mime: &'static str
```

Static MIME hint describing the encoded content, such as audio/ogg. The hint does not validate the actual bytes.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/sound.rs#L271)

<a id="api-engine-3a-3aSoundPayload-3a-3aPcm"></a>

#### `engine::SoundPayload::Pcm`

```rust
Pcm(engine::DecodedPcm)
```

Decoded signed 16-bit interleaved audio with a declared source rate and channel count. Choose this for generated audio or a custom portable decoder.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/sound.rs#L265)

<a id="api-engine-3a-3aSoundPayload-3a-3aPcm-3a-3afield-3a-3a0"></a>

#### `engine::SoundPayload::Pcm::field::0`

```rust
0: engine::DecodedPcm
```

Decoded PCM data, including source sample rate, channel count and interleaved samples.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/sound.rs#L265)

<a id="api-engine-3a-3aSoundPayload-3a-3aPcmStream"></a>

#### `engine::SoundPayload::PcmStream`

```rust
PcmStream(engine::PcmStreamConfig)
```

A game-fed stream (`Audio::create_pcm_stream`): the backend keeps a
buffer of this format that `AudioBackend::push_pcm` fills.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/sound.rs#L268)

<a id="api-engine-3a-3aSoundPayload-3a-3aPcmStream-3a-3afield-3a-3a0"></a>

#### `engine::SoundPayload::PcmStream::field::0`

```rust
0: engine::PcmStreamConfig
```

Format and buffer size of a game-fed stream created by Audio::create_pcm_stream; the backend keeps a buffer of this shape that push_pcm fills.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/sound.rs#L268)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::SoundPayload
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::SoundPayload
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::SoundPayload
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::SoundPayload
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::SoundPayload
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::SoundPayload
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::SoundPayload
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::SoundPayload
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::SoundPayload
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

Read the [audio guide](/concepts/audio/) for the complete workflow. Follow [Add text and sound](/tutorials/add-text-and-sound/) to connect playback to game input.
