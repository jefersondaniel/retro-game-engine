+++
title = "Examples"
template = "index.html"
sort_by = "title"
+++

These are the engine repository's own examples: small finished games, each showing a few engine features. Every page runs its game in the browser and shows its full source, so you can play it and read how it works. Each one is the same code on every platform.

To make a game of your own, start with the [Quick Start](@/quick-start/_index.md): it sets up a game in its own folder on the published `rge-engine` crate. The examples are for reading and trying; to run one on your machine, the pages show the commands for a copy of the repository.

## Suggested Learning Path

1. [`Clear Color`](@/examples/clear-color.md) - lifecycle, configuration, and the smallest visible result.
2. [`Bouncing Sprite`](@/examples/bouncing-sprite.md) - loading, a retained sprite, direct input, pointer mapping, and sound.
3. [`Sprite Animation`](@/examples/sprite-animation.md) - sprite regions and source mutation.
4. [`Palette Sprite`](@/examples/palette-sprite.md) and [`Text HUD`](@/examples/text-hud.md) - specialized resources on the retained renderer.
5. [`Logical Viewport`](@/examples/logical-viewport.md), [`Blend and Clip`](@/examples/blend-clip.md), and [`Mesh Basics`](@/examples/mesh-basics.md) - output and advanced draw state.
6. [`Platform Scene`](@/examples/platform-scene.md) - integrated layers, actions, sprite mutation, text, and audio.
7. [`Custom Loader Sprite Sheet`](@/examples/custom-loader-sprite-sheet.md) - typed custom data and dependent assets.
8. [`Background Worker`](@/examples/background-worker.md) - simulation in a worker with message passing.
9. [`Two-Player Link`](@/examples/two-player-link.md) - two games connected over WebRTC.

## Basics

Small examples that introduce one engine concept at a time.

- [`Background Worker`](@/examples/background-worker.md) - Simulates bouncing balls in a background worker and draws its newest snapshot.
- [`Blend and Clip`](@/examples/blend-clip.md) - Demonstrates blend modes, clipping, and color effects on items and layers.
- [`Bouncing Sprite`](@/examples/bouncing-sprite.md) - Loads shared Kenney sprite and audio assets for an interactive bounce demo.
- [`Clear Color`](@/examples/clear-color.md) - Clears the output to a fixed color.
- [`Custom Loader Sprite Sheet`](@/examples/custom-loader-sprite-sheet.md) - Loads Kenney TextureAtlas XML through an example-owned custom loader.
- [`Logical Viewport`](@/examples/logical-viewport.md) - Demonstrates runtime logical viewport changes, projection, and pointer mapping.
- [`Mesh Basics`](@/examples/mesh-basics.md) - Draws textured meshes from image, sprite-region, and palette-variant sources, and a card turned in perspective.
- [`PCM Stream`](@/examples/pcm-stream.md) - Synthesizes a tone in game code and plays it through a PCM stream.
- [`Palette Sprite`](@/examples/palette-sprite.md) - Draws a sprite from in-memory indexed pixels with swappable palettes.
- [`Platform Scene`](@/examples/platform-scene.md) - Shows layers, resident and streamed audio controls, and a fixed HUD.
- [`Sprite Animation`](@/examples/sprite-animation.md) - Animates a sprite by cycling hard-coded sprite regions from a Kenney sprite sheet.
- [`Text HUD`](@/examples/text-hud.md) - Renders and updates HUD text from a Kenney TTF font.

## Networking

Examples that connect players.

- [`Two-Player Link`](@/examples/two-player-link.md) - Links two games over WebRTC and shows both side by side.
