+++
title = "DecodedPcm"
[extra]
generated_by = "docs-generator"
+++

Represent uncompressed sound as signed 16-bit samples when generating audio or decoding a custom format. `DecodedPcm` is plain Rust data: it can cross a loader channel and contains no native device handle.

Samples are interleaved by frame. Stereo data alternates left, right, left, right. The constructor checks that the sample rate and channel count are nonzero and that the sample count contains whole frames. Duration in seconds is sample count divided by channels and sample rate.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: decoded_pcm -->

```rust
pub fn decoded_pcm() -> anyhow::Result<DecodedPcm> {
    // One tenth of a second of stereo silence.
    DecodedPcm::new(48_000, 2, vec![0; 4_800 * 2])
}
```
<!-- END COMPILED: decoded_pcm -->

Wrap the result in `SoundPayload::Pcm` and pass it to `Audio::create_sound` to obtain an installed sound handle. The example intentionally creates silence; a synthesizer would fill the sample vector with its waveform.

<a id="api-engine-3a-3aDecodedPcm"></a>

## API: `engine::DecodedPcm`

```rust
struct DecodedPcm
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/sound.rs#L283)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::DecodedPcm::field::channels](#api-engine-3a-3aDecodedPcm-3a-3afield-3a-3achannels) | <code>channels: u16</code> | Samples per interleaved frame. Mono uses one; stereo alternates left and right. Must be nonzero. |
| [engine::DecodedPcm::field::sample_rate](#api-engine-3a-3aDecodedPcm-3a-3afield-3a-3asample-5frate) | <code>sample_rate: u32</code> | Source frames per second, independent of the output AudioConfig rate. Must be nonzero when constructed or installed. |
| [engine::DecodedPcm::field::samples](#api-engine-3a-3aDecodedPcm-3a-3afield-3a-3asamples) | <code>samples: alloc::vec::Vec&lt;i16&gt;</code> | Interleaved signed 16-bit samples. The vector must contain complete frames; duration is len / channels / sample_rate seconds. |
| [engine::DecodedPcm::new](#api-engine-3a-3aDecodedPcm-3a-3anew) | <code>fn new(sample_rate: u32, channels: u16, samples: alloc::vec::Vec&lt;i16&gt;) -&gt; engine::Result&lt;Self&gt;</code> | Validate and construct interleaved signed 16-bit samples. Sample rate and channel count must be nonzero; sample length must be divisible by the channel count. An empty vector is valid zero-duration PCM. |

<a id="api-engine-3a-3aDecodedPcm-3a-3afield-3a-3achannels"></a>

#### `engine::DecodedPcm::field::channels`

```rust
channels: u16
```

Samples per interleaved frame. Mono uses one; stereo alternates left and right. Must be nonzero.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/sound.rs#L285)

<a id="api-engine-3a-3aDecodedPcm-3a-3afield-3a-3asample-5frate"></a>

#### `engine::DecodedPcm::field::sample_rate`

```rust
sample_rate: u32
```

Source frames per second, independent of the output AudioConfig rate. Must be nonzero when constructed or installed.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/sound.rs#L284)

<a id="api-engine-3a-3aDecodedPcm-3a-3afield-3a-3asamples"></a>

#### `engine::DecodedPcm::field::samples`

```rust
samples: alloc::vec::Vec<i16>
```

Interleaved signed 16-bit samples. The vector must contain complete frames; duration is len / channels / sample_rate seconds.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/sound.rs#L286)

<a id="api-engine-3a-3aDecodedPcm-3a-3anew"></a>

#### `engine::DecodedPcm::new`

```rust
fn new(sample_rate: u32, channels: u16, samples: alloc::vec::Vec<i16>) -> engine::Result<Self>
```

Implementation bounds:

```rust
impl engine::DecodedPcm
```

Validate and construct interleaved signed 16-bit samples. Sample rate and channel count must be nonzero; sample length must be divisible by the channel count. An empty vector is valid zero-duration PCM.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/sound.rs#L290)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::DecodedPcm
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::DecodedPcm
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::DecodedPcm
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::DecodedPcm
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::DecodedPcm
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::DecodedPcm
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::DecodedPcm
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::DecodedPcm
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::DecodedPcm
```

```rust
impl<Q, K> equivalent::Equivalent<K> for engine::DecodedPcm where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::DecodedPcm where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::DecodedPcm where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::DecodedPcm where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::DecodedPcm where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::DecodedPcm where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::DecodedPcm where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::DecodedPcm where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::DecodedPcm
```

</details>



## Learn More

Read the [audio guide](/concepts/audio/) for the complete workflow. Follow [Add text and sound](/tutorials/add-text-and-sound/) to connect playback to game input.
