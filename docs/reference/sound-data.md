+++
title = "SoundData"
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

<!-- API: engine::SoundData -->

## Learn More

Read the [audio guide](@/concepts/audio.md) for the complete workflow. Follow [Add text and sound](@/tutorials/add-text-and-sound.md) to connect playback to game input.
