+++
title = "PcmStreamConfig"
[extra]
generated_by = "docs-generator"
+++

`PcmStreamConfig` describes a sound the game feeds itself: its sample rate, its channel count (mono or interleaved stereo), and how many frames it buffers ahead of playback. Use a PCM stream for audio the game makes: a synthesizer, a tracker or MIDI player, or a decoder for a format the engine does not load.

Create the stream with `Audio::create_pcm_stream`, play it like any sound, and top it up every frame: `pcm_stream_free_frames` says how many frames fit and `push_pcm` takes them. A stream plays one voice at a time, takes no loop region, and never ends on its own; while it is empty it plays silence and continues when samples arrive. The buffer trades latency for safety against slow frames. A quarter second is the default; in a browser, about 0.15 s more is scheduled ahead in the audio graph.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: pcm_stream_config -->

```rust
/// Pushes as much of a 440 Hz sine tone as the stream can take this frame.
pub fn top_up_tone(
    ctx: &mut FrameContext<'_>,
    stream: Sound,
    phase: &mut f32,
    samples: &mut Vec<i16>,
) -> anyhow::Result<()> {
    let free = ctx.audio.pcm_stream_free_frames(stream)?;
    samples.clear();
    for _ in 0..free {
        samples.push(((*phase * std::f32::consts::TAU).sin() * 8_000.0) as i16);
        *phase = (*phase + 440.0 / 22_050.0).fract();
    }
    ctx.audio.push_pcm(stream, samples)?;
    Ok(())
}

pub fn start_tone(ctx: &mut FrameContext<'_>) -> anyhow::Result<Sound> {
    let stream = ctx
        .audio
        .create_pcm_stream(PcmStreamConfig::new(22_050, 1).buffer_seconds(0.1))?;
    ctx.audio.play(stream, PlayParams::default().volume(0.3))?;
    Ok(stream)
}
```
<!-- END COMPILED: pcm_stream_config -->

<a id="api-engine-3a-3aPcmStreamConfig"></a>

## API: `engine::PcmStreamConfig`

```rust
struct PcmStreamConfig
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/pcm_stream.rs#L24)

Available in the checked configurations: libretro, native, wasm.

The format of a game-fed PCM stream and how much it buffers ahead of
playback.

```
# use engine_core::PcmStreamConfig;
// Stereo at 32 kHz, holding up to a fifth of a second.
let config = PcmStreamConfig::new(32_000, 2).buffer_seconds(0.2);
assert_eq!(config.buffer_frames, 6_400);
```

### Owner operations

| Operation | Signature | Description |
| --- | --- | --- |
| [`engine::Audio::create_pcm_stream`](/reference/audio/#api-engine-3a-3aAudio-3a-3acreate-5fpcm-5fstream) | <code>fn create_pcm_stream(&amp;mut self, config: engine::PcmStreamConfig) -&gt; engine::Result&lt;engine::Sound&gt;</code> | Creates a sound the game feeds with samples it makes itself, ready to play at once. Play it like any sound: one voice at a time, with no loop region. Its voice never ends on its own; it plays silence while the stream is empty and continues as soon as more samples arrive. |
| [`engine::Audio::push_pcm`](/reference/audio/#api-engine-3a-3aAudio-3a-3apush-5fpcm) | <code>fn push_pcm(&amp;mut self, stream: engine::Sound, samples: &amp;[i16]) -&gt; engine::Result&lt;usize&gt;</code> | Appends interleaved samples (`frames × channels` values) to `stream` and returns how many frames it took: all of them, or as many as fit. Push every frame, sized with [`Audio::pcm_stream_free_frames`], to keep the stream ahead of playback. Samples pushed before `play` wait for it. |
| [`engine::Audio::pcm_stream_free_frames`](/reference/audio/#api-engine-3a-3aAudio-3a-3apcm-5fstream-5ffree-5fframes) | <code>fn pcm_stream_free_frames(&amp;self, stream: engine::Sound) -&gt; engine::Result&lt;usize&gt;</code> | How many frames `stream` can take now. |

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::PcmStreamConfig::MAX_BUFFER_SECONDS](#api-engine-3a-3aPcmStreamConfig-3a-3aMAX-5fBUFFER-5fSECONDS) | <code>const MAX_BUFFER_SECONDS: u32 = 4</code> | The longest buffer a stream may hold, in seconds. |
| [engine::PcmStreamConfig::buffer_frames](#api-engine-3a-3aPcmStreamConfig-3a-3abuffer-5fframes) | <code>fn buffer_frames(self, frames: u32) -&gt; Self</code> | Sets the buffer to `frames`. |
| [engine::PcmStreamConfig::buffer_seconds](#api-engine-3a-3aPcmStreamConfig-3a-3abuffer-5fseconds) | <code>fn buffer_seconds(self, seconds: f32) -&gt; Self</code> | Sets the buffer to `seconds` of audio at the stream's rate. |
| [engine::PcmStreamConfig::field::buffer_frames](#api-engine-3a-3aPcmStreamConfig-3a-3afield-3a-3abuffer-5fframes) | <code>buffer_frames: u32</code> | Frames the stream holds ahead of playback; `push_pcm` accepts at most the free part. At most `MAX_BUFFER_SECONDS` of audio. |
| [engine::PcmStreamConfig::field::channels](#api-engine-3a-3aPcmStreamConfig-3a-3afield-3a-3achannels) | <code>channels: u16</code> | 1 (mono) or 2 (interleaved left, right). |
| [engine::PcmStreamConfig::field::sample_rate](#api-engine-3a-3aPcmStreamConfig-3a-3afield-3a-3asample-5frate) | <code>sample_rate: u32</code> | Frames per second of the pushed samples (1..=384,000). |
| [engine::PcmStreamConfig::new](#api-engine-3a-3aPcmStreamConfig-3a-3anew) | <code>fn new(sample_rate: u32, channels: u16) -&gt; Self</code> | A stream of `channels` interleaved `i16` channels at `sample_rate`, buffering a quarter second: enough to ride out a slow frame when the game pushes once per frame. |

<a id="api-engine-3a-3aPcmStreamConfig-3a-3aMAX-5fBUFFER-5fSECONDS"></a>

#### `engine::PcmStreamConfig::MAX_BUFFER_SECONDS`

```rust
const MAX_BUFFER_SECONDS: u32 = 4
```

Implementation bounds:

```rust
impl engine::PcmStreamConfig
```

The longest buffer a stream may hold, in seconds.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/pcm_stream.rs#L36)

<a id="api-engine-3a-3aPcmStreamConfig-3a-3abuffer-5fframes"></a>

#### `engine::PcmStreamConfig::buffer_frames`

```rust
fn buffer_frames(self, frames: u32) -> Self
```

Implementation bounds:

```rust
impl engine::PcmStreamConfig
```

Sets the buffer to `frames`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/pcm_stream.rs#L50)

<a id="api-engine-3a-3aPcmStreamConfig-3a-3abuffer-5fseconds"></a>

#### `engine::PcmStreamConfig::buffer_seconds`

```rust
fn buffer_seconds(self, seconds: f32) -> Self
```

Implementation bounds:

```rust
impl engine::PcmStreamConfig
```

Sets the buffer to `seconds` of audio at the stream's rate.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/pcm_stream.rs#L56)

<a id="api-engine-3a-3aPcmStreamConfig-3a-3afield-3a-3abuffer-5fframes"></a>

#### `engine::PcmStreamConfig::field::buffer_frames`

```rust
buffer_frames: u32
```

Frames the stream holds ahead of playback; `push_pcm` accepts at most
the free part. At most `MAX_BUFFER_SECONDS` of audio.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/pcm_stream.rs#L31)

<a id="api-engine-3a-3aPcmStreamConfig-3a-3afield-3a-3achannels"></a>

#### `engine::PcmStreamConfig::field::channels`

```rust
channels: u16
```

1 (mono) or 2 (interleaved left, right).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/pcm_stream.rs#L28)

<a id="api-engine-3a-3aPcmStreamConfig-3a-3afield-3a-3asample-5frate"></a>

#### `engine::PcmStreamConfig::field::sample_rate`

```rust
sample_rate: u32
```

Frames per second of the pushed samples (1..=384,000).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/pcm_stream.rs#L26)

<a id="api-engine-3a-3aPcmStreamConfig-3a-3anew"></a>

#### `engine::PcmStreamConfig::new`

```rust
fn new(sample_rate: u32, channels: u16) -> Self
```

Implementation bounds:

```rust
impl engine::PcmStreamConfig
```

A stream of `channels` interleaved `i16` channels at `sample_rate`,
buffering a quarter second: enough to ride out a slow frame when the
game pushes once per frame.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio/pcm_stream.rs#L41)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::PcmStreamConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::PcmStreamConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::PcmStreamConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::PcmStreamConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::PcmStreamConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::PcmStreamConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::PcmStreamConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::PcmStreamConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::PcmStreamConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::PcmStreamConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::PcmStreamConfig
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

The [PCM Stream example](/examples/pcm-stream/) plays a tone you can retune. Read the [audio guide](/concepts/audio/) for groups, pause, and the browser unlock.
