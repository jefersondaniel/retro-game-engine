+++
title = "DecodedPcm"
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

<!-- API: engine::DecodedPcm -->

## Learn More

Read the [audio guide](@/concepts/audio.md) for the complete workflow. Follow [Add text and sound](@/tutorials/add-text-and-sound.md) to connect playback to game input.
