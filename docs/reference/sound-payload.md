+++
title = "SoundPayload"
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

<!-- API: engine::SoundPayload -->

## Learn More

Read the [audio guide](@/concepts/audio.md) for the complete workflow. Follow [Add text and sound](@/tutorials/add-text-and-sound.md) to connect playback to game input.
