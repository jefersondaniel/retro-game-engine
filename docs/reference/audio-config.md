+++
title = "AudioConfig"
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

<!-- API: engine::AudioConfig -->

## Learn More

Read the [audio guide](@/concepts/audio.md) for the complete workflow. Follow [Add text and sound](@/tutorials/add-text-and-sound.md) to connect playback to game input.
