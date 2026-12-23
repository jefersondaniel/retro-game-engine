+++
title = "AudioConfig"
[extra]
generated_by = "docs-generator"
+++

Choose the output format used by software-mixer hosts. This configuration belongs in `GameConfig::audio`; it does not change the sample rate stored in each source sound. The native mixer converts source audio to the output format.

The default is 48,000 samples per second with two interleaved channels. Both values must be nonzero. Graph backends such as browser WebAudio use the device graph format and can ignore this software-mixer configuration.

On desktop and iOS the configuration is a request. When the player's output device doesn't take it, the engine opens the device in a format it prefers, mixes in that format, and logs a warning. Sounds keep their pitch and speed.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: audio_config -->

```rust
pub fn audio_config() -> AudioConfig {
    AudioConfig {
        sample_rate: 48_000,
        channels: 2,
    }
}
```
<!-- END COMPILED: audio_config -->

Assign the returned value to `GameConfig::audio` in `Game::config`. A channel count describes output channels, not how many sounds may play simultaneously.

<a id="api-engine-3a-3aAudioConfig"></a>

## API: `engine::AudioConfig`

```rust
struct AudioConfig
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L36)

Available in the checked configurations: libretro, native, wasm.

The software mix's format. On desktop and iOS it is a request: a default
output device that doesn't take it is opened in a format it prefers, and
the mix runs in that one instead (ADR 0105). Android and libretro mix in
the requested format, and the browser chooses its own.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::AudioConfig::field::channels](#api-engine-3a-3aAudioConfig-3a-3afield-3a-3achannels) | <code>channels: u16</code> | Number of interleaved output channels; defaults to two and must be nonzero. This does not limit simultaneous voices. |
| [engine::AudioConfig::field::sample_rate](#api-engine-3a-3aAudioConfig-3a-3afield-3a-3asample-5frate) | <code>sample_rate: u32</code> | Software-mixer output sample rate in frames per second; defaults to 48,000 and must be nonzero. Source sounds may use other rates. |

<a id="api-engine-3a-3aAudioConfig-3a-3afield-3a-3achannels"></a>

#### `engine::AudioConfig::field::channels`

```rust
channels: u16
```

Number of interleaved output channels; defaults to two and must be nonzero. This does not limit simultaneous voices.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L38)

<a id="api-engine-3a-3aAudioConfig-3a-3afield-3a-3asample-5frate"></a>

#### `engine::AudioConfig::field::sample_rate`

```rust
sample_rate: u32
```

Software-mixer output sample rate in frames per second; defaults to 48,000 and must be nonzero. Source sounds may use other rates.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L37)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::AudioConfig::impl::core::default::Default::default](#api-engine-3a-3aAudioConfig-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault) | <code>fn default() -&gt; Self</code> | Implementation of [core::default::Default](https://doc.rust-lang.org/stable/core/default/trait.Default.html). |

<a id="api-engine-3a-3aAudioConfig-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault"></a>

#### `engine::AudioConfig::impl::core::default::Default::default`

```rust
fn default() -> Self
```

Implementation bounds:

```rust
impl core::default::Default for engine::AudioConfig
```



[Trait documentation: `core::default::Default`](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/audio.rs#L42)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::AudioConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::AudioConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::AudioConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::AudioConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::AudioConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::AudioConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::AudioConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::AudioConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::AudioConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::AudioConfig
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::AudioConfig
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
