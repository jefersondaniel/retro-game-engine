+++
title = "Construct reference"
template = "index.html"
[extra]
generated_by = "docs-generator"
+++

Look up a game type [by subsystem](#by-subsystem) or [by name](#alphabetical-index).
For a walkthrough, [find a task](@/concepts/_index.md).

## Common operations

| I want to… | Start here |
| --- | --- |
| Run game logic each frame | [Game::frame](@/reference/game.md#api-engine-3a-3aGame-3a-3aframe) receives a [FrameContext](@/reference/frame-context.md) with input, timing and drawing tools. |
| Load a picture | [Assets::load_image](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aload-5fimage) gives you an image to draw. |
| Fit the picture to the screen | [ViewportConfig](@/reference/viewport-config.md) sets the game size and [Projection](@/reference/projection.md) controls the fit. |
| Play a sound | [Audio::play](@/reference/audio.md#api-engine-3a-3aAudio-3a-3aplay) starts playback. |
| Save progress | [Storage::set](@/reference/storage.md#api-engine-3a-3aStorage-3a-3aset) changes a value. Check [flush_status](@/reference/storage.md#api-engine-3a-3aStorage-3a-3aflush-5fstatus) after requesting a flush. |

## Separate crates and host interfaces

These crates have their own imports.

<!-- x-release-please-start-version -->

- [Networking guide](@/advanced/networked-games.md) · [`rge-net` API](https://docs.rs/rge-net/{version}/engine_net/)
- [Vita guide](@/advanced/playstation-vita.md) · [`engine_vita::run` and `run_from` source](https://docs.rs/crate/rge-vita/{version}/source/src/lib.rs). The hosted API build targets Linux, where this crate is empty.

<!-- x-release-please-end -->

If you supply the game loop yourself, start with [writing a host](@/advanced/writing-a-host.md)
and the [host interfaces](#host-interfaces).
